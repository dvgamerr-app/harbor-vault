//! Account-scoped encrypted snapshots; never used as an online-login fallback.
use anyhow::{Context, Result, ensure};
use base64::{Engine, engine::general_purpose::STANDARD};
use rand::{RngCore, rngs::OsRng};
use ring::{aead, hmac};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::{
    collections::HashMap,
    fs,
    io::{Read, Write},
    path::{Path, PathBuf},
};
use zeroize::{Zeroize, Zeroizing};

const MAX_FILE: u64 = 96 * 1024 * 1024;
const MAX_PLAINTEXT: usize = 64 * 1024 * 1024;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SavedAccount {
    pub email: String,
    pub address: String,
}
impl SavedAccount {
    /// Canonicalizes an account identity without loading or authenticating its vault.
    ///
    /// # Errors
    /// Rejects invalid email or endpoints that cannot represent a supported environment.
    pub fn from_endpoints(endpoints: &crate::server::Endpoints, email: &str) -> Result<Self> {
        let email = email.trim().to_lowercase();
        ensure!(
            email.contains('@') && email.len() <= 320 && !email.chars().any(char::is_control),
            "Invalid saved account email"
        );
        for region in ["Bitwarden US", "Bitwarden EU"] {
            let known = crate::server::Endpoints::new(region)?;
            if known.api == endpoints.api && known.identity == endpoints.identity {
                return Ok(Self {
                    email,
                    address: region.into(),
                });
            }
        }
        let address = endpoints
            .api
            .strip_suffix("/api")
            .context("Unsupported saved server endpoints")?
            .to_string();
        let canonical = crate::server::Endpoints::new(&address)?;
        ensure!(
            canonical.api == endpoints.api && canonical.identity == endpoints.identity,
            "Saved server endpoints do not match"
        );
        Ok(Self { email, address })
    }
}
#[derive(Default)]
pub struct SavedAccounts {
    pub accounts: Vec<SavedAccount>,
    pub errors: Vec<String>,
}

#[derive(Deserialize)]
struct AccountMetadata {
    header: Header,
    #[serde(rename = "nonce")]
    _nonce: serde::de::IgnoredAny,
    #[serde(rename = "ciphertext")]
    _ciphertext: serde::de::IgnoredAny,
}

fn saved_account(base: &Path, path: &Path) -> Result<SavedAccount> {
    let header = read_header(path)?;
    ensure!(
        header.version != 3,
        "Shared cache cannot be a password-cache account"
    );
    header.validate_format()?;
    account_from_header(base, path, header)
}

fn read_header(path: &Path) -> Result<Header> {
    let file = fs::File::open(path)?;
    ensure!(
        file.metadata()?.len() <= MAX_FILE,
        "Saved account exceeds its size limit"
    );
    let mut reader = std::io::BufReader::new(file.take(MAX_FILE + 1));
    let metadata: AccountMetadata = serde_json::from_reader(&mut reader)
        .map_err(|_| anyhow::anyhow!("Invalid saved account metadata"))?;
    ensure!(
        reader.get_ref().limit() > 0,
        "Saved account exceeds its size limit"
    );
    Ok(metadata.header)
}

fn account_from_header(base: &Path, path: &Path, header: Header) -> Result<SavedAccount> {
    ensure!(
        header.email == header.email.trim().to_lowercase()
            && !header.email.chars().any(char::is_control),
        "Invalid saved account email"
    );
    let mut address = None;
    for region in ["Bitwarden US", "Bitwarden EU"] {
        let endpoints = crate::server::Endpoints::new(region)?;
        if endpoints.api == header.api && endpoints.identity == header.identity {
            address = Some(region.to_string());
            break;
        }
    }
    let address = match address {
        Some(address) => address,
        None => header
            .api
            .strip_suffix("/api")
            .context("Unsupported saved server endpoints")?
            .to_string(),
    };
    let endpoints = crate::server::Endpoints::new(&address)?;
    ensure!(
        endpoints.api == header.api && endpoints.identity == header.identity,
        "Saved server endpoints do not match"
    );
    ensure!(
        account_path(base, &endpoints, &header.email)? == path,
        "Saved account filename does not match its identity"
    );
    Ok(SavedAccount {
        email: header.email,
        address,
    })
}

pub(crate) fn list(base: &Path) -> Result<SavedAccounts> {
    let directory = match fs::read_dir(base.with_extension("accounts")) {
        Ok(directory) => directory,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            return Ok(SavedAccounts::default());
        }
        Err(error) => return Err(error.into()),
    };
    let mut catalog = SavedAccounts::default();
    for entry in directory {
        let result = (|| -> Result<Option<SavedAccount>> {
            let entry = entry?;
            if !entry.file_type()?.is_file()
                || entry.path().extension().is_none_or(|value| value != "json")
            {
                return Ok(None);
            }
            Ok(Some(saved_account(base, &entry.path())?))
        })();
        match result {
            Ok(Some(account)) => catalog.accounts.push(account),
            Ok(None) => {}
            Err(error) => catalog
                .errors
                .push(format!("Saved account could not be read: {error}")),
        }
    }
    catalog
        .accounts
        .sort_by(|a, b| (&a.email, &a.address).cmp(&(&b.email, &b.address)));
    catalog.errors.sort();
    Ok(catalog)
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Header {
    version: u32,
    api: String,
    identity: String,
    email: String,
    kdf: Value,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    password_unlock: Option<PasswordUnlock>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    subject: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    payload_version: Option<u32>,
}
#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct PasswordUnlock {
    key: Option<String>,
    master: Option<MasterUnlock>,
}
#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct MasterUnlock {
    kdf: Value,
    salt: String,
    wrapped: String,
}
struct OpenedKey {
    cache_key: Zeroizing<[u8; 32]>,
    account_key: Option<Zeroizing<Vec<u8>>>,
}
impl Header {
    pub(crate) fn new(endpoints: &crate::server::Endpoints, email: &str, kdf: Value) -> Self {
        let mut settings = serde_json::json!({
            "kdf": kdf["kdf"], "kdfIterations": kdf["kdfIterations"],
            "kdfMemory": kdf["kdfMemory"], "kdfParallelism": kdf["kdfParallelism"],
        });
        if let Some(salt) = kdf.get("kdfSalt") {
            settings["kdfSalt"] = salt.clone();
        }
        settings["kdfSaltNormalization"] = "ecmascript".into();
        Self {
            version: 1,
            api: endpoints.api.clone(),
            identity: endpoints.identity.clone(),
            email: email.trim().to_lowercase(),
            kdf: settings,
            password_unlock: None,
            subject: None,
            payload_version: None,
        }
    }

