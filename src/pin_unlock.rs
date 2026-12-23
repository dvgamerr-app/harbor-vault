//! PIN unlock of a saved server account, and the protected record store shared with Windows Hello.
use crate::{
    desktop::DesktopVault,
    device_seal,
    server::{Endpoints, SavedAccount, Session},
};
use anyhow::{Context, Result, anyhow, bail, ensure};
use base64::{Engine, engine::general_purpose::STANDARD};
use bitwarden_crypto::{
    BitwardenLegacyKeyBytes, KeyStore, SymmetricCryptoKey,
    safe::{
        PasswordProtectedKeyEnvelope, PasswordProtectedKeyEnvelopeError,
        PasswordProtectedKeyEnvelopeNamespace,
    },
};
use rand::{RngCore, rngs::OsRng};
use ring::{aead, hmac};
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use serde_json::Value;
use std::{
    collections::BTreeMap,
    fs,
    io::{Read, Write},
    path::{Path, PathBuf},
    sync::{Mutex, MutexGuard, PoisonError},
};
use zeroize::Zeroizing;

pub const MIN_PIN_LENGTH: usize = 4;
pub const MAX_PIN_ATTEMPTS: u32 = 5;
const KIND: &str = "pin-unlock";
const MAX_FILE: u64 = 64 * 1024;

/// Whether quick unlock works right after the app restarts.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum UnlockMode {
    /// The key that unlocks the vault stays in memory until the app exits.
    RequireMasterPasswordAfterRestart,
    Persistent,
}

/// What the lock screen and the settings page may offer for one saved account.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UnlockStatus {
    Disabled,
    BlockedByPolicy,
    /// Enabled, but the master password is needed once since the app started.
    NeedsMasterPassword(UnlockMode),
    Available(UnlockMode),
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Record {
    account: SavedAccount,
    mode: UnlockMode,
    attempts: u32,
    /// PIN envelope of the user key; only persistent mode writes it to disk.
    envelope: Option<String>,
    /// The PIN under the user key, so a master-password unlock can rebuild the memory envelope.
    sealed_pin: Option<String>,
}

/// Envelopes of the memory-only mode, keyed by the account's record path.
static MEMORY: Mutex<BTreeMap<PathBuf, String>> = Mutex::new(BTreeMap::new());

fn memory() -> MutexGuard<'static, BTreeMap<PathBuf, String>> {
    MEMORY.lock().unwrap_or_else(PoisonError::into_inner)
}

pub(crate) fn saved_account(address: &str, email: &str) -> Result<SavedAccount> {
    SavedAccount::from_endpoints(&Endpoints::new(address)?, email)
}

pub(crate) fn record_path(base: &Path, account: &SavedAccount, kind: &str) -> Result<PathBuf> {
    let primary = crate::server_cache::account_path(
        base,
        &Endpoints::new(&account.address)?,
        &account.email,
    )?;
    Ok(base.with_extension(kind).join(
        primary
            .file_name()
            .context("Invalid quick-unlock filename")?,
    ))
}

fn entropy(account: &SavedAccount, kind: &str) -> Result<Vec<u8>> {
    let mut out = format!("harbor-{kind}-v1\0").into_bytes();
    out.extend(serde_json::to_vec(account)?);
    Ok(out)
}

/// Reads one DPAPI-protected record bound to this account; pending or invalid files are errors.
pub(crate) fn read_record<T: DeserializeOwned>(
    path: &Path,
    account: &SavedAccount,
    kind: &str,
) -> Result<Option<T>> {
    ensure!(
        !path.with_extension("pending").try_exists()?,
        "Quick-unlock data has a pending update; turn it off and set it up again"
    );
    let file = match fs::File::open(path) {
        Ok(file) => file,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(error.into()),
    };
    let mut bytes = Vec::new();
    file.take(MAX_FILE + 1).read_to_end(&mut bytes)?;
    ensure!(
        bytes.len() as u64 <= MAX_FILE,
        "Quick-unlock data exceeds its size limit"
    );
    let plain = device_seal::open(&bytes, &entropy(account, kind)?)
        .context("Invalid quick-unlock data for this account")?;
    serde_json::from_slice(&plain)
        .map(Some)
        .map_err(|_| anyhow!("Invalid quick-unlock data for this account"))
}

