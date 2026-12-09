//! Protected logged-in account metadata, separate from vault keys and cache headers.
use crate::{
    device_seal,
    password_prelogin::property,
    server::{Endpoints, SavedAccount},
};
use anyhow::{Context, Result, ensure};
use base64::{Engine, engine::general_purpose::STANDARD};
use fs2::FileExt;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::{
    fs,
    io::{Read, Write},
    path::{Path, PathBuf},
};
use zeroize::Zeroizing;

const MAX_FILE: usize = 32 * 1024;
const FEATURE: &str = "innovation-sprint-shared-unlock-part-2";

/// The authenticated account's decryption method, never inferred from cached items.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Decryption {
    Standard,
    TrustedDevice,
    KeyConnector,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Draft {
    decryption: Decryption,
    has_master_password: Option<bool>,
    feature_enabled: bool,
}
impl Draft {
    pub(crate) fn authenticated(token: &Value, features: &Value) -> Result<Self> {
        ensure!(
            features.is_null() || features.is_object(),
            "Invalid account feature configuration"
        );
        let options = property(token, "UserDecryptionOptions");
        ensure!(
            options.is_null() || options.is_object(),
            "Invalid account decryption options"
        );
        let master = property(options, "HasMasterPassword");
        ensure!(
            master.is_null() || master.is_boolean(),
            "Invalid account master-password capability"
        );
        let trusted = property(options, "TrustedDeviceOption");
        let connector = property(options, "KeyConnectorOption");
        ensure!(
            (trusted.is_null() || trusted.is_object())
                && (connector.is_null() || connector.is_object()),
            "Invalid account decryption method"
        );
        let flag = &features[FEATURE];
        ensure!(
            flag.is_null() || flag.is_boolean(),
            "Invalid shared-unlock feature flag"
        );
        let connector_enabled = property(token, "ApiUseKeyConnector").as_bool() == Some(true)
            || (master.as_bool() == Some(false) && connector.is_object());
        Ok(Self {
            decryption: if connector_enabled {
                Decryption::KeyConnector
            } else if trusted.is_object() {
                Decryption::TrustedDevice
            } else {
                Decryption::Standard
            },
            has_master_password: master.as_bool(),
            feature_enabled: flag.as_bool() == Some(true),
        })
    }
}

/// A DPAPI-authenticated identity. It does not contain or unlock a vault key.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Account {
    account: SavedAccount,
    subject: String,
    web_vault_url: String,
    context: Draft,
}
impl Account {
    pub fn account(&self) -> &SavedAccount {
        &self.account
    }
    pub fn subject(&self) -> &str {
        &self.subject
    }
    pub fn web_vault_url(&self) -> &str {
        &self.web_vault_url
    }
    pub fn decryption(&self) -> Decryption {
        self.context.decryption
    }
    pub fn has_master_password(&self) -> Option<bool> {
        self.context.has_master_password
    }
    pub fn feature_enabled(&self) -> bool {
        self.context.feature_enabled
    }
    fn validate(&self) -> Result<()> {
        canonical(&self.account)?;
        let _: bitwarden_core::UserId = self
            .subject
            .parse()
            .context("Invalid protected account UUID")?;
        ensure!(
            self.web_vault_url == web_vault_url(&self.account)?,
            "Protected account web-vault URL changed"
        );
        Ok(())
    }
    /// Revalidates disk identity/settings and actual TDE proof before participation.
    /// # Errors
    /// Rejects changed/tampered/pending context, settings, or device proof.
    pub fn participates(&self, base: &Path, device: &str) -> Result<bool> {
        Ok(self.permits_live_sharing(base, device)? && self.context.feature_enabled)
    }
    pub(crate) fn permits_live_sharing(&self, base: &Path, device: &str) -> Result<bool> {
        ensure!(
            load(base, &self.account, device)?.as_ref() == Some(self),
            "Shared-unlock account context changed"
        );
        crate::server_cache::password_barrier(
            base,
            &Endpoints::new(&self.account.address)?,
            &self.account.email,
        )?;
        let state = crate::shared_unlock_state::Store::new(base, &self.account, &self.subject)?
            .complete_state()?;
        if state.settings.unlock_sharing_disabled {
            return Ok(false);
        }
        if self.context.decryption != Decryption::TrustedDevice {
            return Ok(true);
        }
        let proof = crate::trusted_device::Store::load(
            base,
            &Endpoints::new(&self.account.address)?,
            &self.account.email,
            &self.subject,
            device,
        )?;
        Ok(proof.choice() == crate::trusted_device::Choice::ThisDevice && proof.has_key())
    }
}