    fn derive_master(&self, password: &str) -> Result<Zeroizing<[u8; 32]>> {
        let salt = crate::password_prelogin::salt(&self.kdf, &self.email)?;
        match self.kdf.get("kdfSaltNormalization") {
            None => crate::server::derive_unlock(password, salt, &self.kdf),
            Some(Value::String(mode)) if mode == "ecmascript" => {
                crate::server::derive(password, salt, &self.kdf)
            }
            _ => anyhow::bail!("Unsupported cached password normalization"),
        }
    }
    fn validate_format(&self) -> Result<()> {
        ensure!(
            self.payload_version.is_none() || matches!(self.payload_version, Some(2..=16)),
            "Unsupported saved account payload version"
        );
        if self.version == 3 {
            let subject = self
                .subject
                .as_deref()
                .context("Missing shared-cache subject")?;
            let _: bitwarden_core::UserId =
                subject.parse().context("Invalid shared-cache subject")?;
            ensure!(
                self.password_unlock.is_none() && self.kdf.is_null(),
                "Unexpected shared-cache password metadata"
            );
            return Ok(());
        }
        ensure!(
            self.subject.is_none(),
            "Unexpected password-cache subject metadata"
        );
        match (self.version, &self.password_unlock) {
            (1, None) => Ok(()),
            (2, Some(unlock)) => {
                ensure!(
                    serde_json::to_vec(unlock)?.len() <= 128 * 1024,
                    "Cached password-unlock metadata exceeds its size limit"
                );
                if let Some(master) = &unlock.master {
                    crate::server::validate_kdf(&master.kdf)?;
                    ensure!(master.salt.len() <= 1024, "Cached unlock salt is too long");
                    ensure!(
                        master.wrapped.starts_with("2."),
                        "Unsupported cached account-key wrapping"
                    );
                    bitwarden_crypto::EncString::parse_strict(&master.wrapped)
                        .context("Invalid cached account-key wrapping")?;
                } else {
                    ensure!(
                        unlock.key.as_ref().is_some_and(|key| key.starts_with("2.")),
                        "Missing cached account-key wrapping"
                    );
                    bitwarden_crypto::EncString::parse_strict(
                        unlock
                            .key
                            .as_deref()
                            .context("Missing cached encrypted account key")?,
                    )
                    .context("Invalid cached account-key wrapping")?;
                }
                Ok(())
            }
            _ => anyhow::bail!("Unsupported saved account version or unlock metadata"),
        }
    }
    fn open_key(&self, password: &str) -> Result<OpenedKey> {
        self.validate_format()?;
        ensure!(
            self.version != 3,
            "Shared cache has no master-password proof"
        );
        let Some(unlock) = &self.password_unlock else {
            let master = self.derive_master(password)?;
            return Ok(OpenedKey {
                cache_key: encryption_key(&master),
                account_key: None,
            });
        };
        let key = if let Some(master) = &unlock.master {
            let derived = crate::server::derive_unlock(password, &master.salt, &master.kdf)?;
            crate::server::decrypt(&master.wrapped, &crate::server::stretch(&*derived))
                .map_err(|_| anyhow::anyhow!(WRONG_PASSWORD))?
        } else {
            let derived = self.derive_master(password)?;
            crate::server::decrypt(
                unlock
                    .key
                    .as_deref()
                    .context("Missing cached encrypted account key")?,
                &crate::server::stretch(&*derived),
            )
            .map_err(|_| anyhow::anyhow!(WRONG_PASSWORD))?
        };
        let cache_key = user_encryption_key(&key);
        Ok(OpenedKey {
            cache_key,
            account_key: Some(key),
        })
    }
}

const WRONG_PASSWORD: &str = "Master password is incorrect or the saved vault was modified";

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Envelope {
    header: Header,
    nonce: String,
    ciphertext: String,
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Snapshot {
    pub access: Zeroizing<String>,
    pub refresh: Zeroizing<String>,
    pub account_key: Zeroizing<Vec<u8>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub modern: Option<crate::server_blob::State>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub organization_keys: Option<crate::server_org::EncryptedKeys>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub organization_directory: Option<crate::organizations::Directory>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub send_inventory: Option<crate::send_inventory::Inventory>,
    pub data: crate::vault::Contents,
    pub raw: HashMap<String, Value>,
    pub folders: HashMap<String, String>,
    pub skipped: usize,
    #[serde(default)]
    pub premium: bool,
    #[serde(
        default,
        skip_serializing_if = "crate::export_policy::ExportPolicy::is_unknown"
    )]
    pub export_policy: crate::export_policy::ExportPolicy,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_sync: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pending_events: Option<crate::ownership_events::Queue>,
}