pub(crate) fn write_record<T: Serialize>(
    path: &Path,
    account: &SavedAccount,
    kind: &str,
    record: &T,
) -> Result<()> {
    let plain = Zeroizing::new(serde_json::to_vec(record)?);
    let sealed = device_seal::seal(&plain, &entropy(account, kind)?)?;
    fs::create_dir_all(path.parent().context("Missing quick-unlock directory")?)?;
    let pending = path.with_extension("pending");
    let mut file = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&pending)
        .context("Cannot stage quick-unlock data; previous data retained")?;
    file.write_all(&sealed)?;
    file.sync_all()?;
    drop(file);
    fs::rename(pending, path).context("Cannot replace quick-unlock data")
}

pub(crate) fn remove_files(paths: &[PathBuf]) -> Result<()> {
    for path in paths {
        match fs::remove_file(path) {
            Ok(()) => {}
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
            Err(error) => return Err(error).context("Cannot remove quick-unlock data"),
        }
    }
    Ok(())
}

fn subkey(key: &[u8], label: &[u8]) -> Zeroizing<[u8; 32]> {
    let mut out = Zeroizing::new([0; 32]);
    out.copy_from_slice(hmac::sign(&hmac::Key::new(hmac::HMAC_SHA256, key), label).as_ref());
    out
}

fn cipher(key: &[u8], label: &[u8]) -> Result<aead::LessSafeKey> {
    Ok(aead::LessSafeKey::new(
        aead::UnboundKey::new(&aead::AES_256_GCM, &*subkey(key, label))
            .map_err(|_| anyhow!("Cannot initialize quick-unlock encryption"))?,
    ))
}

/// AES-256-GCM under a label-separated subkey of `key`; the label is also authenticated.
pub(crate) fn wrap(key: &[u8], label: &[u8], plain: &[u8]) -> Result<String> {
    let mut nonce = [0; 12];
    OsRng.fill_bytes(&mut nonce);
    let mut data = Zeroizing::new(plain.to_vec());
    cipher(key, label)?
        .seal_in_place_append_tag(
            aead::Nonce::assume_unique_for_key(nonce),
            aead::Aad::from(label),
            &mut *data,
        )
        .map_err(|_| anyhow!("Quick-unlock encryption failed"))?;
    let mut out = nonce.to_vec();
    out.extend_from_slice(&data);
    Ok(STANDARD.encode(out))
}

pub(crate) fn unwrap(key: &[u8], label: &[u8], text: &str) -> Result<Zeroizing<Vec<u8>>> {
    let bytes = STANDARD.decode(text)?;
    let (nonce, data) = bytes
        .split_at_checked(12)
        .context("Invalid quick-unlock ciphertext")?;
    let mut data = Zeroizing::new(data.to_vec());
    let len = cipher(key, label)?
        .open_in_place(
            aead::Nonce::try_assume_unique_for_key(nonce)
                .map_err(|_| anyhow!("Invalid quick-unlock nonce"))?,
            aead::Aad::from(label),
            &mut data,
        )
        .map_err(|_| anyhow!("Quick-unlock data does not match this account key"))?
        .len();
    data.truncate(len);
    Ok(data)
}

fn seal_envelope(user_key: &[u8], pin: &str) -> Result<String> {
    let key = SymmetricCryptoKey::try_from(&BitwardenLegacyKeyBytes::from(user_key.to_vec()))?;
    let store = KeyStore::<bitwarden_core::key_management::KeySlotIds>::default();
    let mut context = store.context_mut();
    let id = context.add_local_symmetric_key(key);
    let envelope = PasswordProtectedKeyEnvelope::seal(
        id,
        pin,
        PasswordProtectedKeyEnvelopeNamespace::PinUnlock,
        &context,
    )?;
    Ok(envelope.into())
}

/// Returns `None` for a wrong PIN.
fn open_envelope(envelope: &str, pin: &str) -> Result<Option<Zeroizing<Vec<u8>>>> {
    let envelope: PasswordProtectedKeyEnvelope =
        envelope.parse().context("Invalid PIN envelope")?;
    let store = KeyStore::<bitwarden_core::key_management::KeySlotIds>::default();
    let mut context = store.context_mut();
    let id = match envelope.unseal(
        pin,
        PasswordProtectedKeyEnvelopeNamespace::PinUnlock,
        &mut context,
    ) {
        Ok(id) => id,
        Err(PasswordProtectedKeyEnvelopeError::WrongPassword) => return Ok(None),
        Err(error) => return Err(error).context("Cannot open the PIN envelope"),
    };
    // The cache layer needs the raw user key, exactly as the master-password path provides it.
    #[allow(deprecated)]
    let key = context.dangerous_get_symmetric_key(id)?.to_encoded();
    Ok(Some(Zeroizing::new(key.to_vec())))
}