fn canonical(account: &SavedAccount) -> Result<Endpoints> {
    let endpoints = Endpoints::new(&account.address)?;
    ensure!(
        &SavedAccount::from_endpoints(&endpoints, &account.email)? == account,
        "Protected account identity is not canonical"
    );
    Ok(endpoints)
}
fn web_vault_url(account: &SavedAccount) -> Result<String> {
    canonical(account)?;
    Ok(match account.address.as_str() {
        "Bitwarden US" => "https://vault.bitwarden.com".into(),
        "Bitwarden EU" => "https://vault.bitwarden.eu".into(),
        address => address.into(),
    })
}
fn path(base: &Path, account: &SavedAccount) -> Result<PathBuf> {
    let primary = crate::server_cache::account_path(base, &canonical(account)?, &account.email)?;
    Ok(base.with_extension("account-contexts").join(
        primary
            .file_name()
            .context("Invalid account context filename")?,
    ))
}
#[derive(Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
struct Binding {
    account: SavedAccount,
    device: String,
}
impl Binding {
    fn new(account: &SavedAccount, device: &str) -> Result<Self> {
        canonical(account)?;
        crate::server::validate_identifier(device)?;
        Ok(Self {
            account: account.clone(),
            device: device.into(),
        })
    }
    fn entropy(&self) -> Result<Vec<u8>> {
        let mut out = b"harbor-logged-in-account-context-v1\0".to_vec();
        out.extend(serde_json::to_vec(self)?);
        Ok(out)
    }
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Protected {
    binding: Binding,
    account: Account,
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Envelope {
    version: u32,
    account: SavedAccount,
    sealed: String,
}

/// Reads only a protected account context; absent metadata never falls back to a cache header.
/// # Errors
/// Reports bad bindings, corrupt/oversized/pending records and unavailable DPAPI.
pub fn load(base: &Path, account: &SavedAccount, device: &str) -> Result<Option<Account>> {
    Binding::new(account, device)?;
    let path = path(base, account)?;
    if !path.try_exists()? && !path.with_extension("pending").try_exists()? {
        return Ok(None);
    }
    let _lock = lock(&path)?;
    read(base, account, device)
}

fn read(base: &Path, account: &SavedAccount, device: &str) -> Result<Option<Account>> {
    let binding = Binding::new(account, device)?;
    let path = path(base, account)?;
    ensure!(
        !path.with_extension("pending").try_exists()?,
        "Account context has a pending update"
    );
    let file = match fs::File::open(path) {
        Ok(file) => file,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(error.into()),
    };
    let mut bytes = Vec::new();
    file.take(MAX_FILE as u64 + 1).read_to_end(&mut bytes)?;
    ensure!(
        bytes.len() <= MAX_FILE,
        "Account context exceeds its size limit"
    );
    let envelope: Envelope = serde_json::from_slice(&bytes)
        .map_err(|_| anyhow::anyhow!("Invalid protected account context"))?;
    ensure!(
        envelope.version == 1 && envelope.account == *account,
        "Account context identity or version changed"
    );
    let sealed = STANDARD
        .decode(envelope.sealed)
        .context("Invalid account context encoding")?;
    let plain = device_seal::open(&sealed, &binding.entropy()?)?;
    ensure!(
        plain.len() <= 8192,
        "Protected account context exceeds its size limit"
    );
    let record: Protected = serde_json::from_slice(&plain)
        .map_err(|_| anyhow::anyhow!("Invalid protected account metadata"))?;
    ensure!(
        record.binding == binding && record.account.account == *account,
        "Protected account binding changed"
    );
    record.account.validate()?;
    Ok(Some(record.account))
}
fn lock(path: &Path) -> Result<fs::File> {
    fs::create_dir_all(path.parent().context("Missing account context directory")?)?;
    let file = fs::OpenOptions::new()
        .create(true)
        .truncate(false)
        .read(true)
        .write(true)
        .open(path.with_extension("lock"))?;
    file.lock_exclusive()
        .context("Cannot lock account context")?;
    Ok(file)
}
fn catalog_lock(base: &Path) -> Result<fs::File> {
    fs::create_dir_all(base.parent().context("Missing account context parent")?)?;
    let file = fs::OpenOptions::new()
        .create(true)
        .truncate(false)
        .read(true)
        .write(true)
        .open(base.with_extension("account-contexts.lock"))?;
    // Serialize enumeration with membership changes before taking any account lock.
    file.lock_exclusive()
        .context("Cannot lock account context catalog")?;
    Ok(file)
}
pub(crate) fn save(
    base: &Path,
    account: &SavedAccount,
    subject: &str,
    device: &str,
    context: &Draft,
) -> Result<()> {
    let record = Account {
        account: account.clone(),
        subject: subject.into(),
        web_vault_url: web_vault_url(account)?,
        context: context.clone(),
    };
    record.validate()?;
    let binding = Binding::new(account, device)?;
    let path = path(base, account)?;
    let _catalog = catalog_lock(base)?;
    let _lock = lock(&path)?;
    let previous = read(base, account, device)?;
    if let Some(previous) = previous {
        ensure!(
            previous.subject == subject,
            "Protected account subject changed; sign out before replacing it"
        );
        if previous == record {
            return Ok(());
        }
    }
    let entropy = binding.entropy()?;
    let plain = Zeroizing::new(serde_json::to_vec(&Protected {
        binding,
        account: record,
    })?);
    ensure!(
        plain.len() <= 8192,
        "Account context metadata exceeds its size limit"
    );
    let sealed = device_seal::seal(&plain, &entropy)?;
    let bytes = serde_json::to_vec(&Envelope {
        version: 1,
        account: account.clone(),
        sealed: STANDARD.encode(&sealed),
    })?;
    ensure!(
        bytes.len() <= MAX_FILE,
        "Protected account context exceeds its size limit"
    );
    let mut file = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(path.with_extension("pending"))
        .context("Cannot stage account context; previous data retained")?;
    file.write_all(&bytes)?;
    file.sync_all()?;
    drop(file);
    fs::rename(path.with_extension("pending"), path)
        .context("Cannot replace account context; previous and pending files retained")
}
pub(crate) fn forget(base: &Path, account: &SavedAccount) -> Result<()> {
    let path = path(base, account)?;
    let _catalog = catalog_lock(base)?;
    if !path
        .parent()
        .context("Missing account context directory")?
        .try_exists()?
    {
        return Ok(());
    }
    let _lock = lock(&path)?;
    for path in [&path, &path.with_extension("pending")] {
        match fs::remove_file(path) {
            Ok(()) => {}
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
            Err(error) => return Err(error).context("Cannot forget protected account context"),
        }
    }
    Ok(())
}
/// Enumerates validated logged-in contexts; one invalid record reports an error.
/// # Errors
/// Rejects invalid filenames, DPAPI bindings and pending records without exposing keys.
pub fn accounts(base: &Path, device: &str) -> Result<Vec<Account>> {
    let _catalog = catalog_lock(base)?;
    let entries = match fs::read_dir(base.with_extension("account-contexts")) {
        Ok(entries) => entries,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(error) => return Err(error.into()),
    };
    let mut result = Vec::new();
    for entry in entries {
        let entry = entry?;
        ensure!(
            entry.file_type()?.is_file(),
            "Unexpected directory in account contexts"
        );
        match entry.path().extension().and_then(|v| v.to_str()) {
            Some("lock") => continue,
            Some("pending") => anyhow::bail!("Account context has a pending update"),
            Some("json") => {}
            _ => anyhow::bail!("Unexpected account context file"),
        }
        let file = fs::File::open(entry.path())?;
        let mut bytes = Vec::new();
        file.take(MAX_FILE as u64 + 1).read_to_end(&mut bytes)?;
        ensure!(
            bytes.len() <= MAX_FILE,
            "Account context exceeds its size limit"
        );
        let envelope: Envelope = serde_json::from_slice(&bytes)
            .map_err(|_| anyhow::anyhow!("Invalid protected account context"))?;
        ensure!(
            path(base, &envelope.account)? == entry.path(),
            "Account context filename changed"
        );
        result.push(load(base, &envelope.account, device)?.context("Account context disappeared")?);
    }
    result.sort_by(|a, b| {
        (&a.account.email, &a.account.address).cmp(&(&b.account.email, &b.account.address))
    });
    Ok(result)
}