impl Snapshot {
    fn payload_version(&self) -> Result<Option<u32>> {
        if let Some(queue) = &self.pending_events {
            queue.validate(
                self.organization_keys
                    .as_ref()
                    .and_then(|keys| keys.subject()),
            )?;
        }
        let failed: std::collections::HashSet<_> = self
            .data
            .items
            .iter()
            .filter(|item| item.decryption_failure)
            .map(|item| item.id.as_str())
            .collect();
        let organizations = self
            .raw
            .iter()
            .any(|(id, raw)| !raw["organizationId"].is_null() && !failed.contains(id.as_str()));
        ensure!(
            !organizations || self.organization_keys.is_some(),
            "Organization cache records require encrypted key metadata"
        );
        let timeout_policy = self
            .organization_directory
            .as_ref()
            .is_some_and(|directory| directory.timeout_policy().is_some());
        if let Some(inventory) = &self.send_inventory {
            inventory.validate(None)?;
            return Ok(Some(if timeout_policy {
                16
            } else if inventory.uses_deletion_queue() {
                15
            } else {
                14
            }));
        }
        if timeout_policy {
            return Ok(Some(16));
        }
        if self
            .organization_directory
            .as_ref()
            .is_some_and(crate::organizations::Directory::uses_send_metadata)
        {
            return Ok(Some(13));
        }
        if self
            .pending_events
            .as_ref()
            .is_some_and(crate::ownership_events::Queue::uses_cipher_metadata)
        {
            return Ok(Some(12));
        }
        if self.pending_events.is_some()
            || self
                .organization_directory
                .as_ref()
                .is_some_and(crate::organizations::Directory::uses_event_metadata)
        {
            return Ok(Some(11));
        }
        if self
            .organization_directory
            .as_ref()
            .is_some_and(crate::organizations::Directory::uses_migration_metadata)
        {
            return Ok(Some(10));
        }
        if self
            .organization_directory
            .as_ref()
            .is_some_and(crate::organizations::Directory::uses_attachment_storage_metadata)
        {
            return Ok(Some(9));
        }
        if self
            .organization_directory
            .as_ref()
            .is_some_and(crate::organizations::Directory::uses_view_metadata)
        {
            return Ok(Some(8));
        }
        if self
            .organization_directory
            .as_ref()
            .is_some_and(crate::organizations::Directory::uses_restricted_metadata)
        {
            return Ok(Some(7));
        }
        if self
            .organization_directory
            .as_ref()
            .is_some_and(crate::organizations::Directory::uses_creation_metadata)
        {
            return Ok(Some(6));
        }
        if self.data.items.iter().any(|item| item.decryption_failure) {
            return Ok(Some(5));
        }
        if self.organization_directory.is_some() {
            return Ok(Some(4));
        }
        match (&self.organization_keys, organizations) {
            (None, false) => Ok(None),
            (Some(_), false) => Ok(Some(2)),
            (Some(_), true) => Ok(Some(3)),
            (None, true) => {
                anyhow::bail!("Organization cache records require encrypted key metadata")
            }
        }
    }
}

#[derive(Clone)]
pub(crate) struct Cache {
    header: Header,
    key: Zeroizing<[u8; 32]>,
    path: Option<PathBuf>,
}

pub(crate) fn account_path(
    base: &Path,
    endpoints: &crate::server::Endpoints,
    email: &str,
) -> Result<PathBuf> {
    ensure!(
        email.contains('@') && email.len() <= 320,
        "Enter your account email"
    );
    let identity = serde_json::to_vec(&(&endpoints.api, &endpoints.identity, email))?;
    let hash: String = Sha256::digest(identity)
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect();
    Ok(base.with_extension("accounts").join(format!("{hash}.json")))
}

pub(crate) fn require_password_change(
    base: &Path,
    endpoints: &crate::server::Endpoints,
    email: &str,
) -> Result<()> {
    let path = account_path(base, endpoints, email)?.with_extension("password-change-required");
    let mut directory = fs::DirBuilder::new();
    directory.recursive(true);
    let mut options = fs::OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt};
        directory.mode(0o700);
        options.mode(0o600);
    }
    directory.create(path.parent().context("Missing account directory")?)?;
    match options.open(&path) {
        Ok(mut file) => {
            file.write_all(b"1")?;
            file.sync_all()?;
        }
        Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => {
            validate_change_marker(&path)?;
        }
        Err(error) => return Err(error).context("Cannot preserve required password change"),
    }
    Ok(())
}

fn validate_change_marker(path: &Path) -> Result<()> {
    let mut bytes = Vec::new();
    fs::File::open(path)?.take(2).read_to_end(&mut bytes)?;
    ensure!(bytes == b"1", "Invalid password-change marker");
    Ok(())
}

pub(crate) fn forget_account(
    base: &Path,
    endpoints: &crate::server::Endpoints,
    email: &str,
) -> Result<()> {
    crate::shared_unlock_account::forget(
        base,
        &crate::server::SavedAccount::from_endpoints(endpoints, email)?,
    )?;
    forget_password_account(base, endpoints, email)?;
    Cache::remove_files(&shared_path(base, endpoints, email)?)
}