fn read(base: &Path, account: &SavedAccount) -> Result<(PathBuf, Option<Record>)> {
    let path = record_path(base, account, KIND)?;
    let record: Option<Record> = read_record(&path, account, KIND)?;
    ensure!(
        record
            .as_ref()
            .is_none_or(|record| record.account == *account),
        "PIN data belongs to another account"
    );
    Ok((path, record))
}

fn blocked(path: &Path) -> Result<bool> {
    Ok(path.with_extension("blocked").try_exists()?)
}

fn status(base: &Path, account: &SavedAccount) -> Result<UnlockStatus> {
    let (path, record) = read(base, account)?;
    if blocked(&path)? {
        return Ok(UnlockStatus::BlockedByPolicy);
    }
    Ok(match record {
        None => UnlockStatus::Disabled,
        Some(record) if record.envelope.is_some() || memory().contains_key(&path) => {
            UnlockStatus::Available(record.mode)
        }
        Some(record) => UnlockStatus::NeedsMasterPassword(record.mode),
    })
}

fn enable(
    base: &Path,
    account: &SavedAccount,
    user_key: &[u8],
    pin: &str,
    mode: UnlockMode,
) -> Result<()> {
    ensure!(
        pin.chars().count() >= MIN_PIN_LENGTH,
        "Use at least {MIN_PIN_LENGTH} characters for your PIN"
    );
    // Reading first reports corrupt or pending data instead of replacing it.
    let (path, _) = read(base, account)?;
    ensure!(
        !blocked(&path)?,
        "Your organization does not allow unlocking with a PIN"
    );
    let envelope = seal_envelope(user_key, pin)?;
    let persistent = mode == UnlockMode::Persistent;
    let record = Record {
        account: account.clone(),
        mode,
        attempts: 0,
        envelope: persistent.then(|| envelope.clone()),
        sealed_pin: if persistent {
            None
        } else {
            Some(wrap(user_key, b"harbor-pin-v1", pin.as_bytes())?)
        },
    };
    write_record(&path, account, KIND, &record)?;
    if persistent {
        memory().remove(&path);
    } else {
        memory().insert(path, envelope);
    }
    Ok(())
}

/// Checks a PIN and returns the user key, counting the guess on disk before testing it.
fn check(base: &Path, account: &SavedAccount, pin: &str) -> Result<Zeroizing<Vec<u8>>> {
    static GUESS: Mutex<()> = Mutex::new(());
    let _guess = GUESS.lock().unwrap_or_else(PoisonError::into_inner);
    let (path, record) = read(base, account)?;
    ensure!(
        !blocked(&path)?,
        "Your organization does not allow unlocking with a PIN"
    );
    let mut record = record.context("PIN unlock is not set up for this account")?;
    let envelope = record
        .envelope
        .clone()
        .or_else(|| memory().get(&path).cloned())
        .context("Unlock with your master password once before using your PIN")?;
    if record.attempts >= MAX_PIN_ATTEMPTS {
        forget(base, account)?;
        bail!("Too many invalid PIN attempts. Unlock with your master password");
    }
    record.attempts += 1;
    write_record(&path, account, KIND, &record)?;
    if let Some(key) = open_envelope(&envelope, pin)? {
        record.attempts = 0;
        write_record(&path, account, KIND, &record)?;
        return Ok(key);
    }
    let left = MAX_PIN_ATTEMPTS - record.attempts;
    if left == 0 {
        forget(base, account)?;
        bail!(
            "Too many invalid PIN attempts. PIN unlock was removed; unlock with your master password"
        );
    }
    bail!("Invalid PIN. Attempts left: {left}")
}

/// After any successful unlock: clears the attempt count and rebuilds a memory-only envelope.
pub(crate) fn rearm(base: &Path, session: &Session) -> Result<()> {
    let account = session.saved_account()?;
    let (path, Some(mut record)) = read(base, &account)? else {
        return Ok(());
    };
    if let Some(sealed) = &record.sealed_pin
        && !memory().contains_key(&path)
    {
        let key = session.copy_account_key();
        let pin = unwrap(&key, b"harbor-pin-v1", sealed)?;
        let pin = std::str::from_utf8(&pin).context("Invalid saved PIN")?;
        let envelope = seal_envelope(&key, pin)?;
        memory().insert(path.clone(), envelope);
    }
    if record.attempts != 0 {
        record.attempts = 0;
        write_record(&path, &account, KIND, &record)?;
    }
    Ok(())
}

fn remove_record(path: &Path) -> Result<()> {
    memory().remove(path);
    remove_files(&[path.to_path_buf(), path.with_extension("pending")])
}

/// Removes every PIN trace of a signed-out account, including the policy marker.
pub(crate) fn forget(base: &Path, account: &SavedAccount) -> Result<()> {
    let path = record_path(base, account, KIND)?;
    remove_record(&path)?;
    remove_files(&[path.with_extension("blocked")])
}

/// Evaluates the RemoveUnlockWithPin policy; `None` means the Sync policy list was unreadable.
pub(crate) fn policy_forbids(sync: &Value) -> Option<bool> {
    use crate::password_prelogin::property;
    let organizations = property(property(sync, "Profile"), "Organizations").as_array();
    Some(crate::restrictions::policies(sync)?.iter().any(|policy| {
        if property(policy, "Type").as_u64() != Some(14)
            || property(policy, "Enabled").as_bool() != Some(true)
        {
            return false;
        }
        let owner = property(policy, "OrganizationId").as_str();
        // An organization missing from the profile cannot prove an exemption.
        organizations
            .into_iter()
            .flatten()
            .find(|org| {
                property(org, "Id")
                    .as_str()
                    .zip(owner)
                    .is_some_and(|(id, owner)| id.eq_ignore_ascii_case(owner))
            })
            .is_none_or(|org| {
                property(org, "Enabled").as_bool() != Some(false)
                    && property(org, "UsePolicies").as_bool() != Some(false)
                    && property(org, "IsProviderUser").as_bool() != Some(true)
                    && matches!(property(org, "Status").as_i64(), Some(1 | 2))
            })
    }))
}

/// Remembers the policy for offline restarts and drops PIN data while it applies.
pub(crate) fn apply_policy(base: &Path, account: &SavedAccount, forbidden: bool) -> Result<()> {
    let path = record_path(base, account, KIND)?;
    let marker = path.with_extension("blocked");
    if !forbidden {
        return remove_files(&[marker]);
    }
    remove_record(&path)?;
    fs::create_dir_all(marker.parent().context("Missing quick-unlock directory")?)?;
    fs::write(marker, b"1").context("Cannot record the PIN unlock policy")
}

impl DesktopVault {
    /// # Errors
    /// Reports invalid accounts and corrupt or pending PIN data.
    pub fn pin_status(&self, address: &str, email: &str) -> Result<UnlockStatus> {
        status(self.path(), &saved_account(address, email)?)
    }

    /// Sets or replaces the PIN of the open server account. Runs a slow KDF.
    ///
    /// # Errors
    /// Requires an open account with an offline cache, a long enough PIN and no blocking policy.
    pub fn enable_pin(&self, pin: &str, mode: UnlockMode) -> Result<()> {
        let session = self.quick_unlock_session()?;
        enable(
            self.path(),
            &session.saved_account()?,
            &session.copy_account_key(),
            pin,
            mode,
        )
    }

    /// Unlocks the saved encrypted vault offline with the PIN. Runs a slow KDF.
    ///
    /// # Errors
    /// Reports wrong PINs (the fifth removes PIN unlock), policy, stale keys and cache failures.
    pub fn unlock_with_pin(&mut self, address: &str, email: &str, pin: &str) -> Result<()> {
        let account = saved_account(address, email)?;
        self.open_saved(address, email, |base| {
            let key = check(base, &account, pin)?;
            Session::unlock_with_user_key(base, address, email, &key).context(
                "Cannot open the saved vault with this PIN; unlock with your master password and set the PIN again",
            )
        })
    }

    /// Removes the open account's PIN data, including corrupt or pending files.
    ///
    /// # Errors
    /// Requires an open server account and reports file removal failures.
    pub fn disable_pin(&self) -> Result<()> {
        let account = self.server_session()?.saved_account()?;
        remove_record(&record_path(self.path(), &account, KIND)?)
    }
}