pub(crate) fn forget_password_account(
    base: &Path,
    endpoints: &crate::server::Endpoints,
    email: &str,
) -> Result<()> {
    // Quick-unlock data only ever opens this cache, so it must not outlive it.
    let account = crate::server::SavedAccount::from_endpoints(endpoints, email)?;
    crate::pin_unlock::forget(base, &account)?;
    crate::biometric_unlock::forget(base, &account)?;
    Cache::remove_files(&account_path(base, endpoints, email)?)
}

fn shared_path(base: &Path, endpoints: &crate::server::Endpoints, email: &str) -> Result<PathBuf> {
    let primary = account_path(base, endpoints, email)?;
    Ok(base.with_extension("shared-accounts").join(
        primary
            .file_name()
            .context("Missing shared-cache filename")?,
    ))
}

#[cfg(target_os = "windows")]
pub(crate) fn has_shared_account(
    base: &Path,
    endpoints: &crate::server::Endpoints,
    email: &str,
) -> Result<bool> {
    let path = shared_path(base, endpoints, email)?;
    Ok(path.try_exists()?)
}

fn file_digest(path: &Path) -> Result<[u8; 32]> {
    let mut file = fs::File::open(path)?.take(MAX_FILE + 1);
    let mut digest = Sha256::new();
    let mut total = 0;
    let mut buffer = [0; 65536];
    loop {
        let count = file.read(&mut buffer)?;
        if count == 0 {
            break;
        }
        total += count as u64;
        ensure!(total <= MAX_FILE, "Cache backup exceeds its size limit");
        digest.update(&buffer[..count]);
    }
    Ok(digest.finalize().into())
}

fn read_envelope(
    path: &Path,
    endpoints: &crate::server::Endpoints,
    email: &str,
) -> Result<Envelope> {
    let file = fs::File::open(path)
        .context("No saved vault for this account and server; sign in online first")?;
    let mut bytes = Vec::new();
    file.take(MAX_FILE + 1).read_to_end(&mut bytes)?;
    ensure!(
        bytes.len() as u64 <= MAX_FILE,
        "Account cache exceeds its size limit"
    );
    let envelope: Envelope =
        serde_json::from_slice(&bytes).context("Invalid saved account cache")?;
    ensure!(
        envelope.header.api == endpoints.api
            && envelope.header.identity == endpoints.identity
            && envelope.header.email == email,
        "Saved account cache identity or format does not match"
    );
    envelope.header.validate_format()?;
    Ok(envelope)
}

pub(crate) fn password_barrier(
    base: &Path,
    endpoints: &crate::server::Endpoints,
    email: &str,
) -> Result<()> {
    ensure!(
        !account_path(base, endpoints, email)?
            .with_extension("password-change-required")
            .try_exists()?,
        "Sign in online to update your master password before unlocking this saved vault"
    );
    Ok(())
}

fn preserve_v1(path: &Path) -> Result<()> {
    if !path.try_exists()? || read_header(path)?.version != 1 {
        return Ok(());
    }
    let backup = path.with_extension("legacy-v1");
    if backup.try_exists()? {
        ensure!(
            file_digest(path)? == file_digest(&backup)?,
            "Existing v1 backup differs; original cache retained"
        );
        return Ok(());
    }
    let mut options = fs::OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    let mut target = options.open(backup)?;
    let count = std::io::copy(&mut fs::File::open(path)?.take(MAX_FILE + 1), &mut target)?;
    ensure!(count <= MAX_FILE, "Cache backup exceeds its size limit");
    target.sync_all()?;
    Ok(())
}

fn encryption_key(master: &[u8; 32]) -> Zeroizing<[u8; 32]> {
    let key = hmac::Key::new(hmac::HMAC_SHA256, master);
    let mut derived = Zeroizing::new([0; 32]);
    derived.copy_from_slice(hmac::sign(&key, b"harbor-server-cache-v1").as_ref());
    derived
}
fn user_encryption_key(key: &[u8]) -> Zeroizing<[u8; 32]> {
    let mut derived = Zeroizing::new([0; 32]);
    derived.copy_from_slice(
        hmac::sign(
            &hmac::Key::new(hmac::HMAC_SHA256, key),
            b"harbor-server-cache-user-key-v2",
        )
        .as_ref(),
    );
    derived
}

fn shared_encryption_key(key: &[u8]) -> Zeroizing<[u8; 32]> {
    let mut derived = Zeroizing::new([0; 32]);
    derived.copy_from_slice(
        hmac::sign(
            &hmac::Key::new(hmac::HMAC_SHA256, key),
            b"harbor-server-shared-cache-v1",
        )
        .as_ref(),
    );
    derived
}

impl Cache {
    pub(crate) fn allow_online_unlock(&self) -> Result<()> {
        let path = self
            .path
            .as_ref()
            .context("No account cache is attached")?
            .with_extension("password-change-required");
        if path.try_exists()? {
            validate_change_marker(&path)?;
        }
        match fs::remove_file(path) {
            Ok(()) => Ok(()),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(()),
            Err(error) => Err(error).context("Cannot complete online password verification"),
        }
    }
    pub(crate) fn verify_password(&self, password: &str) -> Result<()> {
        ensure!(!password.is_empty(), "Enter your master password");
        let candidate = self.header.open_key(password)?.cache_key;
        let verifier = hmac::Key::new(hmac::HMAC_SHA256, &*self.key);
        let proof = hmac::sign(&verifier, b"harbor-item-reprompt-v1");
        hmac::verify(
            &hmac::Key::new(hmac::HMAC_SHA256, &*candidate),
            b"harbor-item-reprompt-v1",
            proof.as_ref(),
        )
        .map_err(|_| anyhow::anyhow!("Master password is incorrect"))
    }

    /// False for an account that is only unlocked by SSO, a device or another app.
    pub(crate) fn has_password(&self) -> bool {
        self.header.version != 3
    }

    /// Proves the master password to the server, after checking it here.
    pub(crate) fn authentication_hash(&self, password: &str) -> Result<Zeroizing<String>> {
        self.verify_password(password)?;
        let master = self.header.derive_master(password)?;
        let mut hash = Zeroizing::new([0u8; 32]);
        ring::pbkdf2::derive(
            ring::pbkdf2::PBKDF2_HMAC_SHA256,
            std::num::NonZeroU32::MIN,
            password.as_bytes(),
            &*master,
            &mut *hash,
        );
        Ok(Zeroizing::new(
            base64::engine::general_purpose::STANDARD.encode(*hash),
        ))
    }

    /// The salt the server stated for sign-in; without one it is the email address.
    pub(crate) fn stated_salt(&self) -> Option<&str> {
        self.header.kdf["kdfSalt"].as_str()
    }

    pub(crate) fn export_kdf(&self) -> &Value {
        &self.header.kdf
    }

    #[cfg(test)]
    pub(crate) fn new(header: Header, master: &[u8; 32]) -> Self {
        Self {
            header,
            key: encryption_key(master),
            path: None,
        }
    }
    pub(crate) fn from_master(mut header: Header, master: &[u8; 32], key: &[u8]) -> Result<Self> {
        header.version = 2;
        header.password_unlock = Some(PasswordUnlock {
            key: Some(crate::server::encrypt(
                key,
                &crate::server::stretch(master),
            )?),
            master: None,
        });
        header.validate_format()?;
        Ok(Self {
            header,
            key: user_encryption_key(key),
            path: None,
        })
    }
    pub(crate) fn upgrade(&self, password: &str, key: &[u8]) -> Result<Option<Self>> {
        if self.header.version != 1 {
            return Ok(None);
        }
        self.verify_password(password)?;
        let master = self.header.derive_master(password)?;
        let mut upgraded = Self::from_master(self.header.clone(), &master, key)?;
        upgraded.path = self.path.clone();
        Ok(Some(upgraded))
    }
    pub(crate) fn shared(
        base: &Path,
        endpoints: &crate::server::Endpoints,
        email: &str,
        subject: &str,
        key: &[u8],
    ) -> Result<Self> {
        let mut header = Header::new(endpoints, email, Value::Null);
        header.version = 3;
        header.kdf = Value::Null;
        header.subject = Some(subject.into());
        header.validate_format()?;
        let path = shared_path(base, endpoints, email)?;
        if path.try_exists()? {
            let previous = read_header(&path)?;
            previous.validate_format()?;
            ensure!(
                previous.version == 3
                    && previous.api == header.api
                    && previous.identity == header.identity
                    && previous.email == header.email
                    && previous.subject == header.subject,
                "Previous shared-cache identity changed; retained unchanged"
            );
        }
        Ok(Self {
            header,
            key: shared_encryption_key(key),
            path: Some(path),
        })
    }
    pub(crate) fn from_user_key(
        endpoints: &crate::server::Endpoints,
        email: &str,
        settings: Value,
        token: &Value,
        key: &[u8],
    ) -> Result<Option<Self>> {
        use crate::password_prelogin::property;
        let options = property(token, "UserDecryptionOptions");
        ensure!(
            options.is_null() || options.is_object(),
            "Invalid account decryption options"
        );
        let has_password = property(options, "HasMasterPassword");
        ensure!(
            has_password.is_null() || has_password.is_boolean(),
            "Invalid master-password capability"
        );
        if has_password.as_bool() == Some(false) {
            return Ok(None);
        }
        let nested = property(options, "MasterPasswordUnlock");
        ensure!(
            nested.is_null() || nested.is_object(),
            "Invalid master-password unlock data"
        );
        let flat = property(token, "Key");
        ensure!(
            flat.is_null() || flat.is_string(),
            "Invalid encrypted account key"
        );
        let flat = flat
            .as_str()
            .filter(|value| !value.is_empty())
            .map(str::to_owned);
        let master = if nested.is_null() {
            if flat.is_none() {
                return Ok(None);
            }
            None
        } else {
            Some(MasterUnlock {
                kdf: crate::password_prelogin::settings(property(nested, "Kdf"))?,
                salt: property(nested, "Salt")
                    .as_str()
                    .context("Missing unlock salt")?
                    .into(),
                wrapped: property(nested, "MasterKeyEncryptedUserKey")
                    .as_str()
                    .context("Missing encrypted account key")?
                    .into(),
            })
        };
        let mut header = Header::new(endpoints, email, settings);
        if let Some(master) = &master {
            header.kdf = master.kdf.clone();
            header.kdf["kdfSalt"] = master.salt.clone().into();
            header.kdf["kdfSaltNormalization"] = "ecmascript".into();
        }
        header.version = 2;
        header.password_unlock = Some(PasswordUnlock { key: flat, master });
        header.validate_format()?;
        Ok(Some(Self {
            header,
            key: user_encryption_key(key),
            path: None,
        }))
    }

    pub(crate) fn attach(&mut self, base: &Path) -> Result<()> {
        self.path = Some(account_path(
            base,
            &crate::server::Endpoints {
                api: self.header.api.clone(),
                identity: self.header.identity.clone(),
            },
            &self.header.email,
        )?);
        Ok(())
    }

    fn cipher(&self) -> Result<aead::LessSafeKey> {
        Ok(aead::LessSafeKey::new(
            aead::UnboundKey::new(&aead::AES_256_GCM, &*self.key)
                .map_err(|_| anyhow::anyhow!("Cannot initialize account cache encryption"))?,
        ))
    }

    pub(crate) fn write(&self, mut snapshot: Snapshot) -> Result<()> {
        let Some(path) = &self.path else {
            return Ok(());
        };
        let mut header = self.header.clone();
        header.payload_version = snapshot.payload_version()?;
        header.validate_format()?;
        if let Some(keys) = &snapshot.organization_keys {
            keys.validate(header.subject.as_deref())?;
        }
        if let Some(inventory) = &snapshot.send_inventory {
            inventory.validate(
                header
                    .subject
                    .as_deref()
                    .or_else(|| {
                        snapshot
                            .organization_keys
                            .as_ref()
                            .and_then(|keys| keys.subject())
                    })
                    .or_else(|| {
                        snapshot
                            .modern
                            .as_ref()
                            .and_then(|modern| modern.user_id.as_deref())
                    }),
            )?;
        }
        if let Some(directory) = &snapshot.organization_directory {
            directory.validate(header.subject.as_deref().or_else(|| {
                snapshot
                    .organization_keys
                    .as_ref()
                    .and_then(|keys| keys.subject())
            }))?;
        }
        if self.header.version >= 2 {
            // The v2 password wrapper recovers this key; avoid encrypting a duplicate under itself.
            snapshot.account_key.zeroize();
        }
        let mut plaintext = Zeroizing::new(serde_json::to_vec(&snapshot)?);
        ensure!(
            plaintext.len() <= MAX_PLAINTEXT,
            "Account cache exceeds 64 MiB"
        );
        let mut nonce = [0; 12];
        OsRng.fill_bytes(&mut nonce);
        self.cipher()?
            .seal_in_place_append_tag(
                aead::Nonce::assume_unique_for_key(nonce),
                aead::Aad::from(serde_json::to_vec(&header)?),
                &mut *plaintext,
            )
            .map_err(|_| anyhow::anyhow!("Account cache encryption failed"))?;
        let envelope = serde_json::json!({"header":header,"nonce":STANDARD.encode(nonce),"ciphertext":STANDARD.encode(&*plaintext)});
        let bytes = serde_json::to_vec(&envelope)?;
        ensure!(
            bytes.len() as u64 <= MAX_FILE,
            "Account cache file exceeds its size limit"
        );
        let directory = path.parent().context("No account cache directory")?;
        let mut directory_builder = fs::DirBuilder::new();
        #[cfg(unix)]
        {
            use std::os::unix::fs::DirBuilderExt;
            directory_builder.mode(0o700);
        }
        directory_builder.recursive(true).create(directory)?;
        if self.header.version == 2 {
            preserve_v1(path)?;
        }
        let pending = path.with_extension("pending");
        crate::atomic_file::replace(&pending, path, &bytes)
            .context("Account cache save failed; the previous cache was kept")
    }

    pub(crate) fn open(
        base: &Path,
        address: &str,
        email: &str,
        password: &str,
    ) -> Result<(Self, Snapshot)> {
        let endpoints = crate::server::Endpoints::new(address)?;
        let email = email.trim().to_lowercase();
        let path = account_path(base, &endpoints, &email)?;
        password_barrier(base, &endpoints, &email)?;
        let envelope = read_envelope(&path, &endpoints, &email)?;
        let OpenedKey {
            cache_key: key,
            account_key,
        } = envelope.header.open_key(password)?;
        Self::decode(envelope, path, key, account_key)
    }

    pub(crate) fn open_shared(
        base: &Path,
        address: &str,
        email: &str,
        subject: &str,
        key: &[u8],
    ) -> Result<(Self, Snapshot)> {
        let _: bitwarden_core::UserId = subject.parse().context("Invalid shared-cache subject")?;
        ensure!(key.len() <= 128 * 1024, "Shared key exceeds its size limit");
        let endpoints = crate::server::Endpoints::new(address)?;
        let email = email.trim().to_lowercase();
        password_barrier(base, &endpoints, &email)?;
        let path = shared_path(base, &endpoints, &email)?;
        let envelope = read_envelope(&path, &endpoints, &email)?;
        ensure!(
            envelope.header.version == 3 && envelope.header.subject.as_deref() == Some(subject),
            "Shared-cache subject or format does not match"
        );
        Self::decode(
            envelope,
            path,
            shared_encryption_key(key),
            Some(Zeroizing::new(key.to_vec())),
        )
    }

    pub(crate) fn password_cache_for_shared(
        base: &Path,
        address: &str,
        email: &str,
        key: &[u8],
    ) -> Result<Option<(Self, Snapshot)>> {
        let endpoints = crate::server::Endpoints::new(address)?;
        let email = email.trim().to_lowercase();
        let path = account_path(base, &endpoints, &email)?;
        if !path.try_exists()? {
            return Ok(None);
        }
        password_barrier(base, &endpoints, &email)?;
        let envelope = read_envelope(&path, &endpoints, &email)?;
        ensure!(
            envelope.header.version == 2,
            "Unlock this legacy cache with the master password once before shared unlock"
        );
        Self::decode(
            envelope,
            path,
            user_encryption_key(key),
            Some(Zeroizing::new(key.to_vec())),
        )
        .map(Some)
    }

    fn decode(
        envelope: Envelope,
        path: PathBuf,
        key: Zeroizing<[u8; 32]>,
        account_key: Option<Zeroizing<Vec<u8>>>,
    ) -> Result<(Self, Snapshot)> {
        let cache = Self {
            header: envelope.header,
            key,
            path: Some(path),
        };
        let nonce: [u8; 12] = STANDARD
            .decode(envelope.nonce)?
            .try_into()
            .map_err(|_| anyhow::anyhow!("Invalid account cache nonce"))?;
        let mut plaintext = Zeroizing::new(STANDARD.decode(envelope.ciphertext)?);
        ensure!(
            plaintext.len() <= MAX_PLAINTEXT + 16,
            "Encrypted account cache exceeds its size limit"
        );
        let opened = cache
            .cipher()?
            .open_in_place(
                aead::Nonce::assume_unique_for_key(nonce),
                aead::Aad::from(serde_json::to_vec(&cache.header)?),
                &mut plaintext,
            )
            .map_err(|_| anyhow::anyhow!(WRONG_PASSWORD))?;
        let mut snapshot: Snapshot =
            serde_json::from_slice(opened).context("Invalid decrypted account cache")?;
        ensure!(
            cache.header.payload_version == snapshot.payload_version()?,
            "Saved account payload metadata does not match its authenticated version"
        );
        if let Some(keys) = &snapshot.organization_keys {
            keys.validate(cache.header.subject.as_deref())?;
        }
        if let Some(inventory) = &snapshot.send_inventory {
            inventory.validate(
                cache
                    .header
                    .subject
                    .as_deref()
                    .or_else(|| {
                        snapshot
                            .organization_keys
                            .as_ref()
                            .and_then(|keys| keys.subject())
                    })
                    .or_else(|| {
                        snapshot
                            .modern
                            .as_ref()
                            .and_then(|modern| modern.user_id.as_deref())
                    }),
            )?;
        }
        if let Some(directory) = &snapshot.organization_directory {
            directory.validate(cache.header.subject.as_deref().or_else(|| {
                snapshot
                    .organization_keys
                    .as_ref()
                    .and_then(|keys| keys.subject())
            }))?;
        }
        if let Some(key) = account_key {
            ensure!(
                snapshot.account_key.is_empty(),
                "Unexpected raw key in user-key cache payload"
            );
            snapshot.account_key = key;
        }
        ensure!(
            (snapshot.account_key.len() == 64
                || (snapshot.modern.is_some()
                    && (65..=128 * 1024).contains(&snapshot.account_key.len())))
                && !snapshot.access.is_empty()
                && !snapshot.refresh.is_empty(),
            "Incomplete saved account session"
        );
        Ok((cache, snapshot))
    }

    pub(crate) fn forget_attached(&self) -> Result<()> {
        Self::remove_files(self.path.as_ref().context("No saved account is attached")?)
    }

    fn remove_files(path: &Path) -> Result<()> {
        // Remove pending first so a failed cleanup cannot silently recreate a forgotten account.
        for file in [
            path.with_extension("pending"),
            path.to_path_buf(),
            path.with_extension("legacy-v1"),
            path.with_extension("password-change-required"),
        ] {
            match fs::remove_file(file) {
                Ok(()) => {}
                Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
                Err(error) => return Err(error.into()),
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fixture() -> (std::path::PathBuf, Header, Snapshot) {
        let base = std::env::temp_dir().join(format!(
            "harbor-cache-{}",
            crate::vault::random_id().replace(['/', '+', '='], "")
        ));
        std::fs::create_dir(&base).unwrap();
        let header = Header::new(
            &crate::server::Endpoints::new("Bitwarden US").unwrap(),
            "owner@example.test",
            serde_json::json!({"kdf":0,"kdfIterations":5000}),
        );
        let mut item = crate::vault::Item::new(crate::vault::Kind::Login);
        item.name = "top-secret-data".into();
        item.secret = "private-password-value".into();
        let snapshot = Snapshot {
            access: Zeroizing::new("access-token-private".into()),
            refresh: Zeroizing::new("refresh-token-private".into()),
            account_key: Zeroizing::new(vec![7; 64]),
            modern: None,
            organization_keys: None,
            organization_directory: None,
            send_inventory: None,
            raw: std::collections::HashMap::new(),
            folders: std::collections::HashMap::new(),
            premium: false,
            export_policy: Default::default(),
            last_sync: None,
            pending_events: None,
            data: crate::vault::Contents {
                items: vec![item],
                folders: Vec::new(),
            },
            skipped: 0,
        };
        (base.join("harbor.vault"), header, snapshot)
    }

    #[test]
    fn saved_cache_unlocks_without_network_and_contains_no_plaintext_secrets() {
        let (base, header, mut snapshot) = fixture();
        let master = crate::server::derive("test-password", &header.email, &header.kdf).unwrap();
        let mut cache = Cache::new(header, &master);
        cache.attach(&base).unwrap();
        cache.write(snapshot.clone()).unwrap();
        let first = std::fs::read(cache.path.as_ref().unwrap()).unwrap();
        snapshot.data.items[0].secret.push_str(" updated");
        cache.write(snapshot.clone()).unwrap();
        let bytes = std::fs::read(cache.path.as_ref().unwrap()).unwrap();
        assert_ne!(first, bytes);
        for secret in [
            "private-password-value",
            "top-secret-data",
            "access-token-private",
            "refresh-token-private",
        ] {
            assert!(!String::from_utf8_lossy(&bytes).contains(secret));
        }
        let (_, restored) = Cache::open(
            &base,
            "Bitwarden US",
            " OWNER@EXAMPLE.TEST ",
            "test-password",
        )
        .unwrap();
        assert_eq!(restored.data.items[0].secret, snapshot.data.items[0].secret);
        assert_eq!(&*restored.refresh, &*snapshot.refresh);
        std::fs::remove_dir_all(base.parent().unwrap()).unwrap();
    }

    #[test]
    fn argon2_account_settings_are_preserved_and_excessive_cost_is_rejected() {
        let (base, mut header, snapshot) = fixture();
        header.kdf =
            serde_json::json!({"kdf":1,"kdfIterations":1,"kdfMemory":16,"kdfParallelism":1});
        let master = crate::server::derive("test-password", &header.email, &header.kdf).unwrap();
        let mut cache = Cache::new(header, &master);
        cache.attach(&base).unwrap();
        cache.write(snapshot.clone()).unwrap();
        assert!(Cache::open(&base, "Bitwarden US", "owner@example.test", "test-password").is_ok());
        let path = cache.path.as_ref().unwrap();
        let mut envelope: serde_json::Value =
            serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap();
        envelope["header"]["kdf"]["kdfMemory"] = 2048.into();
        std::fs::write(path, serde_json::to_vec(&envelope).unwrap()).unwrap();
        let failure = Cache::open(&base, "Bitwarden US", "owner@example.test", "test-password")
            .err()
            .unwrap();
        assert!(failure.to_string().contains("Unsupported Argon2 cost"));
        std::fs::remove_dir_all(base.parent().unwrap()).unwrap();
    }

    #[test]
    fn wrong_password_tamper_and_another_account_or_environment_cannot_unlock() {
        let (base, header, snapshot) = fixture();
        let master = crate::server::derive("test-password", &header.email, &header.kdf).unwrap();
        let mut cache = Cache::new(header, &master);
        cache.attach(&base).unwrap();
        cache.write(snapshot.clone()).unwrap();
        for (address, email, password) in [
            ("Bitwarden US", "owner@example.test", "wrong"),
            ("Bitwarden EU", "owner@example.test", "test-password"),
            ("Bitwarden US", "other@example.test", "test-password"),
        ] {
            assert!(Cache::open(&base, address, email, password).is_err());
        }
        let path = cache.path.as_ref().unwrap();
        let mut envelope: serde_json::Value =
            serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap();
        envelope["header"]["kdf"]["kdfIterations"] = 6000.into();
        std::fs::write(path, serde_json::to_vec(&envelope).unwrap()).unwrap();
        assert!(Cache::open(&base, "Bitwarden US", "owner@example.test", "test-password").is_err());
        std::fs::remove_dir_all(base.parent().unwrap()).unwrap();
    }

    #[test]
    fn desktop_unlock_preserves_permissions_and_sign_out_forgets_only_active_account() {
        let (base, header, mut snapshot) = fixture();
        let id = snapshot.data.items[0].id.clone();
        snapshot.raw.insert(
            id.clone(),
            serde_json::json!({"reprompt":1,"viewPassword":false,"edit":false}),
        );
        let master = crate::server::derive("test-password", &header.email, &header.kdf).unwrap();
        let mut cache = Cache::new(header, &master);
        cache.attach(&base).unwrap();
        cache.write(snapshot.clone()).unwrap();
        let other_header = Header::new(
            &crate::server::Endpoints::new("Bitwarden EU").unwrap(),
            "other@example.test",
            serde_json::json!({"kdf":0,"kdfIterations":5000}),
        );
        let other_master =
            crate::server::derive("test-password", &other_header.email, &other_header.kdf).unwrap();
        let mut other = Cache::new(other_header, &other_master);
        other.attach(&base).unwrap();
        other.write(snapshot.clone()).unwrap();
        let mut desktop = crate::desktop::DesktopVault::new(base.clone()).unwrap();
        desktop
            .unlock_saved("Bitwarden US", "owner@example.test", "test-password")
            .unwrap();
        assert!(desktop.is_remote());
        assert!(desktop.ensure_access(&id).is_err());
        assert!(desktop.contents().items[0].secret.is_empty());
        desktop.lock();
        assert!(!desktop.is_open());
        desktop
            .unlock_saved("Bitwarden US", "owner@example.test", "test-password")
            .unwrap();
        desktop.sign_out().unwrap();
        assert!(!desktop.is_open());
        assert!(
            desktop
                .unlock_saved("Bitwarden US", "owner@example.test", "test-password")
                .is_err()
        );
        assert!(Cache::open(&base, "Bitwarden EU", "other@example.test", "test-password").is_ok());
        drop(desktop);
        std::fs::remove_dir_all(base.parent().unwrap()).unwrap();
    }

    #[test]
    fn interrupted_write_does_not_block_the_next_one() {
        let (base, header, snapshot) = fixture();
        let master = crate::server::derive("test-password", &header.email, &header.kdf).unwrap();
        let mut cache = Cache::new(header, &master);
        cache.attach(&base).unwrap();
        cache.write(snapshot.clone()).unwrap();
        let path = cache.path.as_ref().unwrap();
        let before = std::fs::read(path).unwrap();
        let pending = path.with_extension("pending");
        std::fs::write(&pending, b"interrupted encrypted write").unwrap();
        cache.write(snapshot.clone()).unwrap();
        assert_ne!(std::fs::read(path).unwrap(), before);
        assert!(!pending.exists());
        cache.forget_attached().unwrap();
        assert!(!path.exists() && !pending.exists());
        assert!(Cache::open(&base, "Bitwarden US", "owner@example.test", "test-password").is_err());
        std::fs::remove_dir_all(base.parent().unwrap()).unwrap();
    }
}
