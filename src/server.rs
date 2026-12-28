pub use crate::ownership_events::CipherEventKind;
pub use crate::server_cache::{SavedAccount, SavedAccounts};
mod account;
mod assignment;
mod attachments;
mod events;
mod favorite;
mod import;
mod ownership;
pub(crate) mod passkeys;
mod row_actions;
mod row_copy;
mod send_files;
mod sends;
use crate::{
    creation::cipher_type,
    structured::Details,
    vault::{Contents, Item, Kind, LoginUri},
};
use aes::cipher::{BlockDecryptMut, BlockEncryptMut, KeyIvInit, block_padding::Pkcs7};
use anyhow::{Context, Result, bail, ensure};
pub use attachments::{Attachment, MAX_FILE_BYTES as MAX_ATTACHMENT_BYTES};
use base64::{Engine, engine::general_purpose::STANDARD};
use rand::{RngCore, rngs::OsRng};
use reqwest::{Method, Url, blocking::Client};
use ring::{hmac, pbkdf2};
pub use send_files::MAX_FILE_BYTES as MAX_SEND_FILE_BYTES;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{
    collections::HashMap,
    io::Read,
    num::NonZeroU32,
    time::{Duration, Instant},
};
use zeroize::{Zeroize, Zeroizing};

/// Lists metadata only; cache authentication still happens during unlock.
pub fn saved_accounts(base: &std::path::Path) -> Result<SavedAccounts> {
    crate::server_cache::list(base)
}

#[derive(Clone)]
pub struct Endpoints {
    pub api: String,
    pub identity: String,
}
pub const MAX_BATCH_ITEMS: usize = 500;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BatchLifecycle {
    Trash,
    Restore,
    Delete,
}
pub fn device_id() -> Result<String> {
    let path = crate::vault::path()?.with_extension("device");
    match std::fs::read_to_string(&path) {
        // An empty file is left by an interrupted first run.
        Ok(id) if !id.is_empty() => {
            ensure!(
                id.len() == 36 && id.chars().all(|c| c.is_ascii_hexdigit() || c == '-'),
                "Invalid saved device identifier"
            );
            Ok(id)
        }
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e.into()),
        _ => {
            let mut bytes = [0; 16];
            OsRng.fill_bytes(&mut bytes);
            bytes[6] = (bytes[6] & 15) | 64;
            bytes[8] = (bytes[8] & 63) | 128;
            let id = bytes
                .iter()
                .enumerate()
                .map(|(i, b)| {
                    format!(
                        "{}{b:02x}",
                        if [4, 6, 8, 10].contains(&i) { "-" } else { "" }
                    )
                })
                .collect::<String>();
            crate::atomic_file::replace(
                &path.with_extension("device.pending"),
                &path,
                id.as_bytes(),
            )?;
            Ok(id)
        }
    }
}
impl Endpoints {
    /// The address of the web vault, without a trailing slash.
    pub(crate) fn web_vault(&self) -> Result<&str> {
        Ok(match self.api.as_str() {
            "https://api.bitwarden.com" => "https://vault.bitwarden.com",
            "https://api.bitwarden.eu" => "https://vault.bitwarden.eu",
            api => api.strip_suffix("/api").context("Invalid server address")?,
        })
    }
    pub fn new(address: &str) -> Result<Self> {
        match address {
            "Bitwarden US" => {
                return Ok(Self {
                    api: "https://api.bitwarden.com".into(),
                    identity: "https://identity.bitwarden.com".into(),
                });
            }
            "Bitwarden EU" => {
                return Ok(Self {
                    api: "https://api.bitwarden.eu".into(),
                    identity: "https://identity.bitwarden.eu".into(),
                });
            }
            _ => {}
        }
        let url = Url::parse(address.trim()).context("Enter the server's full HTTPS address")?;
        ensure!(
            url.scheme() == "https" && url.host_str().is_some(),
            "A secure HTTPS server address is required"
        );
        ensure!(
            url.username().is_empty()
                && url.password().is_none()
                && url.query().is_none()
                && url.fragment().is_none(),
            "Server address cannot contain credentials, query or fragment"
        );
        let base = url.as_str().trim_end_matches('/');
        Ok(Self {
            api: format!("{base}/api"),
            identity: format!("{base}/identity"),
        })
    }
}

/// A short, single-line excerpt of a server failure body, without its markup.
fn failure_text(bytes: &[u8]) -> String {
    let body = String::from_utf8_lossy(bytes);
    let mut tag = false;
    let text: String = body
        .chars()
        .map(|c| {
            tag = c == '<' || (tag && c != '>');
            if tag || c == '>' || c.is_control() {
                ' '
            } else {
                c
            }
        })
        .collect();
    let text = text.split_whitespace().collect::<Vec<_>>().join(" ");
    if text.is_empty() {
        "The reply was empty".into()
    } else {
        format!("Reply: {}", text.chars().take(160).collect::<String>())
    }
}

/// The explanation of a refused request, or nothing when the reply has none.
pub(crate) fn failure_reason(reply: &Value) -> String {
    let message = crate::password_prelogin::property(reply, "Message");
    message
        .as_str()
        .unwrap_or_default()
        .split(|c: char| c.is_whitespace() || c.is_control())
        .filter(|word| !word.is_empty())
        .collect::<Vec<_>>()
        .join(" ")
        .chars()
        .take(160)
        .collect()
}

pub(crate) fn response(response: reqwest::blocking::Response) -> Result<Value> {
    let status = response.status();
    let path = response.url().path().to_owned();
    let mut bytes = Zeroizing::new(Vec::new());
    response
        .take(32 * 1024 * 1024 + 1)
        .read_to_end(&mut bytes)?;
    ensure!(
        bytes.len() <= 32 * 1024 * 1024,
        "Server response exceeds 32 MiB"
    );
    if !status.is_success() {
        let v: Value = serde_json::from_slice(&bytes).unwrap_or(Value::Null);
        if v.get("TwoFactorProviders").is_some() || v.get("twoFactorProviders").is_some() {
            bail!(
                "Two-step login required. Enter your authenticator code; other providers are not supported yet"
            );
        }
        ensure!(
            !status.is_server_error(),
            "The server failed with {status} at {path}. {}",
            failure_text(&bytes)
        );
        let reason = failure_reason(&v);
        if path.ends_with("/connect/token") {
            bail!(
                "Server returned {status}. Check your credentials, verification code and server address"
            );
        }
        if reason.is_empty() {
            bail!("Server returned {status} at {path}");
        }
        bail!("Server returned {status}: {reason}");
    }
    if bytes.is_empty() {
        return Ok(Value::Null);
    }
    serde_json::from_slice(&bytes).context("Invalid server JSON response")
}
fn required<'a>(v: &'a Value, name: &str) -> Result<&'a str> {
    v[name]
        .as_str()
        .with_context(|| format!("Server response missing {name}"))
}
fn structured(v: &Value, kind: Kind, key: &[u8]) -> Result<Details> {
    let mut details = Details::new(kind).context("Unsupported structured item type")?;
    for descriptor in details.fields() {
        details.set(descriptor.key, field(v, descriptor.key, key)?)?;
    }
    Ok(details)
}
pub(crate) fn validate_kdf(settings: &Value) -> Result<()> {
    let iterations = settings["kdfIterations"]
        .as_u64()
        .context("Missing account KDF iterations")?;
    match settings["kdf"]
        .as_u64()
        .context("Missing account KDF type")?
    {
        0 => ensure!(
            (5_000..=2_000_000).contains(&iterations),
            "Unsupported PBKDF2 cost"
        ),
        1 => {
            let memory = settings["kdfMemory"]
                .as_u64()
                .context("Missing Argon2 memory")?;
            let parallel = settings["kdfParallelism"]
                .as_u64()
                .context("Missing Argon2 parallelism")?;
            ensure!(
                (1..=10).contains(&iterations)
                    && (16..=1024).contains(&memory)
                    && (1..=16).contains(&parallel),
                "Unsupported Argon2 cost"
            );
        }
        _ => bail!("This account KDF is not supported"),
    }
    Ok(())
}
pub(crate) fn derive(password: &str, salt: &str, settings: &Value) -> Result<Zeroizing<[u8; 32]>> {
    let salt = Zeroizing::new(salt.trim_matches(crate::search::whitespace).to_lowercase());
    derive_material(password, &salt, settings)
}
pub(crate) fn derive_unlock(
    password: &str,
    salt: &str,
    settings: &Value,
) -> Result<Zeroizing<[u8; 32]>> {
    let salt = Zeroizing::new(salt.trim().to_lowercase());
    derive_material(password, &salt, settings)
}
pub(crate) fn derive_material(
    password: &str,
    salt: &str,
    settings: &Value,
) -> Result<Zeroizing<[u8; 32]>> {
    validate_kdf(settings)?;
    let iterations = settings["kdfIterations"]
        .as_u64()
        .context("Missing account KDF iterations")?;
    let mut key = Zeroizing::new([0; 32]);
    match settings["kdf"]
        .as_u64()
        .context("Missing account KDF type")?
    {
        0 => {
            pbkdf2::derive(
                pbkdf2::PBKDF2_HMAC_SHA256,
                NonZeroU32::new(iterations as u32).context("Invalid iterations")?,
                salt.as_bytes(),
                password.as_bytes(),
                &mut *key,
            );
        }
        1 => {
            let memory = settings["kdfMemory"]
                .as_u64()
                .context("Missing Argon2 memory")?;
            let parallel = settings["kdfParallelism"]
                .as_u64()
                .context("Missing Argon2 parallelism")?;
            let params = argon2::Params::new(
                memory as u32 * 1024,
                iterations as u32,
                parallel as u32,
                Some(32),
            )
            .map_err(|_| anyhow::anyhow!("Invalid Argon2 settings"))?;
            argon2::Argon2::new(argon2::Algorithm::Argon2id, argon2::Version::V0x13, params)
                .hash_password_into(
                    password.as_bytes(),
                    &Sha256::digest(salt.as_bytes()),
                    &mut *key,
                )
                .map_err(|_| anyhow::anyhow!("Account key derivation failed"))?;
        }
        _ => bail!("This account KDF is not supported"),
    }
    Ok(key)
}
pub(crate) fn stretch(key: &[u8]) -> Zeroizing<Vec<u8>> {
    let h = hmac::Key::new(hmac::HMAC_SHA256, key);
    let mut out = Zeroizing::new(Vec::with_capacity(64));
    out.extend_from_slice(hmac::sign(&h, b"enc\x01").as_ref());
    out.extend_from_slice(hmac::sign(&h, b"mac\x01").as_ref());
    out
}
pub fn decrypt(text: &str, key: &[u8]) -> Result<Zeroizing<Vec<u8>>> {
    if key.len() != 64 {
        use bitwarden_crypto::{
            BitwardenLegacyKeyBytes, EncString, KeyDecryptable, SymmetricCryptoKey,
        };
        let key = SymmetricCryptoKey::try_from(&BitwardenLegacyKeyBytes::from(key))?;
        ensure!(
            matches!(key, SymmetricCryptoKey::XAes256GcmKey(_)),
            "Unsupported field encryption key"
        );
        let plain: Vec<u8> = EncString::parse_strict(text)?.decrypt_with_key(&key)?;
        return Ok(Zeroizing::new(plain));
    }
    ensure!(key.len() == 64, "Invalid encryption key length");
    let parts: Vec<_> = text
        .strip_prefix("2.")
        .context("Unsupported cipher format; expected authenticated AES-CBC")?
        .split('|')
        .collect();
    ensure!(parts.len() == 3, "Malformed encrypted field");
    let iv = STANDARD.decode(parts[0])?;
    let ciphertext = STANDARD.decode(parts[1])?;
    let mac = STANDARD.decode(parts[2])?;
    ensure!(
        iv.len() == 16 && !ciphertext.is_empty() && ciphertext.len() % 16 == 0,
        "Malformed encrypted field length"
    );
    let mut signed = iv.clone();
    signed.extend_from_slice(&ciphertext);
    hmac::verify(
        &hmac::Key::new(hmac::HMAC_SHA256, &key[32..]),
        &signed,
        &mac,
    )
    .map_err(|_| anyhow::anyhow!("Encrypted field authentication failed"))?;
    let mut plain = Zeroizing::new(ciphertext);
    let len = cbc::Decryptor::<aes::Aes256>::new_from_slices(&key[..32], &iv)
        .map_err(|_| anyhow::anyhow!("Invalid cipher key"))?
        .decrypt_padded_mut::<Pkcs7>(&mut plain)
        .map_err(|_| anyhow::anyhow!("Invalid encrypted padding"))?
        .len();
    plain.truncate(len);
    Ok(plain)
}
pub fn encrypt(plain: &[u8], key: &[u8]) -> Result<String> {
    if key.len() != 64 {
        use bitwarden_crypto::{
            BitwardenLegacyKeyBytes, EncString, KeyEncryptable, SymmetricCryptoKey,
        };
        let key = SymmetricCryptoKey::try_from(&BitwardenLegacyKeyBytes::from(key))?;
        ensure!(
            matches!(key, SymmetricCryptoKey::XAes256GcmKey(_)),
            "Unsupported field encryption key"
        );
        let text = std::str::from_utf8(plain).context("Modern encrypted fields must be UTF-8")?;
        let encrypted: EncString = text.encrypt_with_key(&key)?;
        return Ok(encrypted.to_string());
    }
    ensure!(key.len() == 64, "Invalid encryption key length");
    let mut iv = [0; 16];
    OsRng.fill_bytes(&mut iv);
    let mut buffer = Zeroizing::new(vec![0; plain.len() + 16]);
    buffer[..plain.len()].copy_from_slice(plain);
    let bytes = cbc::Encryptor::<aes::Aes256>::new_from_slices(&key[..32], &iv)
        .map_err(|_| anyhow::anyhow!("Invalid cipher key"))?
        .encrypt_padded_mut::<Pkcs7>(&mut buffer, plain.len())
        .map_err(|_| anyhow::anyhow!("Cannot pad cipher"))?;
    let mut signed = iv.to_vec();
    signed.extend_from_slice(bytes);
    let mac = hmac::sign(&hmac::Key::new(hmac::HMAC_SHA256, &key[32..]), &signed);
    Ok(format!(
        "2.{}|{}|{}",
        STANDARD.encode(iv),
        STANDARD.encode(bytes),
        STANDARD.encode(mac.as_ref())
    ))
}
fn field(v: &Value, name: &str, key: &[u8]) -> Result<String> {
    match v.get(name).filter(|v| !v.is_null()) {
        Some(v) => {
            let bytes = decrypt(v.as_str().context("Encrypted field is not text")?, key)?;
            Ok(std::str::from_utf8(&bytes)?.to_owned())
        }
        None => Ok(String::new()),
    }
}

/// Bitwarden Desktop release whose protocol this client follows; servers refuse sign-in without
/// it, and refuse V2 accounts when it is too old.
const CLIENT_VERSION: &str = "2026.12.0";

fn premium_from_profile(profile: &Value) -> Result<bool> {
    use crate::password_prelogin::property;
    // The API names the personal flag "premium"; "premiumPersonally" is the client-side name.
    let personal = match property(profile, "PremiumPersonally") {
        Value::Null => property(profile, "Premium"),
        value => value,
    };
    let organization = property(profile, "PremiumFromOrganization");
    let flag = |value: &Value| -> Result<bool> {
        match value {
            Value::Null => Ok(false),
            Value::Bool(value) => Ok(*value),
            _ => anyhow::bail!("Invalid account premium entitlement"),
        }
    };
    let personal = flag(personal)?;
    let organization = flag(organization)?;
    Ok(personal || organization)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ItemAccess {
    Allowed,
    PasswordRequired,
    Denied,
}

fn permission(value: &Value) -> bool {
    value.is_null() || value.as_bool() == Some(true)
}

fn archived(raw: &Value) -> bool {
    !raw["archivedDate"].is_null() || raw["isArchived"].as_bool() == Some(true)
}

pub(crate) fn validate_identifier(id: &str) -> Result<()> {
    ensure!(
        !id.is_empty()
            && id.len() <= 64
            && id
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-' || byte == b'_'),
        "Invalid server item identifier"
    );
    Ok(())
}

pub struct Session {
    client: Client,
    endpoints: Endpoints,
    email: String,
    access: Zeroizing<String>,
    refresh: Zeroizing<String>,
    expires: Instant,
    key: Zeroizing<Vec<u8>>,
    modern: Option<crate::server_blob::Modern>,
    organization_keys: Option<crate::server_org::EncryptedKeys>,
    organization_context: crate::server_org::KeyContext,
    organization_directory: Option<crate::organizations::Directory>,
    send_inventory: Option<crate::send_inventory::Inventory>,
    raw: HashMap<String, Value>,
    folders: HashMap<String, String>,
    premium: bool,
    export_policy: crate::export_policy::ExportPolicy,
    last_sync: Option<i64>,
    pending_events: Option<crate::ownership_events::Queue>,
    pub(crate) data: Contents,
    search_cache: std::cell::RefCell<crate::advanced_search::Cache>,
    pub skipped: usize,
    cache: Option<crate::server_cache::Cache>,
    cache_base: Option<std::path::PathBuf>,
    subject: Option<String>,
    sharing_context: Option<crate::shared_unlock_account::Draft>,
    cached_unlock: bool,
    remembered_device: Option<crate::remember_device::Store>,
    verified_item: Option<String>,
    /// RemoveUnlockWithPin from the last Sync; `None` keeps what is already recorded.
    pin_forbidden: Option<bool>,
    /// When this decrypted session was created; a newer persisted shared Lock revokes it.
    opened_at: u64,
    /// Push listener of this session; dropping the session stops it.
    push: crate::notifications::Feed,
}
pub(crate) fn now_millis() -> u64 {
    // A clock before the epoch yields zero, so any persisted Lock wins.
    u64::try_from(chrono::Utc::now().timestamp_millis()).unwrap_or_default()
}
enum LoginProof<'a> {
    Master {
        key: &'a [u8; 32],
        password: &'a str,
    },
    Approved {
        key: Zeroizing<Vec<u8>>,
        subject: Option<&'a str>,
    },
    KeyConnector {
        key: Zeroizing<Vec<u8>>,
        subject: &'a str,
    },
}
impl Session {
    pub(crate) fn sso_migration_sync(
        &mut self,
        sync: &Value,
        token: &Value,
        subject: &str,
    ) -> Result<()> {
        let profile = crate::password_prelogin::property(sync, "Profile");
        ensure!(
            crate::password_prelogin::property(profile, "Id").as_str() == Some(subject),
            "SSO Sync account changed"
        );
        let email = crate::password_prelogin::property(profile, "Email")
            .as_str()
            .context("Missing SSO Sync email")?;
        ensure!(
            !email.chars().any(char::is_control) && email.trim().to_lowercase() == self.email,
            "SSO Sync email changed"
        );
        let access = required(token, "access_token")?;
        let refresh = required(token, "refresh_token")?;
        let lifetime = token["expires_in"]
            .as_u64()
            .filter(|n| *n > 0 && *n <= 86400)
            .context("Invalid SSO token lifetime")?;
        self.apply_sync(sync)?;
        self.access = Zeroizing::new(access.into());
        self.refresh = Zeroizing::new(refresh.into());
        self.expires = Instant::now() + Duration::from_secs(lifetime);
        self.push.publish(&self.access, self.expires);
        self.last_sync = Some(chrono::Utc::now().timestamp_millis());
        Ok(())
    }
    pub(crate) fn wrap_connector_migration(&self) -> Result<(crate::vault_transfer::Json, String)> {
        crate::key_connector::migration::wrap(&self.key)
    }
    pub(crate) fn copy_account_key(&self) -> Zeroizing<Vec<u8>> {
        Zeroizing::new(self.key.to_vec())
    }
    #[cfg(target_os = "windows")]
    pub(crate) fn shared_subject(&self) -> Option<&str> {
        self.subject.as_deref().or_else(|| {
            self.modern
                .as_ref()
                .and_then(|modern| modern.state.user_id.as_deref())
        })
    }
    #[cfg(target_os = "windows")]
    pub(crate) fn opened_at(&self) -> u64 {
        self.opened_at
    }
    #[cfg(target_os = "windows")]
    pub(crate) fn shared_snapshot(
        &self,
        base: &std::path::Path,
    ) -> Result<Option<crate::shared_unlock_runtime::Snapshot>> {
        let account = self.saved_account()?;
        let Some(context) = crate::shared_unlock_account::load(base, &account, &device_id()?)?
        else {
            return Ok(None);
        };
        if let Some(subject) = self.shared_subject() {
            ensure!(
                subject == context.subject(),
                "Open session differs from protected sharing UUID"
            );
        } else {
            crate::server_cache::Cache::open_shared(
                base,
                &account.address,
                &account.email,
                context.subject(),
                &self.key,
            )?;
        }
        let key = bitwarden_crypto::SymmetricCryptoKey::try_from(
            &bitwarden_crypto::BitwardenLegacyKeyBytes::from(self.key.to_vec()),
        )?;
        Ok(Some(crate::shared_unlock_runtime::Snapshot {
            identity: crate::shared_unlock_runtime::Identity {
                account,
                user: context.subject().parse()?,
            },
            key,
            opened_at: self.opened_at,
        }))
    }
    #[cfg(target_os = "windows")]
    pub(crate) fn matches_shared_key(&self, key: &[u8]) -> bool {
        let tag = ring::hmac::sign(
            &ring::hmac::Key::new(ring::hmac::HMAC_SHA256, key),
            b"harbor-shared-active-key-v1",
        );
        ring::hmac::verify(
            &ring::hmac::Key::new(ring::hmac::HMAC_SHA256, &self.key),
            b"harbor-shared-active-key-v1",
            tag.as_ref(),
        )
        .is_ok()
    }
    pub(crate) fn login_request(&mut self) -> Result<Option<crate::auth_requests::Review>> {
        let email = self.saved_account()?.email;
        let value = self.request(Method::GET, "/auth-requests/pending", None)?;
        crate::auth_requests::latest(&value, &email, &self.endpoints.api)
    }
    pub(crate) fn answer_login_request(
        &mut self,
        review: &crate::auth_requests::Review,
        approve: bool,
        control: &crate::vault_transfer::TransferControl,
    ) -> Result<()> {
        control.check()?;
        let email = self.saved_account()?.email;
        let path = format!("/auth-requests/{}", review.id());
        let current = crate::vault_transfer::Json(self.request(Method::GET, &path, None)?);
        review.check_current(&current.0, &email, &self.endpoints.api)?;
        let body = crate::vault_transfer::Json(json!({
            "key": review.wrap_key(&self.key)?,
            "deviceIdentifier": device_id()?,
            "requestApproved": approve,
        }));
        control.begin_commit()?;
        self.request(Method::PUT, &path, Some(&body.0))?;
        Ok(())
    }
    pub(crate) fn set_remembered_device(&mut self, store: Option<crate::remember_device::Store>) {
        self.remembered_device = store;
    }
    pub(crate) fn take_remembered_device(&mut self) -> Option<crate::remember_device::Store> {
        self.remembered_device.take()
    }
    pub(crate) fn save_remembered_device(&mut self) -> Result<()> {
        if let Some(mut store) = self.remembered_device.take() {
            store.save()?;
        }
        Ok(())
    }
    pub(crate) fn generator_history_key(&self) -> &[u8] {
        &self.key
    }
    pub fn data(&self) -> &Contents {
        &self.data
    }

    pub fn can_export_personal(&self) -> Result<()> {
        self.export_policy.check()
    }

    pub fn export_excluded_count(&self) -> usize {
        self.data
            .items
            .iter()
            .filter_map(|item| self.raw.get(&item.id))
            .filter(|raw| raw["organizationId"].is_null() && raw["deletedDate"].is_null())
            .filter(|raw| {
                crate::export_policy::ExportPolicy::gated(raw)
                    || raw["type"]
                        .as_u64()
                        .is_some_and(|kind| self.export_policy.restricted(kind))
            })
            .count()
    }

    pub(crate) fn export_data(
        &self,
        password: &str,
        format: crate::vault_transfer::TransferFormat,
        file_password: &str,
    ) -> Result<crate::vault_transfer::ExportData> {
        self.export_selected(password, format, file_password, false)
    }

    /// JSON whose values stay encrypted under this account's key.
    pub(crate) fn export_account_data(
        &self,
        password: &str,
    ) -> Result<crate::vault_transfer::ExportData> {
        let format = crate::vault_transfer::TransferFormat::Json;
        self.export_selected(password, format, "", true)
    }

    fn export_selected(
        &self,
        password: &str,
        format: crate::vault_transfer::TransferFormat,
        file_password: &str,
        account_bound: bool,
    ) -> Result<crate::vault_transfer::ExportData> {
        use crate::vault_transfer::{ExportData, Json, TransferFormat, TransferSummary};
        self.can_export_personal()?;
        let cache = self
            .cache
            .as_ref()
            .context("Master-password verification is unavailable for this session")?;
        cache.verify_password(password)?;
        ensure!(
            format == TransferFormat::Csv || self.export_policy.inventory_complete(),
            "Unsupported personal item inventory; a complete JSON export cannot be created"
        );
        let order = self.export_policy.folder_order();
        let mut folder_ids = std::collections::HashSet::new();
        let mut document = Json(json!({"encrypted":false,"folders":[],"items":[]}));
        if account_bound {
            document.0["encrypted"] = true.into();
            let mut validation = [0; 16];
            OsRng.fill_bytes(&mut validation);
            document.0["encKeyValidation_DO_NOT_EDIT"] =
                encrypt(STANDARD.encode(validation).as_bytes(), &self.key)?.into();
        }
        for id in order {
            validate_identifier(id)?;
            ensure!(folder_ids.insert(id), "Duplicate export folder ID");
            let name = self
                .folders
                .get(id)
                .context("Export folder snapshot is inconsistent; sync again")?;
            let name = if account_bound {
                encrypt(name.as_bytes(), &self.key)?
            } else {
                name.clone()
            };
            document.0["folders"]
                .as_array_mut()
                .expect("Initialized folders")
                .push(json!({"id":id,"name":name}));
        }
        ensure!(
            folder_ids.len() == self.folders.len(),
            "Export folder snapshot is incomplete; sync again"
        );
        let mut output = Zeroizing::new(Vec::new());
        let mut ids = std::collections::HashSet::new();
        let mut csv_folders = std::collections::HashSet::new();
        let mut summary = TransferSummary {
            items: 0,
            folders: 0,
            excluded: 0,
            attachments: 0,
        };
        for item in &self.data.items {
            let raw = self
                .raw
                .get(&item.id)
                .context("Export item snapshot is incomplete; sync again")?;
            ensure!(ids.insert(&item.id), "Duplicate export item ID");
            if !raw["organizationId"].is_null() || !raw["deletedDate"].is_null() {
                continue;
            }
            let kind = raw["type"].as_u64().context("Invalid export item type")?;
            if crate::export_policy::ExportPolicy::gated(raw) || self.export_policy.restricted(kind)
            {
                summary.excluded += 1;
                continue;
            }
            if format == TransferFormat::Csv && ![1, 2].contains(&kind) {
                continue;
            }
            let key = self.item_key(raw)?;
            let mut projection;
            let export_raw = if self.modern.is_some() && !raw["data"].is_null() {
                projection = raw.clone();
                projection
                    .as_object_mut()
                    .context("Invalid export cipher")?
                    .remove("data");
                &projection
            } else {
                raw
            };
            let mut row = if account_bound {
                crate::server_export::account_cipher(raw)?
            } else {
                crate::server_export::cipher(export_raw, &key)
                    .with_context(|| format!("Cannot export \"{}\"", item.name))?
            };
            if format == TransferFormat::Csv {
                let folder = raw["folderId"]
                    .as_str()
                    .and_then(|id| self.folders.get(id))
                    .map_or("", String::as_str);
                if !folder.is_empty() {
                    csv_folders.insert(folder);
                }
                crate::vault_transfer::append_csv_row(&mut output, &row.0, folder)?;
            } else {
                document.0["items"]
                    .as_array_mut()
                    .expect("Initialized items")
                    .push(std::mem::take(&mut row.0));
            }
            summary.items += 1;
        }
        if format == TransferFormat::Csv {
            summary.folders = csv_folders.len();
        } else {
            summary.folders = order.len();
            output = Zeroizing::new(serde_json::to_vec_pretty(&document.0)?);
            ensure!(
                output.len() <= crate::vault_transfer::MAX_BYTES,
                "Export exceeds the supported size"
            );
            if format == TransferFormat::PasswordProtectedJson {
                output = crate::protected_transfer::protect_for_account(
                    &output,
                    file_password,
                    cache.export_kdf(),
                )?;
            }
        }
        Ok(ExportData {
            bytes: output,
            summary,
        })
    }

    pub fn search(&self, input: &str, ids: &[&str]) -> Result<Option<Vec<usize>>> {
        self.search_cache
            .borrow_mut()
            .search(input, ids, |id| self.search_document(id))
    }

    pub fn clear_search_cache(&self) {
        self.search_cache.borrow_mut().clear();
    }

    pub fn folder_scope(&self) -> crate::folders::FolderScope {
        crate::folders::FolderScope::new(
            self.folders
                .iter()
                .map(|(id, name)| (id.clone(), name.clone())),
            self.data.items.iter().filter_map(|item| {
                self.raw.get(&item.id).map(|raw| {
                    (
                        item.id.clone(),
                        raw["folderId"]
                            .as_str()
                            .filter(|id| !id.is_empty())
                            .map(str::to_owned),
                    )
                })
            }),
        )
    }

    pub fn save_folder(
        &mut self,
        id: Option<&str>,
        expected: Option<&str>,
        name: &str,
    ) -> Result<()> {
        crate::folders::validate_path(name)?;
        if let Some(id) = id {
            validate_identifier(id)?;
            ensure!(
                self.folders.get(id).map(String::as_str) == expected && expected.is_some(),
                "Folder changed; sync and open it again"
            );
        }
        let body = json!({"name":encrypt(name.as_bytes(), &self.key)?});
        let (method, path) = match id {
            Some(id) => (Method::PUT, format!("/folders/{id}")),
            None => (Method::POST, "/folders".into()),
        };
        self.clear_item_verification();
        let response = self.request(method, &path, Some(&body))?;
        let saved_id = id
            .map(str::to_owned)
            .or_else(|| response["id"].as_str().map(str::to_owned))
            .context("Server did not confirm the folder ID; sync before retrying")?;
        validate_identifier(&saved_id)?;
        self.sync()?;
        ensure!(
            self.folders.get(&saved_id).map(String::as_str) == Some(name),
            "Server did not confirm the folder name; sync before retrying"
        );
        Ok(())
    }

    pub fn delete_folder(&mut self, id: &str, expected: &str) -> Result<()> {
        self.delete_folders(&[(id.to_owned(), expected.to_owned())])
    }

    pub fn delete_folders(&mut self, folders: &[(String, String)]) -> Result<()> {
        ensure!(!folders.is_empty(), "Select at least one folder");
        let mut ids = std::collections::HashSet::new();
        for (id, expected) in folders {
            validate_identifier(id)?;
            ensure!(
                ids.insert(id.as_str()),
                "A folder was selected more than once"
            );
            ensure!(
                self.folders.get(id) == Some(expected),
                "Folder changed; sync and open it again"
            );
        }
        self.clear_item_verification();
        if folders.len() == 1 {
            self.request(Method::DELETE, &format!("/folders/{}", folders[0].0), None)?;
        } else {
            let body = json!({"ids":folders.iter().map(|(id, _)| id).collect::<Vec<_>>()});
            if self
                .optional_request(Method::DELETE, "/folders", &body)?
                .is_none()
            {
                // Vaultwarden has no request for several folders.
                for (deleted, (id, _)) in folders.iter().enumerate() {
                    if let Err(error) =
                        self.request(Method::DELETE, &format!("/folders/{id}"), None)
                    {
                        let error = error
                            .context(format!("Deleted {deleted} of {} folders", folders.len()));
                        return Err(match self.sync() {
                            Ok(()) => error,
                            Err(sync) => anyhow::anyhow!("{error:#}; Sync failed: {sync:#}"),
                        });
                    }
                }
            }
        }
        self.sync()?;
        ensure!(
            !self.folders.keys().any(|id| ids.contains(id.as_str()))
                && !self
                    .raw
                    .values()
                    .any(|raw| raw["folderId"].as_str().is_some_and(|id| ids.contains(id))),
            "Server did not confirm folder deletion and unfiling; sync before retrying"
        );
        Ok(())
    }

    pub fn saved_account(&self) -> Result<SavedAccount> {
        SavedAccount::from_endpoints(&self.endpoints, &self.email)
    }

    pub(crate) fn persist_shared_unlock_account(&self, base: &std::path::Path) -> Result<()> {
        if cfg!(target_os = "windows")
            && let (Some(context), Some(subject)) = (&self.sharing_context, &self.subject)
        {
            crate::shared_unlock_account::save(
                base,
                &self.saved_account()?,
                subject,
                &device_id()?,
                context,
            )?;
        }
        Ok(())
    }
    #[cfg(target_os = "windows")]
    pub(crate) fn shared_context(&self) -> Option<&crate::shared_unlock_account::Draft> {
        self.sharing_context.as_ref()
    }
    pub(crate) fn has_offline_cache(&self) -> bool {
        self.cache.is_some()
    }
    pub(crate) fn trust_enrollment(&self) -> Result<crate::trusted_device::Enrollment> {
        crate::trusted_device::Enrollment::new(&self.key)
    }
    /// Saves an authenticated session under this portable vault's account directory.
    pub fn enable_cache(&mut self, base: &std::path::Path) -> Result<()> {
        if self.cache.is_none() {
            crate::server_cache::forget_password_account(base, &self.endpoints, &self.email)
                .context("Online login succeeded, but an old offline cache could not be removed")?;
        } else {
            self.cache
                .as_mut()
                .context("No authenticated cache key")?
                .attach(base)?;
        }
        self.cache_base = Some(base.to_path_buf());
        self.persist_cache()?;
        if let Some(cache) = &self.cache {
            cache.allow_online_unlock()?;
        }
        Ok(())
    }

    fn persist_cache(&self) -> Result<()> {
        let snapshot = || crate::server_cache::Snapshot {
            access: self.access.clone(),
            refresh: self.refresh.clone(),
            account_key: self.key.clone(),
            modern: self.modern.as_ref().map(|modern| modern.state.clone()),
            organization_keys: self.organization_keys.clone(),
            organization_directory: self.organization_directory.clone(),
            send_inventory: self.send_inventory.clone(),
            data: self.data.clone(),
            raw: self.raw.clone(),
            folders: self.folders.clone(),
            premium: self.premium,
            export_policy: self.export_policy.clone(),
            last_sync: self.last_sync,
            pending_events: self.pending_events.clone(),
            skipped: self.skipped,
        };
        if let Some(cache) = &self.cache {
            cache.write(snapshot())?;
        }
        if let (Some(base), Some(forbidden)) = (&self.cache_base, self.pin_forbidden) {
            crate::pin_unlock::apply_policy(base, &self.saved_account()?, forbidden)?;
        }
        if let (Some(base), Some(subject)) = (&self.cache_base, &self.subject) {
            crate::server_cache::Cache::shared(
                base,
                &self.endpoints,
                &self.email,
                subject,
                &self.key,
            )?
            .write(snapshot())?;
        }
        Ok(())
    }

    /// Restores the password cache with the user key released by PIN or Windows Hello unlock.
    pub(crate) fn unlock_with_user_key(
        base: &std::path::Path,
        address: &str,
        email: &str,
        key: &[u8],
    ) -> Result<Self> {
        let (cache, saved) =
            crate::server_cache::Cache::password_cache_for_shared(base, address, email, key)?
                .context("No saved vault for this account and server; sign in online first")?;
        Self::restore_cached(base, address, email, Some(cache), None, saved)
    }

    /// Unlocks a previously authenticated snapshot locally, without contacting a server.
    pub fn unlock_saved(
        base: &std::path::Path,
        address: &str,
        email: &str,
        password: &str,
    ) -> Result<Self> {
        let (cache, saved) = crate::server_cache::Cache::open(base, address, email, password)?;
        let mut session = Self::restore_cached(base, address, email, Some(cache), None, saved)?;
        if let Some(cache) = session
            .cache
            .as_ref()
            .context("Missing password cache")?
            .upgrade(password, &session.key)?
        {
            session.cache = Some(cache);
            session.persist_cache()?;
        }
        Ok(session)
    }

    /// Opens an account-bound shared snapshot using an already authorized peer's user key.
    /// Callers must enforce feature, active-account, origin and device-trust permissions first.
    /// # Errors
    /// Rejects wrong key/identity, policy barriers, legacy password caches and invalid crypto state.
    pub fn unlock_shared_cache(
        base: &std::path::Path,
        address: &str,
        email: &str,
        subject: &str,
        key: &[u8],
    ) -> Result<Self> {
        let (_, shared) =
            crate::server_cache::Cache::open_shared(base, address, email, subject, key)?;
        let (cache, saved) =
            match crate::server_cache::Cache::password_cache_for_shared(base, address, email, key)?
            {
                Some((cache, primary)) => {
                    let primary_version = Self::cached_security_version(&primary, subject, key)?;
                    let shared_version = Self::cached_security_version(&shared, subject, key)?;
                    let saved = if (primary_version, primary.last_sync)
                        >= (shared_version, shared.last_sync)
                    {
                        primary
                    } else {
                        shared
                    };
                    (Some(cache), saved)
                }
                None => (None, shared),
            };
        Self::restore_cached(base, address, email, cache, Some(subject.into()), saved)
    }

    fn cached_security_version(
        saved: &crate::server_cache::Snapshot,
        subject: &str,
        key: &[u8],
    ) -> Result<u64> {
        let Some(state) = &saved.modern else {
            return Ok(0);
        };
        ensure!(
            state.user_id.as_deref() == Some(subject),
            "Cached account differs from shared subject"
        );
        Ok(crate::server_blob::Modern::restore(key, state.clone())?
            .account
            .security_version())
    }

    fn restore_cached(
        base: &std::path::Path,
        address: &str,
        email: &str,
        cache: Option<crate::server_cache::Cache>,
        subject: Option<String>,
        saved: crate::server_cache::Snapshot,
    ) -> Result<Self> {
        if let (Some(subject), Some(modern)) = (&subject, &saved.modern) {
            ensure!(
                modern.user_id.as_deref() == Some(subject.as_str()),
                "Shared account differs from verified V2 state"
            );
        }
        if let Some(keys) = &saved.organization_keys {
            keys.validate(subject.as_deref())?;
        }
        if let Some(inventory) = &saved.send_inventory {
            inventory.validate(
                subject
                    .as_deref()
                    .or_else(|| {
                        saved
                            .organization_keys
                            .as_ref()
                            .and_then(|keys| keys.subject())
                    })
                    .or_else(|| {
                        saved
                            .modern
                            .as_ref()
                            .and_then(|modern| modern.user_id.as_deref())
                    }),
            )?;
        }
        if let Some(directory) = &saved.organization_directory {
            directory.validate(subject.as_deref().or_else(|| {
                saved
                    .organization_keys
                    .as_ref()
                    .and_then(|keys| keys.subject())
            }))?;
        }
        let organization_context = crate::server_org::KeyContext::prepare(
            saved.organization_keys.as_ref(),
            &saved.account_key,
        )?;
        organization_context.report_unavailable();
        let modern = saved
            .modern
            .map(|state| crate::server_blob::Modern::restore(&saved.account_key, state))
            .transpose()?;
        let failed: std::collections::HashSet<_> = saved
            .data
            .items
            .iter()
            .filter(|item| item.decryption_failure)
            .map(|item| item.id.as_str())
            .collect();
        let raw = saved
            .raw
            .into_iter()
            .map(|(id, raw)| {
                if failed.contains(id.as_str()) {
                    return Ok((id, raw));
                }
                Ok((
                    id,
                    Self::hydrate_cipher(&raw, modern.as_ref(), &organization_context)?,
                ))
            })
            .collect::<Result<HashMap<_, _>>>()?;
        let mut data = saved.data;
        for item in &mut data.items {
            if let Some(raw) = raw.get(&item.id) {
                item.archived = archived(raw);
            }
        }
        let mut session = Self {
            client: Self::client()?,
            endpoints: Endpoints::new(address)?,
            email: email.trim().to_lowercase(),
            access: saved.access,
            refresh: saved.refresh,
            key: saved.account_key,
            modern,
            organization_keys: saved.organization_keys,
            organization_context,
            organization_directory: saved.organization_directory,
            send_inventory: saved.send_inventory,
            expires: Instant::now(),
            data,
            raw,
            folders: saved.folders,
            premium: saved.premium,
            export_policy: saved.export_policy,
            last_sync: saved.last_sync,
            pending_events: saved.pending_events,
            skipped: saved.skipped,
            cache,
            cache_base: Some(base.to_path_buf()),
            subject,
            sharing_context: None,
            cached_unlock: true,
            remembered_device: None,
            verified_item: None,
            pin_forbidden: None,
            opened_at: now_millis(),
            push: Default::default(),
            search_cache: Default::default(),
        };
        for index in 0..session.data.items.len() {
            let item = &session.data.items[index];
            if item.kind == Kind::Login
                && !item.decryption_failure
                && (item.uris.is_none() || item.uri_revision.is_none())
                && let Some(raw) = session.raw.get(&item.id)
            {
                let key = session.item_key(raw)?;
                let rows = decode_uris(raw, &key)?;
                let revision = raw["revisionDate"].as_str().map(str::to_owned);
                session.data.items[index].set_uris(rows);
                session.data.items[index].uri_revision = revision;
            }
        }
        Ok(session)
    }

    /// Removes only this session's saved account; it does not revoke server tokens.
    pub fn forget_cache(&self) -> Result<()> {
        if let Some(base) = &self.cache_base {
            return crate::server_cache::forget_account(base, &self.endpoints, &self.email);
        }
        match &self.cache {
            Some(cache) => cache.forget_attached(),
            None => Ok(()),
        }
    }

    pub fn is_cached_unlock(&self) -> bool {
        self.cached_unlock
    }

    pub fn can_generate_totp(&self, id: &str) -> bool {
        (self.premium
            || self
                .raw
                .get(id)
                .is_some_and(|raw| raw["organizationUseTotp"].as_bool() == Some(true)))
            && self.permits_sensitive_access(id)
    }

    /// Organization metadata from the latest validated Sync directory.
    pub fn organizations(&self) -> Vec<crate::organizations::Organization> {
        self.organization_directory
            .as_ref()
            .map(|directory| directory.organizations())
            .unwrap_or_default()
    }

    /// Collection names and individual-vault permissions, retaining decryption-error rows.
    pub fn collections(&self) -> Vec<crate::organizations::CollectionView> {
        self.organization_directory
            .as_ref()
            .map(|directory| directory.collections(&self.organization_context))
            .unwrap_or_default()
    }

    pub fn scope_directory(&self) -> crate::organizations::ScopeDirectory {
        let mut scope = crate::organizations::ScopeDirectory::server(
            self.organizations(),
            self.collections(),
            &self.raw,
        );
        if let Some(directory) = &self.organization_directory {
            scope.apply_view_policy(directory, &self.data.items, &self.raw);
        }
        scope
    }

    /// Current Send policy facts, without granting a Send mutation or sharing entitlement.
    ///
    /// # Errors
    /// Requires a synced account policy inventory, including for legacy cached accounts.
    pub fn send_policy_options(&self) -> Result<crate::send_policy::Options> {
        self.organization_directory
            .as_ref()
            .context("Sync to load Send policy permissions")?
            .send_policy_options()
    }

    /// Maximum session timeout policy from the last Sync, including after a cached unlock.
    pub fn timeout_policy(&self) -> Option<&crate::session_timeout::Policy> {
        self.organization_directory
            .as_ref()
            .and_then(|directory| directory.timeout_policy())
    }

    /// Merged organization generator requirements from the last sync, also after cached unlock.
    ///
    /// # Errors
    /// Rejects policy records that could not be understood.
    pub fn generator_policy(&self) -> Result<crate::generator::Policy> {
        self.organization_directory.as_ref().map_or_else(
            || Ok(Default::default()),
            crate::organizations::Directory::generator_policy,
        )
    }

    pub fn creation_options(&self) -> crate::creation::Options {
        self.organization_directory
            .as_ref()
            .map(|directory| directory.creation_options(&self.organization_context))
            .unwrap_or_else(|| crate::creation::Options {
                notice: Some("Sync your vault to load creation permissions."),
                ..Default::default()
            })
    }

    /// Current ownership-enforcement context, including personal Trash and Archive items.
    ///
    /// # Errors
    /// Requires refreshed policy metadata; cached legacy facts do not imply exemption.
    pub fn ownership_migration(&self) -> Result<Option<crate::creation::MigrationInfo>> {
        let directory = self
            .organization_directory
            .as_ref()
            .context("Sync your vault to check organization transfer requirements")?;
        let Some(organization) = directory.migration_organization()? else {
            return Ok(None);
        };
        let personal_item_count = self
            .raw
            .values()
            .filter(|raw| raw["organizationId"].is_null())
            .count();
        if personal_item_count == 0 {
            return Ok(None);
        }
        let mut collections = self.collections();
        collections.sort_by(|a, b| {
            a.name
                .to_lowercase()
                .cmp(&b.name.to_lowercase())
                .then_with(|| a.id.cmp(&b.id))
        });
        let default_collection_id = collections
            .iter()
            .find(|collection| {
                collection.organization_id == organization.id && collection.is_default_collection()
            })
            .map(|collection| collection.id.clone());
        Ok(Some(crate::creation::MigrationInfo {
            account_id: self
                .subject
                .as_deref()
                .or_else(|| {
                    self.organization_keys
                        .as_ref()
                        .and_then(|keys| keys.subject())
                })
                .context("Missing authenticated account UUID")?
                .parse::<bitwarden_core::UserId>()
                .context("Invalid authenticated account UUID")?
                .to_string(),
            organization_id: organization.id.clone(),
            organization_name: organization.name.clone(),
            default_collection_id,
            personal_item_count,
        }))
    }

    fn validate_creation(
        &self,
        destination: &crate::creation::Destination,
    ) -> Result<crate::creation::Destination> {
        self.organization_directory
            .as_ref()
            .context("Sync your vault to load creation permissions")?
            .validate_creation(destination)
    }

    pub(crate) fn client() -> Result<Client> {
        let mut headers = reqwest::header::HeaderMap::new();
        headers.insert(
            "Bitwarden-Client-Version",
            reqwest::header::HeaderValue::from_static(CLIENT_VERSION),
        );
        for (name, value) in [
            ("Bitwarden-Client-Name", "desktop"),
            ("Device-Type", crate::login_challenge::device_type()),
            ("Accept", "application/json"),
            ("Cache-Control", "no-store"),
            ("Pragma", "no-cache"),
        ] {
            headers.insert(name, reqwest::header::HeaderValue::from_static(value));
        }
        Ok(Client::builder()
            .default_headers(headers)
            .redirect(reqwest::redirect::Policy::none())
            .connect_timeout(Duration::from_secs(30))
            .timeout(Duration::from_secs(30))
            .user_agent("HarborVault/0.1")
            .build()?)
    }
    pub fn item_access(&self, id: &str) -> ItemAccess {
        if self
            .data
            .items
            .iter()
            .any(|item| item.id == id && item.decryption_failure)
        {
            return ItemAccess::Denied;
        }
        self.cipher_metadata_access(id)
    }

    fn cipher_metadata_access(&self, id: &str) -> ItemAccess {
        let Some(raw) = self.raw.get(id) else {
            return ItemAccess::Denied;
        };
        if !raw["partialData"].is_null() {
            return ItemAccess::Denied;
        }
        if !raw["organizationId"].is_null()
            && !raw["organizationId"]
                .as_str()
                .is_some_and(|id| self.organization_context.contains(id))
        {
            return ItemAccess::Denied;
        }
        match &raw["reprompt"] {
            Value::Null => ItemAccess::Allowed,
            value if value.as_u64() == Some(0) => ItemAccess::Allowed,
            value if value.as_u64() == Some(1) => {
                if self.verified_item.as_deref() == Some(id) {
                    ItemAccess::Allowed
                } else {
                    ItemAccess::PasswordRequired
                }
            }
            _ => ItemAccess::Denied,
        }
    }

    pub fn permits_sensitive_access(&self, id: &str) -> bool {
        self.item_access(id) == ItemAccess::Allowed
            && self
                .raw
                .get(id)
                .is_some_and(|raw| permission(&raw["viewPassword"]))
    }

    pub fn permits_clone(&self, id: &str) -> bool {
        self.item_access(id) == ItemAccess::Allowed && self.clone_permission(id)
    }

    fn clone_permission(&self, id: &str) -> bool {
        self.organization_directory
            .as_ref()
            .is_some_and(crate::organizations::Directory::has_creation_owner)
            && self.item_access(id) != ItemAccess::Denied
            && self
                .raw
                .get(id)
                .is_some_and(|raw| permission(&raw["viewPassword"]))
            && self.raw.get(id).is_some_and(|raw| {
                raw["partialData"].is_null()
                    && permission(&raw["permissions"]["clone"])
                    && raw["deletedDate"].is_null()
                    && (!archived(raw) || self.premium)
                    && (raw["organizationId"].is_null()
                        || self
                            .organization_directory
                            .as_ref()
                            .is_some_and(|directory| directory.permits_clone(raw)))
            })
            && self.data.items.iter().any(|item| {
                item.id == id
                    && !item.trash
                    && item.kind != Kind::Passkey
                    && self
                        .organization_directory
                        .as_ref()
                        .is_some_and(|directory| directory.creation_kind_allowed(item.kind))
            })
    }

    pub fn clone_creation_options(&self, id: &str) -> Result<crate::creation::CloneOptions> {
        use crate::creation::{CloneOptions, Destination};
        ensure!(
            self.permits_clone(id),
            "Verify the source and its clone permission first"
        );
        let raw = &self.raw[id];
        let mut options = self.creation_options();
        if self
            .organization_directory
            .as_ref()
            .is_some_and(|directory| directory.clone_excludes_default(raw))
        {
            for org in &mut options.organizations {
                org.collections.retain(|collection| !collection.is_default);
            }
        }
        let initial = if let Some(owner) = raw["organizationId"].as_str() {
            Destination::Organization {
                organization_id: owner.into(),
                collection_ids: raw["collectionIds"]
                    .as_array()
                    .map(|ids| {
                        ids.iter()
                            .filter_map(Value::as_str)
                            .map(str::to_owned)
                            .collect()
                    })
                    .unwrap_or_default(),
            }
        } else if options.personal_allowed {
            Destination::Personal
        } else {
            let owner = options
                .organizations
                .iter()
                .min_by_key(|org| (org.name.to_lowercase(), org.id.clone()))
                .context("Your organization requires an owner, but none is available")?;
            Destination::Organization {
                organization_id: owner.id.clone(),
                collection_ids: Vec::new(),
            }
        };
        Ok(CloneOptions { options, initial })
    }

    pub fn select_item(&mut self, id: Option<&str>) {
        if self.verified_item.is_some() && self.verified_item.as_deref() != id {
            self.clear_item_verification();
        }
    }

    pub fn clear_item_verification(&mut self) {
        self.search_cache.get_mut().clear();
        self.verified_item = None;
    }

    pub fn verify_item(&mut self, id: &str, password: &str) -> Result<()> {
        self.clear_item_verification();
        match self.item_access(id) {
            ItemAccess::Allowed => Ok(()),
            ItemAccess::Denied => {
                bail!("This item is missing or has an unsupported verification policy")
            }
            ItemAccess::PasswordRequired => {
                self.cache
                    .as_ref()
                    .context("Master-password verification is unavailable for this session")?
                    .verify_password(password)?;
                self.verified_item = Some(id.into());
                Ok(())
            }
        }
    }

    /// Decrypts only fields allowed by the current item verification and password policy.
    pub fn custom_fields(&self, id: &str) -> Result<Vec<crate::custom_fields::Field>> {
        ensure!(
            self.item_access(id) == ItemAccess::Allowed,
            "Verify your master password before using this item"
        );
        let cipher = self.raw.get(id).context("Item no longer exists")?;
        decode_custom_fields(
            cipher,
            &self.item_key(cipher)?,
            self.permits_sensitive_access(id),
        )
    }

    pub fn password_history(&self, id: &str) -> Result<Vec<crate::password_history::Entry>> {
        ensure!(
            self.permits_sensitive_access(id),
            "Password history access is restricted"
        );
        let cipher = self.raw.get(id).context("Item no longer exists")?;
        decode_password_history(cipher, &self.item_key(cipher)?)
    }

    pub fn item_dates(&self, id: &str) -> Result<crate::item_dates::ItemDates> {
        crate::item_dates::ItemDates::read(self.raw.get(id).context("Item no longer exists")?)
    }

    pub fn populate_custom_fields(&self, item: &mut Item, source: &str) -> Result<()> {
        item.custom_fields = Some(self.custom_fields(source)?);
        item.custom_fields_revision = Some(custom_revision(&self.raw[source])?);
        Ok(())
    }

    pub fn login_subtitle(&self, id: &str) -> Result<String> {
        ensure!(
            self.permits_sensitive_access(id),
            "Login subtitle access is restricted"
        );
        let item = self
            .data
            .items
            .iter()
            .find(|item| item.id == id)
            .context("Login item no longer exists")?;
        ensure!(item.kind == Kind::Login, "Item is not a Login");
        if !item.username.is_empty() {
            return Ok(item.username.clone());
        }
        let raw = self.raw.get(id).context("Login cipher no longer exists")?;
        fido2_username(raw, &self.item_key(raw)?)
    }

    pub fn search_document(&self, id: &str) -> Result<crate::advanced_search::Document> {
        use crate::advanced_search::{Document, Metadata};
        let item = self
            .data
            .items
            .iter()
            .find(|item| item.id == id)
            .context("Search item no longer exists")?;
        let readable = self.item_access(id) == ItemAccess::Allowed;
        let sensitive = self.permits_sensitive_access(id);
        let mut metadata = Metadata::default();
        if readable {
            let raw = self.raw.get(id).context("Search cipher no longer exists")?;
            let key = self.item_key(raw)?;
            if !raw["fields"].is_null() {
                for row in raw["fields"]
                    .as_array()
                    .context("Invalid search custom fields")?
                {
                    ensure!(row.is_object(), "Invalid search custom field row");
                    // A damaged value is left out; it must not stop every search.
                    metadata.field_strings.extend(field(row, "name", &key).ok());
                    if row["type"].is_null() || row["type"].as_i64() == Some(0) {
                        metadata
                            .field_strings
                            .extend(field(row, "value", &key).ok());
                    }
                }
            }
            if !raw["attachments"].is_null() {
                for row in raw["attachments"]
                    .as_array()
                    .context("Invalid search attachments")?
                {
                    ensure!(row.is_object(), "Invalid search attachment row");
                    metadata
                        .attachment_names
                        .extend(field(row, "fileName", &key).ok());
                }
            }
            if !raw["organizationId"].is_null() {
                metadata.organization_id = raw["organizationId"]
                    .as_str()
                    .context("Invalid search organization ID")?
                    .to_owned();
            }
            if sensitive && item.kind == Kind::Ssh {
                metadata.subtitle =
                    Some(field(&raw["sshKey"], "keyFingerprint", &key).unwrap_or_default());
            }
            if sensitive && item.kind == Kind::Login && item.username.is_empty() {
                metadata.subtitle = Some(fido2_username(raw, &key).unwrap_or_default());
            }
        }
        Document::project(item, metadata, readable, sensitive)
    }

    pub fn display_contents(&self) -> Contents {
        Contents {
            items: self
                .data
                .items
                .iter()
                .map(|original| {
                    let mut item = original.without_transfer_metadata();
                    if self.item_access(&item.id) != ItemAccess::Allowed {
                        item.username.zeroize();
                        item.uri.zeroize();
                        item.uris.zeroize();
                        item.uris = None;
                        item.notes.zeroize();
                        item.credential_id.zeroize();
                        item.user_handle.zeroize();
                        item.counter = 0;
                    }
                    if !self.permits_sensitive_access(&item.id) {
                        item.secret.zeroize();
                        item.totp.zeroize();
                        item.totp = None;
                        item.details = None;
                    }
                    item
                })
                .collect(),
            folders: Vec::new(),
        }
    }

    /// Agent integrations never inherit a drawer's item verification.
    pub fn permits_unprompted_access(&self, id: &str) -> bool {
        self.item_access(id) == ItemAccess::Allowed
            && self.raw.get(id).is_some_and(|cipher| {
                permission(&cipher["viewPassword"])
                    && (cipher["reprompt"].is_null() || cipher["reprompt"].as_u64() == Some(0))
            })
    }

    /// Reports the server-provided edit permission for an existing item.
    pub fn permits_edit(&self, id: &str) -> bool {
        self.item_access(id) == ItemAccess::Allowed && self.edit_permission(id)
    }

    fn edit_permission(&self, id: &str) -> bool {
        self.raw.get(id).is_some_and(|cipher| {
            if cipher["organizationId"].is_null() {
                permission(&cipher["edit"])
            } else {
                cipher["edit"].as_bool() == Some(true)
            }
        })
    }

    fn permits_lifecycle(&self, id: &str, restore: bool) -> bool {
        self.item_access(id) == ItemAccess::Allowed && self.lifecycle_permission(id, restore)
    }

    fn lifecycle_permission(&self, id: &str, restore: bool) -> bool {
        self.raw.get(id).is_some_and(|raw| {
            raw["partialData"].is_null()
                && match &raw["permissions"] {
                    Value::Null => raw["organizationId"].is_null() && permission(&raw["edit"]),
                    Value::Object(permissions) => {
                        permissions
                            .get(if restore { "restore" } else { "delete" })
                            .and_then(Value::as_bool)
                            == Some(true)
                    }
                    _ => false,
                }
        })
    }

    pub fn permits_trash_change(&self, id: &str) -> bool {
        self.data
            .items
            .iter()
            .find(|item| item.id == id)
            .is_some_and(|item| self.permits_lifecycle(id, item.trash))
    }

    pub fn permits_permanent_delete(&self, id: &str) -> bool {
        self.data
            .items
            .iter()
            .any(|item| item.id == id && item.trash)
            && self.permits_lifecycle(id, false)
    }

    fn prepare_delete(&self, id: &str) -> Result<String> {
        ensure!(
            self.permits_permanent_delete(id),
            "This item cannot be permanently deleted; check Trash, verification and delete permission"
        );
        validate_identifier(id)?;
        Ok(format!("/ciphers/{id}"))
    }

    pub fn delete_item(&mut self, id: &str) -> Result<()> {
        let path = self.prepare_delete(id)?;
        self.request(Method::DELETE, &path, None)?;
        self.sync()
    }

    pub fn has_archive_entitlement(&self) -> bool {
        self.premium
    }

    pub fn permits_archive_change(&self, id: &str) -> bool {
        self.item_access(id) == ItemAccess::Allowed
            && self
                .data
                .items
                .iter()
                .any(|item| item.id == id && !item.trash && (item.archived || self.premium))
            && self
                .raw
                .get(id)
                .is_some_and(|raw| raw["partialData"].is_null())
    }

    fn prepare_archive(&self, id: &str, value: bool) -> Result<(&'static str, Value)> {
        validate_identifier(id)?;
        ensure!(
            self.permits_archive_change(id),
            "Archive is unavailable; check item verification, Trash and premium status"
        );
        let item = self
            .data
            .items
            .iter()
            .find(|item| item.id == id)
            .context("Item no longer exists")?;
        ensure!(
            item.archived != value,
            "Archive state changed; open the item again"
        );
        Ok((
            if value {
                "/ciphers/archive"
            } else {
                "/ciphers/unarchive"
            },
            json!({"ids":[id]}),
        ))
    }

    pub fn set_archived(&mut self, id: &str, value: bool) -> Result<()> {
        let (path, body) = self.prepare_archive(id, value)?;
        self.request(Method::PUT, path, Some(&body))?;
        self.sync()?;
        ensure!(
            self.data
                .items
                .iter()
                .any(|item| item.id == id && item.archived == value),
            "The archive state was not confirmed after sync; sync before retrying"
        );
        Ok(())
    }

    pub fn batch_requires_password(&self, ids: &[String]) -> bool {
        ids.iter().any(|id| {
            self.raw
                .get(id)
                .is_some_and(|raw| raw["reprompt"].as_u64() == Some(1))
        })
    }

    pub fn can_select_batch_item(&self, id: &str) -> bool {
        self.cipher_metadata_access(id) != ItemAccess::Denied
            && self
                .raw
                .get(id)
                .is_some_and(|raw| raw["partialData"].is_null())
    }

    pub fn can_archive_batch(&self, ids: &[String], value: bool) -> bool {
        !ids.is_empty()
            && ids.len() <= MAX_BATCH_ITEMS
            && ids.iter().collect::<std::collections::HashSet<_>>().len() == ids.len()
            && ids.iter().all(|id| {
                self.item_access(id) != ItemAccess::Denied
                    && self.data.items.iter().any(|item| {
                        &item.id == id
                            && !item.trash
                            && item.archived != value
                            && (!value || self.premium)
                    })
                    && self
                        .raw
                        .get(id)
                        .is_some_and(|raw| raw["partialData"].is_null())
            })
    }

    fn prepare_archive_many(
        &mut self,
        ids: &[String],
        value: bool,
        password: &str,
    ) -> Result<Value> {
        self.clear_item_verification();
        let result = (|| {
            ensure!(
                self.can_archive_batch(ids, value),
                "Selected items or archive availability changed; reopen the selection"
            );
            if self.batch_requires_password(ids) {
                self.cache
                    .as_ref()
                    .context("Master-password verification is unavailable")?
                    .verify_password(password)?;
            }
            for id in ids {
                if self.item_access(id) == ItemAccess::PasswordRequired {
                    self.verified_item = Some(id.clone());
                }
                self.prepare_archive(id, value)?;
            }
            Ok(json!({"ids":ids}))
        })();
        self.clear_item_verification();
        result
    }

    pub fn validate_archive_batch(
        &mut self,
        ids: &[String],
        value: bool,
        password: &str,
    ) -> Result<()> {
        self.prepare_archive_many(ids, value, password).map(|_| ())
    }

    pub fn set_archived_many(&mut self, ids: &[String], value: bool, password: &str) -> Result<()> {
        let body = self.prepare_archive_many(ids, value, password)?;
        self.batch_request(
            Method::PUT,
            if value {
                "/ciphers/archive"
            } else {
                "/ciphers/unarchive"
            },
            &body,
        )?;
        self.sync()?;
        ensure!(
            ids.iter().all(|id| self
                .data
                .items
                .iter()
                .any(|item| &item.id == id && !item.trash && item.archived == value)),
            "The batch archive state was not confirmed after sync; sync before retrying"
        );
        Ok(())
    }

    pub fn can_move_batch(&self, ids: &[String]) -> bool {
        !ids.is_empty()
            && ids.len() <= MAX_BATCH_ITEMS
            && ids.iter().collect::<std::collections::HashSet<_>>().len() == ids.len()
            && ids.iter().all(|id| {
                self.can_select_batch_item(id)
                    && self
                        .data
                        .items
                        .iter()
                        .any(|item| &item.id == id && !item.trash)
            })
    }

    pub fn validate_move_batch(&mut self, ids: &[String], password: &str) -> Result<()> {
        self.clear_item_verification();
        ensure!(
            self.can_move_batch(ids),
            "Selected items or folder-move availability changed"
        );
        if self.batch_requires_password(ids) {
            self.cache
                .as_ref()
                .context("Master-password verification is unavailable")?
                .verify_password(password)?;
        }
        for id in ids {
            validate_identifier(id)?;
        }
        Ok(())
    }

    pub fn move_items(
        &mut self,
        ids: &[String],
        folder: &crate::folders::FolderChoice,
        password: &str,
    ) -> Result<()> {
        self.validate_move_batch(ids, password)?;
        let folder_id = match folder {
            crate::folders::FolderChoice::Unfiled => None,
            crate::folders::FolderChoice::Existing(id) => {
                validate_identifier(id)?;
                ensure!(
                    self.folders.contains_key(id),
                    "Selected folder no longer exists; reopen the dialog"
                );
                Some(id.as_str())
            }
            crate::folders::FolderChoice::Keep => bail!("Select a destination folder or No folder"),
        };
        self.batch_request(
            Method::PUT,
            "/ciphers/move",
            &json!({"ids":ids,"folderId":folder_id}),
        )?;
        self.sync()?;
        ensure!(
            ids.iter().all(|id| self.raw.get(id).is_some_and(
                |raw| raw["deletedDate"].is_null() && raw["folderId"] == json!(folder_id)
            ) && self
                .data
                .items
                .iter()
                .any(|item| &item.id == id && !item.trash)),
            "Some selected folder assignments were not confirmed after sync; sync before retrying"
        );
        Ok(())
    }

    pub fn can_lifecycle_batch(&self, ids: &[String], action: BatchLifecycle) -> bool {
        !ids.is_empty()
            && ids.len() <= MAX_BATCH_ITEMS
            && ids.iter().collect::<std::collections::HashSet<_>>().len() == ids.len()
            && ids.iter().all(|id| {
                self.can_select_batch_item(id)
                    && self.lifecycle_permission(id, action == BatchLifecycle::Restore)
                    && self.data.items.iter().any(|item| {
                        &item.id == id && item.trash == (action != BatchLifecycle::Trash)
                    })
            })
    }

    fn prepare_lifecycle_many(
        &mut self,
        ids: &[String],
        action: BatchLifecycle,
        password: &str,
    ) -> Result<Value> {
        self.clear_item_verification();
        let result = (|| {
            ensure!(
                self.can_lifecycle_batch(ids, action),
                "Selected items, lifecycle or permissions changed; reopen the selection"
            );
            if self.batch_requires_password(ids) {
                self.cache
                    .as_ref()
                    .context("Master-password verification is unavailable")?
                    .verify_password(password)?;
            }
            for id in ids {
                validate_identifier(id)?;
            }
            Ok(json!({"ids":ids}))
        })();
        self.clear_item_verification();
        result
    }

    pub fn validate_lifecycle_batch(
        &mut self,
        ids: &[String],
        action: BatchLifecycle,
        password: &str,
    ) -> Result<()> {
        self.prepare_lifecycle_many(ids, action, password)
            .map(|_| ())
    }

    pub fn change_lifecycle_many(
        &mut self,
        ids: &[String],
        action: BatchLifecycle,
        password: &str,
    ) -> Result<()> {
        let body = self.prepare_lifecycle_many(ids, action, password)?;
        let (method, path) = match action {
            BatchLifecycle::Trash => (Method::PUT, "/ciphers/delete"),
            BatchLifecycle::Restore => (Method::PUT, "/ciphers/restore"),
            BatchLifecycle::Delete => (Method::DELETE, "/ciphers"),
        };
        self.batch_request(method, path, &body)?;
        self.sync()?;
        ensure!(
            ids.iter().all(|id| match action {
                BatchLifecycle::Delete => !self.raw.contains_key(id),
                _ => self
                    .data
                    .items
                    .iter()
                    .any(|item| &item.id == id && item.trash == (action == BatchLifecycle::Trash)),
            }),
            "Some selected items were not confirmed after sync; sync before retrying"
        );
        Ok(())
    }

    pub fn trash_requires_password(&self) -> bool {
        self.data.items.iter().any(|item| {
            item.trash
                && self
                    .raw
                    .get(&item.id)
                    .is_some_and(|raw| raw["reprompt"].as_u64() == Some(1))
        })
    }

    fn prepare_delete_many(&mut self, ids: &[String], password: &str) -> Result<Value> {
        self.clear_item_verification();
        let result = (|| {
            ensure!(!ids.is_empty(), "Trash is empty");
            let unique: std::collections::HashSet<_> = ids.iter().collect();
            ensure!(unique.len() == ids.len(), "Duplicate deletion targets");
            let needs_password = ids
                .iter()
                .any(|id| self.item_access(id) == ItemAccess::PasswordRequired);
            if needs_password {
                self.cache
                    .as_ref()
                    .context("Master-password verification is unavailable")?
                    .verify_password(password)?;
            }
            for id in ids {
                if self.item_access(id) == ItemAccess::PasswordRequired {
                    self.verified_item = Some(id.clone());
                }
                self.prepare_delete(id)?;
            }
            Ok(json!({"ids":ids}))
        })();
        self.clear_item_verification();
        result
    }

    pub fn delete_items(&mut self, ids: &[String], password: &str) -> Result<()> {
        let body = self.prepare_delete_many(ids, password)?;
        self.batch_request(Method::DELETE, "/ciphers", &body)?;
        self.sync()?;
        ensure!(
            ids.iter().all(|id| !self.raw.contains_key(id)),
            "Some confirmed items remain after sync; sync before retrying deletion"
        );
        Ok(())
    }

    pub fn login(
        address: &str,
        email: &str,
        password: &str,
        otp: &str,
        device: &str,
    ) -> Result<Self> {
        Self::login_to(Endpoints::new(address)?, email, password, otp, device)
    }
    fn login_to(
        endpoints: Endpoints,
        email: &str,
        password: &str,
        otp: &str,
        device: &str,
    ) -> Result<Self> {
        use crate::login_challenge::{LoginAttempt, LoginStep, PendingLogin};
        match PendingLogin::begin_to(endpoints, email, password, otp, device)? {
            LoginAttempt::Authenticated(session) => Ok(*session),
            LoginAttempt::PasswordChange(pending) => {
                Err(crate::password_policy::PasswordChangeRequired {
                    policy: pending.view().policy,
                }
                .into())
            }
            LoginAttempt::Verification(pending) => anyhow::bail!(match pending.step() {
                LoginStep::NewDevice =>
                    "New device verification required. Continue in the native sign-in flow",
                LoginStep::Authenticator =>
                    "Two-step login required. Enter your authenticator code",
                LoginStep::Email =>
                    "Email two-step login required. Continue in the native sign-in flow",
                LoginStep::Yubikey =>
                    "YubiKey two-step login required. Continue in the native sign-in flow",
                LoginStep::WebAuthn =>
                    "Security key two-step login required. Continue in the native sign-in flow",
                LoginStep::Duo | LoginStep::OrganizationDuo =>
                    "Duo two-step login required. Continue in the native sign-in flow",
            }),
        }
    }

    pub(crate) fn from_login(
        client: Client,
        endpoints: Endpoints,
        email: &str,
        master: &[u8; 32],
        password: &str,
        settings: Value,
        login: crate::login_challenge::LoginToken,
    ) -> Result<crate::login_challenge::LoginGrant> {
        Self::from_proof(
            client,
            endpoints,
            email,
            settings,
            login,
            LoginProof::Master {
                key: master,
                password,
            },
        )
    }
    pub(crate) fn from_approved_key(
        client: Client,
        endpoints: Endpoints,
        email: &str,
        settings: Value,
        login: crate::login_challenge::LoginToken,
        key: Zeroizing<Vec<u8>>,
        subject: Option<&str>,
    ) -> Result<crate::login_challenge::LoginGrant> {
        Self::from_proof(
            client,
            endpoints,
            email,
            settings,
            login,
            LoginProof::Approved { key, subject },
        )
    }
    pub(crate) fn from_connector_key(
        client: Client,
        endpoints: Endpoints,
        email: &str,
        settings: Value,
        login: crate::login_challenge::LoginToken,
        key: Zeroizing<Vec<u8>>,
        subject: &str,
    ) -> Result<crate::login_challenge::LoginGrant> {
        ensure!(
            login.method == crate::login_challenge::LoginMethod::Sso
                && crate::key_connector::eligible(&login.reply.0),
            "Key Connector requires an enrolled authenticated SSO account"
        );
        Self::from_proof(
            client,
            endpoints,
            email,
            settings,
            login,
            LoginProof::KeyConnector { key, subject },
        )
    }
    fn from_proof(
        client: Client,
        endpoints: Endpoints,
        email: &str,
        settings: Value,
        login: crate::login_challenge::LoginToken,
        proof: LoginProof<'_>,
    ) -> Result<crate::login_challenge::LoginGrant> {
        let token = login.reply;
        let expires = Instant::now()
            + Duration::from_secs(token.0["expires_in"].as_u64().unwrap_or(3600).min(86400));
        let password = match &proof {
            LoginProof::Master { password, .. } => *password,
            LoginProof::Approved { .. } | LoginProof::KeyConnector { .. } => "",
        };
        let key_connector = matches!(&proof, LoginProof::KeyConnector { .. });
        let mut administrator_reset = false;
        for field in ["ForcePasswordReset", "forcePasswordReset"] {
            if !token.0[field].is_null() {
                administrator_reset |= token.0[field]
                    .as_bool()
                    .context("Invalid password reset flag")?;
            }
        }
        for field in ["ApiUseKeyConnector", "apiUseKeyConnector"] {
            ensure!(
                token.0[field].is_null()
                    || token.0[field].is_boolean()
                        && (key_connector || token.0[field].as_bool() == Some(false)),
                "Key Connector sign-in is not supported yet"
            );
        }
        ensure!(
            required(&token.0, "token_type")?.eq_ignore_ascii_case("Bearer"),
            "Unsupported login token type"
        );
        ensure!(
            !required(&token.0, "access_token")?.is_empty(),
            "Server returned empty authentication tokens"
        );
        let mut reason = if administrator_reset {
            Some(crate::password_change::Reason::Administrator)
        } else if login.method == crate::login_challenge::LoginMethod::Password
            && crate::password_policy::Policy::required_change(&token.0, password, email)?
                .or(login.required_policy)
                .is_some()
        {
            Some(crate::password_change::Reason::Policy)
        } else {
            None
        };
        if reason.is_none() {
            ensure!(
                !required(&token.0, "refresh_token")?.is_empty(),
                "Server returned empty authentication tokens"
            );
        }
        let mut authenticated_subject = None;
        let (key, cache, verified_account) = match proof {
            LoginProof::Master {
                key: master,
                password,
            } => {
                let key = crate::password_prelogin::account_key(&token.0, password, master)?;
                let cache = crate::server_cache::Cache::from_master(
                    crate::server_cache::Header::new(&endpoints, email, settings.clone()),
                    master,
                    &key,
                )?;
                (key, Some(cache), None)
            }
            verified => {
                let (key, subject) = match verified {
                    LoginProof::Approved { key, subject } => (key, subject),
                    LoginProof::KeyConnector { key, subject } => (key, Some(subject)),
                    LoginProof::Master { .. } => unreachable!("Master proof was handled above"),
                };
                let profile = crate::vault_transfer::Json(response(
                    client
                        .get(format!("{}/accounts/profile", endpoints.api))
                        .bearer_auth(required(&token.0, "access_token")?)
                        .send()
                        .context("Cannot verify approved login identity")?,
                )?);
                validate_identifier(
                    crate::password_prelogin::property(&profile.0, "Id")
                        .as_str()
                        .context("Missing authenticated account ID")?,
                )?;
                if let Some(subject) = subject {
                    ensure!(
                        crate::password_prelogin::property(&profile.0, "Id").as_str()
                            == Some(subject),
                        "Approved login subject changed"
                    );
                }
                authenticated_subject = Some(
                    crate::password_prelogin::property(&profile.0, "Id")
                        .as_str()
                        .context("Missing authenticated account ID")?
                        .to_owned(),
                );
                let actual = crate::password_prelogin::property(&profile.0, "Email")
                    .as_str()
                    .context("Missing authenticated account email")?;
                ensure!(
                    !actual.chars().any(char::is_control)
                        && actual.trim().to_lowercase() == email.trim().to_lowercase(),
                    "Approved login belongs to another account"
                );
                for field in ["Key", "PrivateKey", "AccountKeys"] {
                    let lower = format!("{}{}", field[..1].to_ascii_lowercase(), &field[1..]);
                    if let Some(current) = profile.0.get(field).or_else(|| profile.0.get(&lower)) {
                        ensure!(
                            current == crate::password_prelogin::property(&token.0, field),
                            "Account keys changed during device login. Sign in again"
                        );
                    }
                }
                let connector = crate::password_prelogin::property(&profile.0, "UsesKeyConnector");
                ensure!(
                    connector.is_null() || connector.as_bool() == Some(key_connector),
                    "Authenticated account unlock method changed"
                );
                for field in ["ForcePasswordReset", "forcePasswordReset"] {
                    let reset = &profile.0[field];
                    ensure!(
                        reset.is_null() || reset.is_boolean(),
                        "Invalid current password-reset status"
                    );
                    if reset.as_bool() == Some(true) {
                        reason = Some(crate::password_change::Reason::Administrator);
                    }
                }
                let account = crate::v2_crypto::approved_account(&key, &token.0)?;
                let cache = crate::server_cache::Cache::from_user_key(
                    &endpoints,
                    email,
                    settings.clone(),
                    &token.0,
                    &key,
                )?;
                (key, cache, account)
            }
        };
        let verified_account = match verified_account {
            Some(account) => Some(account),
            None => crate::v2_crypto::login_account(&key, &token.0)?,
        };
        let modern = verified_account.map(|account| crate::server_blob::Modern {
            account,
            state: crate::server_blob::State {
                keys: crate::password_prelogin::property(&token.0, "AccountKeys").clone(),
                user_id: None,
            },
        });
        if let Some(reason) = reason {
            let pending =
                crate::password_change::Pending::new(crate::password_change::LoginContext {
                    client,
                    endpoints,
                    email: email.into(),
                    settings,
                    key,
                    token,
                    feature_flags: login.feature_flags,
                    reason,
                })?;
            return Ok(crate::login_challenge::LoginGrant::PasswordChange(
                Box::new(pending),
            ));
        }
        let sharing_context =
            crate::shared_unlock_account::Draft::authenticated(&token.0, &login.feature_flags)?;
        let mut session = Self {
            client,
            endpoints,
            email: email.trim().to_lowercase(),
            access: Zeroizing::new(required(&token.0, "access_token")?.into()),
            refresh: Zeroizing::new(required(&token.0, "refresh_token")?.into()),
            expires,
            key,
            modern,
            organization_keys: crate::server_org::EncryptedKeys::from_token(&token.0)?,
            organization_context: Default::default(),
            organization_directory: None,
            send_inventory: None,
            raw: HashMap::new(),
            folders: HashMap::new(),
            premium: false,
            export_policy: Default::default(),
            last_sync: None,
            pending_events: None,
            data: Contents::default(),
            skipped: 0,
            cache,
            cache_base: None,
            subject: authenticated_subject,
            sharing_context: Some(sharing_context),
            cached_unlock: false,
            remembered_device: None,
            verified_item: None,
            pin_forbidden: None,
            opened_at: now_millis(),
            push: Default::default(),
            search_cache: Default::default(),
        };
        drop(token);
        session.sync()?;
        Ok(crate::login_challenge::LoginGrant::Vault(Box::new(session)))
    }

    fn refresh_access(&mut self) -> Result<()> {
        if self.expires <= Instant::now() + Duration::from_secs(60) {
            let reply = self
                .client
                .post(format!("{}/connect/token", self.endpoints.identity))
                .form(&[
                    ("grant_type", "refresh_token"),
                    ("refresh_token", self.refresh.as_str()),
                    ("client_id", "desktop"),
                ])
                .send()?;
            ensure!(
                !matches!(
                    reply.status(),
                    reqwest::StatusCode::BAD_REQUEST | reqwest::StatusCode::UNAUTHORIZED
                ),
                "Your session on this server has expired. Sign out, then sign in again"
            );
            let mut v = response(reply)?;
            self.access = Zeroizing::new(required(&v, "access_token")?.into());
            if let Some(s) = v["refresh_token"].as_str() {
                self.refresh = Zeroizing::new(s.into());
            }
            self.expires = Instant::now()
                + Duration::from_secs(v["expires_in"].as_u64().unwrap_or(3600).min(86400));
            if let Some(o) = v.as_object_mut() {
                for (_, v) in o.iter_mut() {
                    if let Value::String(s) = v {
                        use zeroize::Zeroize;
                        s.zeroize();
                    }
                }
            }
            self.push.publish(&self.access, self.expires);
            // The new tokens work without the cache; the next sync writes them again.
            if let Err(error) = self.persist_cache() {
                eprintln!("Cannot save the renewed session: {error:#}");
            }
        }
        Ok(())
    }

    /// Sends a change to several items. A server may stop halfway, so a failure is followed by
    /// a sync that shows what was done.
    fn batch_request(&mut self, method: Method, path: &str, body: &Value) -> Result<()> {
        let Err(error) = self.request(method, path, Some(body)) else {
            return Ok(());
        };
        Err(match self.sync() {
            Ok(()) => error.context("Some items may not have changed; the list was synced"),
            Err(sync) => anyhow::anyhow!("{error:#}; Sync failed: {sync:#}"),
        })
    }

    /// Returns nothing when the server does not have this request at all.
    fn optional_request(
        &mut self,
        method: Method,
        path: &str,
        body: &Value,
    ) -> Result<Option<Value>> {
        let reply = self.send(method, path, Some(body))?;
        let status = reply.status();
        if !matches!(
            status,
            reqwest::StatusCode::NOT_FOUND | reqwest::StatusCode::METHOD_NOT_ALLOWED
        ) {
            return response(reply).map(Some);
        }
        // A refusal of the request itself comes with a message.
        let text = reply.text().unwrap_or_default();
        let reason = failure_reason(&serde_json::from_str(&text).unwrap_or(Value::Null));
        ensure!(reason.is_empty(), "Server returned {status}: {reason}");
        Ok(None)
    }

    /// The sync after a saved item.
    fn sync_saved(&mut self) -> Result<()> {
        self.sync()
            .context("Saved on the server, but Sync failed. Sync before saving again")
    }

    fn request(&mut self, method: Method, path: &str, body: Option<&Value>) -> Result<Value> {
        let res = self.send(method, path, body)?;
        if res.status().is_success()
            && (res.status() == reqwest::StatusCode::NO_CONTENT || res.content_length() == Some(0))
        {
            return Ok(Value::Null);
        }
        response(res)
    }
    fn send(
        &mut self,
        method: Method,
        path: &str,
        body: Option<&Value>,
    ) -> Result<reqwest::blocking::Response> {
        self.search_cache.get_mut().clear();
        self.refresh_access()?;
        let send = |session: &Self| {
            let mut req = session
                .client
                .request(method.clone(), format!("{}{path}", session.endpoints.api))
                .bearer_auth(session.access.as_str());
            if path.starts_with("/sync") {
                // A large vault on a slow line takes longer than any other reply.
                req = req.timeout(Duration::from_secs(120));
            }
            if let Some(body) = body {
                req = req.json(body);
            }
            req.send()
                .context("Server request failed; sync again before retrying changes")
        };
        let mut res = send(self)?;
        if res.status() == reqwest::StatusCode::UNAUTHORIZED {
            // The token ended early, for example across sleep. The server did nothing yet.
            self.expires = Instant::now();
            self.refresh_access()?;
            res = send(self)?;
        }
        Ok(res)
    }
    /// Sends a request this session builds itself, and once more with a new token if the server
    /// refused the old one. A refused request did nothing.
    fn authorized(
        &mut self,
        build: impl Fn(&Self) -> reqwest::blocking::RequestBuilder,
    ) -> reqwest::Result<reqwest::blocking::Response> {
        let reply = build(self).bearer_auth(self.access.as_str()).send()?;
        if reply.status() != reqwest::StatusCode::UNAUTHORIZED {
            return Ok(reply);
        }
        self.expires = Instant::now();
        if let Err(error) = self.refresh_access() {
            eprintln!("Cannot renew the session: {error:#}");
            return Ok(reply);
        }
        build(self).bearer_auth(self.access.as_str()).send()
    }
    fn item_key(&self, v: &Value) -> Result<Zeroizing<Vec<u8>>> {
        if !v["organizationId"].is_null() {
            ensure!(
                v["key"].is_null() || v["key"].is_string(),
                "Invalid organization item-key wrapper"
            );
            return self.organization_context.item_key(
                v["organizationId"]
                    .as_str()
                    .context("Invalid item organization UUID")?,
                v["key"].as_str(),
            );
        }
        if let Some(modern) = &self.modern {
            return modern.account.item_key(v["key"].as_str());
        }
        match v["key"].as_str() {
            Some(s) => decrypt(s, &self.key),
            None => Ok(Zeroizing::new(self.key.to_vec())),
        }
    }

    fn hydrate_cipher(
        raw: &Value,
        modern: Option<&crate::server_blob::Modern>,
        organizations: &crate::server_org::KeyContext,
    ) -> Result<Value> {
        if !raw["organizationId"].is_null() {
            let id = raw["organizationId"]
                .as_str()
                .context("Invalid item organization UUID")?;
            return crate::server_blob::hydrate(raw, &organizations.scope(id)?);
        }
        match modern {
            Some(modern) => modern.hydrate(raw),
            None => {
                ensure!(
                    raw["data"].is_null(),
                    "Vault blobs require verified V2 account state"
                );
                Ok(raw.clone())
            }
        }
    }
    pub fn sync(&mut self) -> Result<()> {
        self.sync_at(chrono::Utc::now().timestamp_millis())
    }

    fn sync_at(&mut self, started: i64) -> Result<()> {
        self.clear_item_verification();
        let v = self.request(Method::GET, "/sync?excludeDomains=true", None)?;
        self.apply_sync(&v)?;
        self.cached_unlock = false;
        self.record_sync(started)?;
        if let Err(error) = self.retry_pending_send_deletions() {
            eprintln!("Sync: pending Send deletion cleanup failed: {error:#}");
        }
        Ok(())
    }

    fn record_sync(&mut self, started: i64) -> Result<()> {
        let previous = self.last_sync.replace(started);
        if let Err(error) = self.persist_cache() {
            self.last_sync = previous;
            return Err(error);
        }
        Ok(())
    }

    /// Starts push notifications for this account, replacing an earlier listener.
    ///
    /// # Errors
    /// Rejects an unsupported server or a worker that cannot be started.
    pub fn start_notifications(&mut self) -> Result<crate::notifications::Listener> {
        let device = device_id()?;
        self.push
            .start(&self.endpoints, device, &self.access, self.expires)
    }

    /// Reports when a periodic check is eligible, without contacting the server.
    pub fn background_sync_due(&self, now: i64) -> bool {
        crate::background_sync::due(self.last_sync, now)
    }

    /// Checks the account revision before a periodic full sync; negative means account deletion.
    pub fn background_sync(&mut self) -> Result<crate::background_sync::Revision> {
        use crate::background_sync::Revision;
        let started = chrono::Utc::now().timestamp_millis();
        if let Some(last) = self.last_sync.filter(|last| *last != 0) {
            let revision = self.request(Method::GET, "/accounts/revision-date", None)?;
            let revision = revision.as_i64().context("Invalid account revision date")?;
            match crate::background_sync::revision(revision, last) {
                Revision::AccountDeleted => return Ok(Revision::AccountDeleted),
                Revision::Unchanged => {
                    self.record_sync(started)?;
                    return Ok(Revision::Unchanged);
                }
                Revision::Changed => {}
            }
        }
        self.sync_at(started)?;
        Ok(Revision::Changed)
    }
    fn apply_sync(&mut self, v: &Value) -> Result<()> {
        self.clear_item_verification();
        let profile = crate::password_prelogin::property(v, "Profile");
        let identity = match (
            crate::password_prelogin::property(profile, "Id").as_str(),
            crate::password_prelogin::property(profile, "Email").as_str(),
        ) {
            (Some(id), Some(email)) => {
                let _: bitwarden_core::UserId = id.parse().context("Invalid Sync account UUID")?;
                ensure!(
                    !email.chars().any(char::is_control)
                        && email.trim().to_lowercase() == self.email,
                    "Sync account email changed"
                );
                ensure!(
                    self.subject
                        .as_deref()
                        .is_none_or(|previous| previous == id),
                    "Sync account subject changed"
                );
                Some(id.to_owned())
            }
            _ => {
                ensure!(
                    self.subject.is_none(),
                    "Sync is missing its authenticated account identity"
                );
                None
            }
        };
        let organization_keys =
            crate::server_org::EncryptedKeys::sync(self.organization_keys.as_ref(), profile)?;
        let organization_directory = crate::organizations::Directory::from_sync(v)?;
        let send_inventory = crate::send_inventory::Inventory::sync(
            self.send_inventory.as_ref(),
            v,
            identity.as_deref(),
        )?;
        let premium = premium_from_profile(profile)?;
        self.pin_forbidden = crate::pin_unlock::policy_forbids(v).or(self.pin_forbidden);
        let organization_context =
            crate::server_org::KeyContext::prepare(organization_keys.as_ref(), &self.key)?;
        if let Some(modern) = &mut self.modern {
            modern.set_user(&v["profile"])?;
            let keys = crate::password_prelogin::property(&v["profile"], "AccountKeys");
            if !keys.is_null() {
                let verified = crate::v2_crypto::Account::from_response(&self.key, keys)?;
                ensure!(
                    verified.security_version() >= modern.account.security_version(),
                    "Account security state regressed"
                );
                modern.state.keys = keys.clone();
                modern.account = verified;
            }
        }
        organization_context.report_unavailable();
        let metadata_changed = self.organization_keys != organization_keys;
        let directory_changed = self.organization_directory != organization_directory;
        let changed_organizations = crate::organizations::Directory::changed_organizations(
            self.organization_directory.as_ref(),
            organization_directory.as_ref(),
        );
        let entitlement_changed = self.premium != premium;
        self.organization_context = organization_context;
        self.organization_keys = organization_keys;
        self.organization_directory = organization_directory;
        self.premium = premium;
        if identity.is_some() {
            self.subject = identity.clone();
        }
        let revoked: std::collections::HashSet<_> = self
            .raw
            .iter()
            .filter_map(|(id, raw)| {
                (!raw["organizationId"].is_null()
                    && (!raw["organizationId"]
                        .as_str()
                        .is_some_and(|id| self.organization_context.contains(id))
                        || raw["organizationId"].as_str().is_some_and(|id| {
                            changed_organizations.contains(&id.to_ascii_lowercase())
                        })))
                .then_some(id.clone())
            })
            .collect();
        self.raw.retain(|id, _| !revoked.contains(id));
        self.data.items.retain(|item| !revoked.contains(&item.id));
        // Membership is committed before cipher projection, as in the source Sync profile stage.
        if metadata_changed || directory_changed || entitlement_changed || !revoked.is_empty() {
            self.persist_cache()?;
        }
        let mut folders = HashMap::new();
        for folder in v["folders"].as_array().context("Missing server folders")? {
            folders.insert(
                required(folder, "id")?.into(),
                // One damaged name must not stop Sync; renaming the folder repairs it.
                field(folder, "name", &self.key)
                    .unwrap_or_else(|_| "[error: cannot decrypt]".into()),
            );
        }
        let mut data = Contents::default();
        let mut raw = HashMap::new();
        let mut skipped = 0;
        let mut failures = 0;
        let kind_of = |cipher: &Value| match cipher["type"].as_u64() {
            Some(1) => Some(Kind::Login),
            Some(2) => Some(Kind::Note),
            Some(3) => Some(Kind::Card),
            Some(4) => Some(Kind::Identity),
            Some(5) => Some(Kind::Ssh),
            Some(6) => Some(Kind::BankAccount),
            Some(7) => Some(Kind::DriversLicense),
            Some(8) => Some(Kind::Passport),
            _ => None,
        };
        for cipher in v["ciphers"].as_array().context("Missing server ciphers")? {
            if !cipher["partialData"].is_null()
                || cipher["organizationId"]
                    .as_str()
                    .is_some_and(|id| self.organization_context.excludes(id))
            {
                skipped += 1;
                continue;
            }
            let kind = match kind_of(cipher) {
                Some(kind) => kind,
                None if !cipher["data"].is_null() => Kind::Login,
                _ => {
                    skipped += 1;
                    continue;
                }
            };
            let mut item = Item::new(kind);
            item.id = required(cipher, "id")?.into();
            ensure!(
                item.id.len() <= 64
                    && !item.id.is_empty()
                    && item
                        .id
                        .bytes()
                        .all(|c| c.is_ascii_alphanumeric() || c == b'-' || c == b'_'),
                "Invalid server item identifier"
            );
            item.favorite = cipher["favorite"].as_bool().unwrap_or(false);
            item.trash = !cipher["deletedDate"].is_null();
            item.archived = archived(cipher);
            item.folder = cipher["folderId"]
                .as_str()
                .and_then(|id| folders.get(id))
                .cloned()
                .unwrap_or_default();

            ensure!(
                !raw.contains_key(&item.id),
                "Duplicate server item identifier"
            );
            let projected = (|| -> Result<(Item, Value)> {
                let hydrated =
                    Self::hydrate_cipher(cipher, self.modern.as_ref(), &self.organization_context)?;
                let cipher = &hydrated;
                let key = self.item_key(cipher)?;
                let mut item = item.clone();
                let kind = kind_of(cipher).context("Unsupported hydrated item type")?;
                item.kind = kind;
                item.details = crate::structured::Details::new(kind);
                item.name = field(cipher, "name", &key)?;
                item.notes = field(cipher, "notes", &key)?;
                match kind {
                    Kind::Login => {
                        item.username = field(&cipher["login"], "username", &key)?;
                        item.secret = field(&cipher["login"], "password", &key)?;
                        item.totp = Some(field(&cipher["login"], "totp", &key)?);
                        item.set_uris(decode_uris(cipher, &key)?);
                        item.uri_revision = cipher["revisionDate"].as_str().map(str::to_owned);
                    }
                    Kind::Ssh => item.secret = field(&cipher["sshKey"], "privateKey", &key)?,
                    Kind::Card => {
                        item.username = field(&cipher["card"], "cardholderName", &key)?;
                        item.details = Some(structured(&cipher["card"], Kind::Card, &key)?);
                    }
                    Kind::Identity => {
                        item.username = field(&cipher["identity"], "firstName", &key)?;
                        item.details = Some(structured(&cipher["identity"], Kind::Identity, &key)?);
                    }
                    Kind::BankAccount => {
                        let details = structured(&cipher["bankAccount"], kind, &key)?;
                        item.username = details.summary().to_string();
                        item.details = Some(details);
                    }
                    Kind::Passport | Kind::DriversLicense => {
                        let section = if kind == Kind::Passport {
                            "passport"
                        } else {
                            "driversLicense"
                        };
                        let details = structured(&cipher[section], kind, &key)?;
                        item.username = details.summary().to_string();
                        item.details = Some(details);
                    }
                    _ => {}
                }

                Ok((item, hydrated))
            })();
            let (item, record) = match projected {
                Ok(projected) => projected,
                Err(_) => {
                    failures += 1;
                    item.name = "[error: cannot decrypt]".into();
                    item.decryption_failure = true;
                    (item, cipher.clone())
                }
            };
            raw.insert(item.id.clone(), record);
            data.items.push(item);
        }
        if failures > 0 {
            eprintln!("Failed to decrypt {failures} server items; ciphertext retained");
        }
        self.data = data;
        self.raw = raw;
        self.folders = folders;
        self.export_policy = crate::export_policy::ExportPolicy::from_sync(v);
        self.skipped = skipped;
        if identity.is_some() {
            self.subject = identity;
        }
        if let Some(subject) = self.subject.as_deref() {
            if let Some(queue) = &self.pending_events {
                queue.validate(Some(subject))?;
            } else {
                self.pending_events = Some(crate::ownership_events::Queue::new(subject)?);
            }
        }
        self.send_inventory = send_inventory;
        Ok(())
    }
    pub fn save(&mut self, item: Item) -> Result<()> {
        let (method, path, body) = self.prepare_save(&item)?;
        self.request(method, &path, Some(&body))?;
        self.sync_saved()
    }

    fn prepare_edit(
        &self,
        item: &Item,
        folder: &crate::folders::FolderChoice,
    ) -> Result<(Method, String, Value)> {
        let (method, path, mut body) = self.prepare_save_with_folder(item, folder)?;
        if item.archived && !self.premium {
            body["archivedDate"] = Value::Null;
            if let Some(object) = body.as_object_mut() {
                object.remove("isArchived");
            }
        }
        Ok((method, path, body))
    }

    pub fn save_edited(&mut self, item: Item) -> Result<()> {
        self.save_edited_with_folder(item, &crate::folders::FolderChoice::Keep)
    }

    pub fn save_edited_with_folder(
        &mut self,
        item: Item,
        folder: &crate::folders::FolderChoice,
    ) -> Result<()> {
        let restore = item.archived && !self.premium;
        let (method, path, body) = self.prepare_edit(&item, folder)?;
        self.request(method, &path, Some(&body))?;
        self.sync_saved()?;
        ensure!(
            !restore
                || self
                    .data
                    .items
                    .iter()
                    .any(|current| current.id == item.id && !current.archived),
            "The item was not unarchived after save; sync before retrying"
        );
        Ok(())
    }

    pub fn save_clone(&mut self, source: &str, item: Item) -> Result<()> {
        self.save_clone_with_folder(source, item, &crate::folders::FolderChoice::Keep)
    }

    pub fn save_clone_with_folder(
        &mut self,
        source: &str,
        item: Item,
        folder: &crate::folders::FolderChoice,
    ) -> Result<()> {
        ensure!(
            self.raw
                .get(source)
                .is_some_and(|raw| raw["organizationId"].is_null()),
            "Organization clones require an explicit destination"
        );
        self.save_clone_with_destination(
            source,
            item,
            folder,
            &crate::creation::Destination::Personal,
        )
    }

    pub fn save_clone_with_destination(
        &mut self,
        source: &str,
        item: Item,
        folder: &crate::folders::FolderChoice,
        destination: &crate::creation::Destination,
    ) -> Result<()> {
        let (method, path, body) = self.prepare_clone(source, &item, folder, destination)?;
        self.request(method, &path, Some(&body))?;
        self.sync_saved()
    }

    fn prepare_clone(
        &self,
        source: &str,
        item: &Item,
        folder: &crate::folders::FolderChoice,
        destination: &crate::creation::Destination,
    ) -> Result<(Method, String, Value)> {
        ensure!(
            self.permits_clone(source),
            "Verify the source and its clone permission first"
        );
        let original = self
            .data
            .items
            .iter()
            .find(|old| old.id == source)
            .context("Clone source no longer exists")?;
        ensure!(
            item.kind == original.kind && !item.trash && item.archived == original.archived,
            "Clone type or lifecycle state changed"
        );
        ensure!(
            !self.raw.contains_key(&item.id),
            "Clone must have a new identifier"
        );
        ensure!(
            item.credential_id.is_empty() && item.user_handle.is_empty() && item.counter == 0,
            "Provider credentials cannot be cloned"
        );
        crate::vault::validate(item)?;
        ensure!(
            item.kind != Kind::Note || item.secret.is_empty(),
            "Put secure note contents in the Notes field"
        );
        let raw = &self.raw[source];
        validate_custom_revision(item, raw)?;
        validate_uri_revision(item, raw)?;
        let destination = self.validate_creation(destination)?;
        ensure!(
            self.organization_directory
                .as_ref()
                .is_none_or(|directory| directory.clone_destination_allowed(raw, &destination)),
            "Clones from shared collections cannot enter a default collection"
        );
        let old_key = self.item_key(raw)?;
        let mut key = Zeroizing::new(vec![0; 64]);
        OsRng.fill_bytes(&mut key);
        let mut body = raw.clone();
        let object = body.as_object_mut().context("Invalid source cipher")?;
        for field in [
            "id",
            "key",
            "creationDate",
            "revisionDate",
            "lastKnownRevisionDate",
            "deletedDate",
            "archivedDate",
            "isArchived",
            "attachments",
            "edit",
            "viewPassword",
            "permissions",
            "data",
            "attachments2",
            "organizationUseTotp",
            "encryptedFor",
            "encryptedByKeyId",
            "localData",
            "partialData",
        ] {
            object.remove(field);
        }
        if let Some(login) = body["login"].as_object_mut() {
            login.remove("fido2Credentials");
        }
        reencrypt_fields(&mut body, &old_key, &key)?;
        let seed = self.creation_seed(item.kind, &destination, &key)?;
        for name in ["organizationId", "collectionIds", "key"] {
            body[name] = seed[name].clone();
        }
        if item.archived {
            ensure!(
                raw["archivedDate"].is_string(),
                "Sync the archived source before cloning"
            );
            body["archivedDate"] = raw["archivedDate"].clone();
        }
        let body = self.encode_item(item, Some(&body), true, Some(&original.folder), folder)?;
        let body = self.finish_cipher(
            body,
            if matches!(
                destination,
                crate::creation::Destination::Organization { .. }
            ) {
                Some(&seed)
            } else {
                None
            },
        )?;
        Self::creation_request(destination, body)
    }

    fn prepare_save(&self, item: &Item) -> Result<(Method, String, Value)> {
        self.prepare_save_with_folder(item, &crate::folders::FolderChoice::Keep)
    }

    fn prepare_save_with_folder(
        &self,
        item: &Item,
        folder: &crate::folders::FolderChoice,
    ) -> Result<(Method, String, Value)> {
        if !self.raw.contains_key(&item.id) {
            return self.prepare_create(
                item,
                folder,
                &crate::creation::Destination::Personal,
                None,
            );
        }
        self.prepare_save_at(item, folder, None)
    }

    pub fn save_created(
        &mut self,
        item: Item,
        folder: &crate::folders::FolderChoice,
        destination: &crate::creation::Destination,
    ) -> Result<()> {
        let (method, path, body) = self.prepare_create(&item, folder, destination, None)?;
        self.request(method, &path, Some(&body))?;
        self.sync_saved()
    }

    /// `passkey` is a plain `fido2Credentials` row for a new login.
    fn prepare_create(
        &self,
        item: &Item,
        folder: &crate::folders::FolderChoice,
        destination: &crate::creation::Destination,
        passkey: Option<&Value>,
    ) -> Result<(Method, String, Value)> {
        ensure!(
            !self.raw.contains_key(&item.id)
                && !self.data.items.iter().any(|old| old.id == item.id),
            "Creation requires a new item identifier"
        );
        ensure!(
            !item.trash && !item.archived && !item.decryption_failure,
            "A new item cannot start deleted, archived or undecryptable"
        );
        let destination = self.validate_creation(destination)?;
        ensure!(
            self.organization_directory
                .as_ref()
                .is_some_and(|directory| directory.creation_kind_allowed(item.kind)),
            "Your organization policy restricts this item type"
        );
        let mut key = Zeroizing::new(vec![0; 64]);
        OsRng.fill_bytes(&mut key);
        let mut seed = self.creation_seed(item.kind, &destination, &key)?;
        if let Some(row) = passkey {
            seed["login"] = json!({"fido2Credentials": [passkeys::sealed(row, &key)?]});
        }
        let (_, _, body) = self.prepare_save_at(item, folder, Some(&seed))?;
        Self::creation_request(destination, body)
    }

    fn creation_seed(
        &self,
        kind: Kind,
        destination: &crate::creation::Destination,
        key: &[u8],
    ) -> Result<Value> {
        use crate::creation::Destination;
        let mut seed =
            json!({"type":cipher_type(kind),"organizationId":null,"collectionIds":[],"reprompt":0});
        if kind == Kind::Note {
            seed["secureNote"] = json!({"type":0});
        }
        seed["key"] = match destination {
            Destination::Personal => {
                if let Some(modern) = &self.modern {
                    modern.account.wrap_item_key(key)?
                } else {
                    encrypt(key, &self.key)?
                }
            }
            Destination::Organization {
                organization_id,
                collection_ids,
            } => {
                let scope = self.organization_context.scope(organization_id)?;
                seed["organizationId"] = organization_id.clone().into();
                seed["collectionIds"] = json!(collection_ids);
                scope.wrap_item_key(key)?
            }
        }
        .into();
        Ok(seed)
    }

    fn creation_request(
        destination: crate::creation::Destination,
        mut body: Value,
    ) -> Result<(Method, String, Value)> {
        use crate::creation::Destination;
        body.as_object_mut()
            .context("Invalid creation cipher")?
            .remove("collectionIds");
        match destination {
            Destination::Personal => Ok((Method::POST, "/ciphers".into(), body)),
            Destination::Organization { collection_ids, .. } => Ok((
                Method::POST,
                "/ciphers/create".into(),
                json!({"cipher":body,"collectionIds":collection_ids}),
            )),
        }
    }

    fn prepare_save_at(
        &self,
        item: &Item,
        folder: &crate::folders::FolderChoice,
        creation_seed: Option<&Value>,
    ) -> Result<(Method, String, Value)> {
        if item.kind == Kind::Note {
            ensure!(
                item.secret.is_empty(),
                "Put secure note contents in the Notes field"
            );
        }
        let existing = self.raw.get(&item.id).cloned();
        let sensitive = existing.is_none() || self.permits_sensitive_access(&item.id);
        let mut validated = item.clone();
        if let Some(raw) = &existing {
            validate_uri_revision(item, raw)?;
            validate_custom_revision(item, raw)?;
            let old = self
                .data
                .items
                .iter()
                .find(|old| old.id == item.id)
                .context("Item missing from sync")?;
            ensure!(
                self.item_access(&item.id) == ItemAccess::Allowed,
                "Verify your master password before using this item"
            );
            ensure!(old.kind == item.kind, "Server item type cannot be changed");
            ensure!(
                old.archived == item.archived,
                "Use Archive or Unarchive to change this state"
            );
            if !sensitive {
                ensure!(
                    item.secret.is_empty() && item.details.is_none() && item.totp.is_none(),
                    "The server does not permit changing this hidden value"
                );
                validated.secret = old.secret.clone();
                validated.totp = old.totp.clone();
                validated.details = old.details.clone();
            }
            if old.trash != item.trash {
                if existing
                    .as_ref()
                    .is_some_and(|raw| raw["permissions"].is_null())
                {
                    ensure!(self.permits_edit(&item.id), "This item is read only");
                }
                ensure!(
                    self.permits_trash_change(&item.id),
                    "This item's delete or restore permission is restricted"
                );
                let path = format!(
                    "/ciphers/{}/{}",
                    item.id,
                    if item.trash { "delete" } else { "restore" }
                );
                return Ok((Method::PUT, path, json!({})));
            }
            ensure!(self.permits_edit(&item.id), "This item is read only");
            ensure!(!old.trash, "Restore this item before editing");
        }
        crate::vault::validate(&validated)?;
        ensure!(
            matches!(
                item.kind,
                Kind::Login
                    | Kind::Note
                    | Kind::Ssh
                    | Kind::Card
                    | Kind::Identity
                    | Kind::BankAccount
                    | Kind::DriversLicense
                    | Kind::Passport
            ),
            "This server item type cannot be edited"
        );
        if matches!(
            item.kind,
            Kind::Card | Kind::Identity | Kind::BankAccount | Kind::Passport | Kind::DriversLicense
        ) && sensitive
        {
            ensure!(
                item.details.is_some() || existing.is_some(),
                "Structured fields are required"
            );
            ensure!(
                item.secret.is_empty()
                    || self
                        .data
                        .items
                        .iter()
                        .any(|old| old.id == item.id && old.secret == item.secret),
                "Legacy private values must be kept unchanged; sync before editing structured server fields"
            );
        }
        let old_folder = self
            .data
            .items
            .iter()
            .find(|old| old.id == item.id)
            .map(|old| old.folder.as_str());
        let source = existing.as_ref().or(creation_seed);
        let mut body = self.encode_item(item, source, sensitive, old_folder, folder)?;
        if let Some(raw) = &existing {
            body["lastKnownRevisionDate"] = raw["revisionDate"].clone();
        }
        let (method, path) = if existing.is_some() {
            (Method::PUT, format!("/ciphers/{}", item.id))
        } else {
            (Method::POST, "/ciphers".into())
        };
        Ok((method, path, self.finish_cipher(body, source)?))
    }

    fn finish_cipher(&self, mut body: Value, source: Option<&Value>) -> Result<Value> {
        if !body["organizationId"].is_null() {
            let id = body["organizationId"]
                .as_str()
                .context("Invalid item organization UUID")?;
            let scope = self.organization_context.scope(id)?;
            scope.validate_owner(&body["organizationId"])?;
            let source =
                source.context("Organization creation requires an explicit destination flow")?;
            scope.validate_owner(&source["organizationId"])?;
            ensure!(
                body["partialData"].is_null() && source["partialData"].is_null(),
                "Restricted organization views cannot be saved as full items"
            );
            let user = self
                .subject
                .as_deref()
                .or_else(|| {
                    self.organization_keys
                        .as_ref()
                        .and_then(|keys| keys.subject())
                })
                .context("Missing organization cipher encrypting user UUID")?;
            if source["data"].is_null() {
                ensure!(
                    body["data"].is_null(),
                    "Changing organization cipher format requires an explicit flow"
                );
                let _: bitwarden_core::UserId = user
                    .parse()
                    .context("Invalid cipher encrypting user UUID")?;
                body["encryptedFor"] = user.into();
                body["encryptedByKeyId"] = scope.key_id()?.into();
                crate::server_blob::attachments_request(&mut body)?;
                return Ok(body);
            }
            return crate::server_blob::legacy(body, source, &scope, user);
        }
        match &self.modern {
            Some(modern) => modern.seal(body, source),
            None => {
                if let Some(user) = self.subject.as_deref().or_else(|| {
                    self.organization_keys
                        .as_ref()
                        .and_then(|keys| keys.subject())
                }) {
                    let _: bitwarden_core::UserId = user
                        .parse()
                        .context("Invalid cipher encrypting user UUID")?;
                    let key = bitwarden_crypto::SymmetricCryptoKey::try_from(
                        &bitwarden_crypto::BitwardenLegacyKeyBytes::from(self.key.as_slice()),
                    )?;
                    body["encryptedFor"] = user.into();
                    body["encryptedByKeyId"] = key
                        .key_id()
                        .context("User key has no identifier")?
                        .to_string()
                        .into();
                }
                crate::server_blob::attachments_request(&mut body)?;
                Ok(body)
            }
        }
    }

    fn encode_item(
        &self,
        item: &Item,
        existing: Option<&Value>,
        sensitive: bool,
        old_folder: Option<&str>,
        folder: &crate::folders::FolderChoice,
    ) -> Result<Value> {
        ensure!(
            item.transfer_metadata.is_none(),
            "Local transfer metadata cannot be saved to a server account"
        );
        let mut body=existing.cloned().unwrap_or_else(||json!({"type":cipher_type(item.kind),"organizationId":null,"collectionIds":[],"secureNote":{"type":0}}));
        let key = self.item_key(&body)?;
        body["name"] = encrypt(item.name.as_bytes(), &key)?.into();
        body["notes"] = encrypt(item.notes.as_bytes(), &key)?.into();
        body["favorite"] = item.favorite.into();
        if let crate::folders::FolderChoice::Existing(id) = folder {
            validate_identifier(id)?;
            ensure!(
                self.folders.get(id) == Some(&item.folder),
                "The selected folder no longer exists; reopen the item form"
            );
            body["folderId"] = id.clone().into();
        } else if *folder == crate::folders::FolderChoice::Unfiled {
            body["folderId"] = Value::Null;
        } else if old_folder != Some(item.folder.as_str()) {
            body["folderId"] = if item.folder.is_empty() {
                Value::Null
            } else {
                let ids = self
                    .folders
                    .iter()
                    .filter(|(_, name)| **name == item.folder)
                    .map(|(id, _)| id)
                    .collect::<Vec<_>>();
                ensure!(
                    ids.len() == 1,
                    "Choose a unique existing server folder; new or duplicate folder names are not supported yet"
                );
                Value::String(ids[0].clone())
            };
        }
        match item.kind {
            Kind::Login => {
                if !body["login"].is_object() {
                    body["login"] = json!({});
                }
                body["login"]["username"] = encrypt(item.username.as_bytes(), &key)?.into();
                if sensitive {
                    body["login"]["password"] = encrypt(item.secret.as_bytes(), &key)?.into();
                    if let Some(seed) = &item.totp {
                        body["login"]["totp"] = if seed.is_empty() {
                            Value::Null
                        } else {
                            encrypt(seed.as_bytes(), &key)?.into()
                        };
                    }
                }
                if item.uris.is_none()
                    && (!body["login"]["uris"].is_array()
                        || body["login"]["uris"]
                            .as_array()
                            .is_some_and(|a| a.is_empty()))
                {
                    body["login"]["uris"] = json!([{"uri":null,"match":null}]);
                }
                if let Some(rows) = &item.uris {
                    let old = body["login"]["uris"]
                        .as_array()
                        .cloned()
                        .unwrap_or_default();
                    let mut seen = std::collections::HashSet::new();
                    let mut encoded = Vec::with_capacity(rows.len());
                    let added = (rows.is_empty() && !item.uri.is_empty())
                        .then(|| LoginUri::new(item.uri.clone()));
                    for (position, row) in rows.iter().chain(added.iter()).enumerate() {
                        let uri = if position == 0 {
                            item.uri.as_str()
                        } else {
                            row.uri.as_str()
                        };
                        let mut value = if let Some(index) = row.source_index {
                            ensure!(seen.insert(index), "Duplicate source URL row");
                            old.get(index).filter(|v| v.is_object()).cloned().context(
                                "Source URL row is no longer available; sync and reopen the item",
                            )?
                        } else {
                            json!({})
                        };
                        value["uri"] = encrypt(uri.as_bytes(), &key)?.into();
                        value["match"] =
                            row.match_detection.map(Value::from).unwrap_or(Value::Null);
                        value["uriChecksum"] = encrypt(
                            STANDARD.encode(Sha256::digest(uri.as_bytes())).as_bytes(),
                            &key,
                        )?
                        .into();
                        encoded.push(value);
                    }
                    body["login"]["uris"] = encoded.into();
                } else {
                    body["login"]["uris"][0]["uri"] = encrypt(item.uri.as_bytes(), &key)?.into();
                    body["login"]["uris"][0]["uriChecksum"] = encrypt(
                        STANDARD
                            .encode(Sha256::digest(item.uri.as_bytes()))
                            .as_bytes(),
                        &key,
                    )?
                    .into();
                }
            }
            Kind::Ssh if sensitive => {
                if !body["sshKey"].is_object() {
                    body["sshKey"] = json!({});
                }
                body["sshKey"]["privateKey"] = encrypt(item.secret.as_bytes(), &key)?.into();
                body["sshKey"]["publicKey"] = encrypt(
                    crate::agent::public_line(&item.secret, &item.name)?.as_bytes(),
                    &key,
                )?
                .into();
                body["sshKey"]["keyFingerprint"] = encrypt(
                    crate::agent::fingerprint(&crate::agent::public_blob(&item.secret)?).as_bytes(),
                    &key,
                )?
                .into();
            }
            Kind::Card
            | Kind::Identity
            | Kind::BankAccount
            | Kind::Passport
            | Kind::DriversLicense
                if sensitive =>
            {
                if let Some(details) = &item.details {
                    let section = match item.kind {
                        Kind::Card => "card",
                        Kind::BankAccount => "bankAccount",
                        Kind::Passport => "passport",
                        Kind::DriversLicense => "driversLicense",
                        _ => "identity",
                    };
                    if !body[section].is_object() {
                        body[section] = json!({});
                    }
                    for descriptor in details.fields() {
                        let value = details
                            .value(descriptor.key)
                            .context("Structured field is missing")?;
                        body[section][descriptor.key] = if value.is_empty() {
                            Value::Null
                        } else {
                            encrypt(value.as_bytes(), &key)?.into()
                        };
                    }
                }
            }
            _ => {}
        }
        if let Some(fields) = encode_custom_fields(item, &body, &key, sensitive)? {
            body["fields"] = fields;
        }
        if sensitive
            && let Some(raw) = existing.filter(|raw| raw["id"].as_str() == Some(item.id.as_str()))
        {
            self.update_password_history(item, raw, &mut body, &key, chrono::Utc::now())?;
        }
        Ok(body)
    }

    fn update_password_history(
        &self,
        item: &Item,
        raw: &Value,
        body: &mut Value,
        key: &[u8],
        at: chrono::DateTime<chrono::Utc>,
    ) -> Result<()> {
        let mut old = self
            .data
            .items
            .iter()
            .find(|old| old.id == item.id)
            .context("History source no longer exists")?
            .clone();
        old.custom_fields = if item.custom_fields.is_some() {
            Some(decode_custom_fields(raw, key, true)?)
        } else {
            None
        };
        if old.kind == Kind::Login {
            old.secret = field(&raw["login"], "password", key)?;
        }
        let changes = crate::password_history::changed_values(&old, item);
        if changes.is_empty() {
            if let Some(rows) = raw["passwordHistory"].as_array() {
                if rows.is_empty() {
                    body["passwordHistory"] = Value::Null;
                } else if rows.len() > 5 {
                    body["passwordHistory"] =
                        rows.iter().take(5).cloned().collect::<Vec<_>>().into();
                }
            }
            return Ok(());
        }
        drop(decode_password_history(raw, key)?);
        let date = at.to_rfc3339_opts(chrono::SecondsFormat::Millis, true);
        let mut history = Vec::new();
        for password in changes.iter().take(5) {
            history.push(json!({"password":encrypt(password.as_bytes(),key)?,"lastUsedDate":date}));
        }
        if let Some(rows) = raw["passwordHistory"].as_array() {
            history.extend(rows.iter().take(5 - history.len()).cloned());
        }
        body["passwordHistory"] = history.into();
        if crate::password_history::login_password_changed(&old, item) {
            body["login"]["passwordRevisionDate"] = date.into();
        }
        Ok(())
    }
}

fn decode_password_history(
    cipher: &Value,
    key: &[u8],
) -> Result<Vec<crate::password_history::Entry>> {
    if cipher["passwordHistory"].is_null() {
        return Ok(Vec::new());
    }
    cipher["passwordHistory"]
        .as_array()
        .context("Invalid password history")?
        .iter()
        .map(|row| {
            ensure!(row.is_object(), "Invalid password history row");
            crate::password_history::Entry::new(
                Zeroizing::new(field(row, "password", key)?),
                &row["lastUsedDate"],
            )
        })
        .collect()
}

fn fido2_username(cipher: &Value, key: &[u8]) -> Result<String> {
    let credentials = &cipher["login"]["fido2Credentials"];
    if credentials.is_null() {
        return Ok(String::new());
    }
    let credentials = credentials
        .as_array()
        .context("Invalid search passkey metadata")?;
    let Some(first) = credentials.first() else {
        return Ok(String::new());
    };
    ensure!(first.is_object(), "Invalid search passkey metadata row");
    field(first, "userName", key).context("Cannot decrypt search passkey username")
}

fn decode_custom_fields(
    cipher: &Value,
    key: &[u8],
    sensitive: bool,
) -> Result<Vec<crate::custom_fields::Field>> {
    use crate::custom_fields::{Field, FieldType};
    if cipher["fields"].is_null() {
        return Ok(Vec::new());
    }
    cipher["fields"]
        .as_array()
        .context("Invalid custom fields; sync and reopen the item")?
        .iter()
        .enumerate()
        .map(|(index, row)| {
            let kind = FieldType::from_wire(row["type"].as_i64());
            if kind == FieldType::Unsupported {
                return Ok(Field {
                    kind,
                    name: String::new(),
                    value: None,
                    linked_id: None,
                    source_index: Some(index),
                });
            }
            let name = field(row, "name", key).context("Cannot decrypt custom field name")?;
            let value = if kind == FieldType::Hidden && !sensitive || row["value"].is_null() {
                None
            } else {
                Some(field(row, "value", key).context("Cannot decrypt custom field value")?)
            };
            Ok(Field {
                kind,
                name,
                value,
                linked_id: row["linkedId"].as_i64(),
                source_index: Some(index),
            })
        })
        .collect()
}

fn encode_custom_fields(
    item: &Item,
    raw: &Value,
    key: &[u8],
    sensitive: bool,
) -> Result<Option<Value>> {
    use crate::custom_fields::FieldType;
    let Some(fields) = &item.custom_fields else {
        return Ok(None);
    };
    crate::custom_fields::validate(fields)?;
    let old = decode_custom_fields(raw, key, sensitive)?;
    let mut seen = std::collections::HashSet::new();
    let mut encoded = Vec::with_capacity(fields.len());
    for field in fields {
        let mut record = json!({});
        if let Some(index) = field.source_index {
            ensure!(seen.insert(index), "Duplicate source custom field");
            let original = old
                .get(index)
                .context("Source custom field is no longer available; sync and reopen the item")?;
            ensure!(
                field.kind == original.kind,
                "Existing custom field type cannot be changed"
            );
            record = raw["fields"][index].clone();
            if field == original {
                encoded.push(record);
                continue;
            }
            ensure!(
                original.editable(sensitive),
                "This custom field must be kept unchanged"
            );
            if field.name != original.name {
                ensure!(!field.name.is_empty(), "Field label is required");
            }
            if field.kind == FieldType::Linked && field.linked_id != original.linked_id {
                ensure!(
                    crate::custom_fields::linked_label(item.kind, field.linked_id).is_some(),
                    "Choose a linked field for this item type"
                );
            }
        } else {
            ensure!(
                field.kind != FieldType::Hidden || sensitive,
                "The server does not permit adding Hidden fields"
            );
            ensure!(
                field.kind != FieldType::Linked
                    || crate::custom_fields::linked_label(item.kind, field.linked_id).is_some(),
                "Choose a linked field for this item type"
            );
        }
        record["type"] = field
            .kind
            .wire()
            .context("Unsupported custom field type")?
            .into();
        record["name"] = if field.name.is_empty() {
            Value::Null
        } else {
            encrypt(field.name.as_bytes(), key)?.into()
        };
        record["value"] = match field.value.as_deref() {
            Some(value) if !value.is_empty() => encrypt(value.as_bytes(), key)?.into(),
            _ => Value::Null,
        };
        record["linkedId"] = field.linked_id.map(Value::from).unwrap_or(Value::Null);
        encoded.push(record);
    }
    for (index, field) in old.iter().enumerate() {
        ensure!(
            field.editable(sensitive) || seen.contains(&index),
            "Unsupported or restricted custom field must be kept unchanged"
        );
    }
    Ok(Some(encoded.into()))
}

fn validate_custom_revision(item: &Item, raw: &Value) -> Result<()> {
    if item.custom_fields.is_some() {
        ensure!(
            item.custom_fields_revision.as_deref() == Some(custom_revision(raw)?.as_str()),
            "The item changed since its custom fields were loaded; sync and reopen the item"
        );
    }
    Ok(())
}

fn custom_revision(raw: &Value) -> Result<String> {
    Ok(STANDARD.encode(Sha256::digest(serde_json::to_vec(&json!([
        raw["revisionDate"],
        raw["fields"]
    ]))?)))
}

fn validate_uri_revision(item: &Item, raw: &Value) -> Result<()> {
    if item.kind == Kind::Login && item.uris.is_some() {
        ensure!(
            item.uri_revision.as_deref() == raw["revisionDate"].as_str(),
            "The Login changed since its URLs were loaded; sync and reopen the item"
        );
    }
    Ok(())
}

fn decode_uris(cipher: &Value, key: &[u8]) -> Result<Vec<LoginUri>> {
    if cipher["login"]["uris"].is_null() {
        return Ok(Vec::new());
    }
    cipher["login"]["uris"]
        .as_array()
        .context("Invalid Login URL list")?
        .iter()
        .enumerate()
        .map(|(index, value)| {
            ensure!(value.is_object(), "Invalid Login URL row");
            let mode = &value["match"];
            ensure!(
                mode.is_null() || mode.as_i64().is_some(),
                "Unsupported URL match setting"
            );
            Ok(LoginUri {
                uri: field(value, "uri", key)?,
                match_detection: mode.as_i64(),
                source_index: Some(index),
            })
        })
        .collect()
}

pub(crate) fn reencrypt_fields(value: &mut Value, old_key: &[u8], new_key: &[u8]) -> Result<()> {
    match value {
        Value::String(text)
            if text.as_bytes().first().is_some_and(u8::is_ascii_digit)
                && text.as_bytes().get(1) == Some(&b'.') =>
        {
            let plain = decrypt(text, old_key).context("Cannot reencrypt a cipher field")?;
            *text = encrypt(&plain, new_key)?;
        }
        Value::Array(values) => {
            for value in values {
                reencrypt_fields(value, old_key, new_key)?;
            }
        }
        Value::Object(values) => {
            for (name, value) in values {
                // An attachment's display size, such as "2.00 KB", looks like an encrypted value.
                if name != "sizeName" {
                    reencrypt_fields(value, old_key, new_key)?;
                }
            }
        }
        _ => {}
    }
    Ok(())
}

pub fn self_check() -> Result<()> {
    let key = derive(
        "test-password",
        "user@example.test",
        &json!({"kdf":0,"kdfIterations":5000}),
    )?;
    let hex = key.iter().map(|b| format!("{b:02x}")).collect::<String>();
    ensure!(
        hex == "b9614da8ca128ae1242a2b8cfc4d46f2b636fdd6569b644291e9b808d370535a",
        "PBKDF2 differs from independent Node vector"
    );
    let mut hash = [0; 32];
    pbkdf2::derive(
        pbkdf2::PBKDF2_HMAC_SHA256,
        NonZeroU32::new(1).context("Hash iterations")?,
        b"test-password",
        &*key,
        &mut hash,
    );
    ensure!(
        STANDARD.encode(hash) == "XYkHlXqZZl0YNdSw3YXlldORO8NKvziwbQGBoiw4OOM=",
        "Authentication hash mismatch"
    );
    let key = stretch(&*key);
    let vector = "2.BwcHBwcHBwcHBwcHBwcHBw==|CPjfkBFUJsSSJwnxuNTlQ3hOxzcvSszghmGj9QYSorE=|L/99ncGsXskQU5SpTEIHrfEvWR4bneNW7UCHoFpmMbA=";
    ensure!(
        &*decrypt(vector, &key)? == b"native server compatibility",
        "AES-CBC/HMAC differs from independent Node vector"
    );
    for plain in [
        b"".as_slice(),
        b"0123456789abcdef",
        b"secret with Unicode: \xe0\xb9\x84\xe0\xb8\x97\xe0\xb8\xa2",
    ] {
        ensure!(
            *decrypt(&encrypt(plain, &key)?, &key)? == plain,
            "Cipher roundtrip failed"
        );
    }
    ensure!(
        decrypt(&vector.replace("CPjf", "DPjf"), &key).is_err(),
        "Tampered ciphertext accepted"
    );
    ensure!(decrypt(vector, &[0; 64]).is_err(), "Wrong key accepted");
    ensure!(
        Endpoints::new("https://vault.example.test/sub/")?.api
            == "https://vault.example.test/sub/api",
        "Self-hosted prefix lost"
    );
    for url in [
        "http://vault.example.test",
        "https://user:password@example.test",
        "https://example.test/?token=x",
        "file:///vault",
    ] {
        ensure!(Endpoints::new(url).is_err(), "Unsafe URL accepted");
    }
    ensure!(
        Endpoints::new("Bitwarden EU")?.identity == "https://identity.bitwarden.eu",
        "Wrong EU identity endpoint"
    );
    ensure!(
        derive(
            "test",
            "user",
            &json!({"kdf":1,"kdfIterations":100,"kdfMemory":999999,"kdfParallelism":1})
        )
        .is_err(),
        "Unbounded server KDF accepted"
    );
    let mut session = Session {
        email: "owner@example.test".into(),
        client: Client::builder().build()?,
        endpoints: Endpoints::new("Bitwarden US")?,
        access: Zeroizing::new(String::new()),
        refresh: Zeroizing::new(String::new()),
        expires: Instant::now(),
        key,
        modern: None,
        organization_keys: None,
        organization_context: Default::default(),
        organization_directory: None,
        send_inventory: None,
        raw: HashMap::new(),
        folders: HashMap::new(),
        premium: false,
        export_policy: Default::default(),
        last_sync: None,
        pending_events: None,
        data: Contents::default(),
        skipped: 0,
        cache: None,
        cache_base: None,
        subject: None,
        sharing_context: None,
        cached_unlock: false,
        remembered_device: None,
        verified_item: None,
        pin_forbidden: None,
        opened_at: now_millis(),
        push: Default::default(),
        search_cache: Default::default(),
    };
    let enc = |s: &str| encrypt(s.as_bytes(), &session.key);
    let item_key = [42; 64];
    let fixture = json!({"folders":[{"id":"folder1","name":enc("Work")?}],"ciphers":[{"id":"item1","type":1,"name":encrypt(b"Account",&item_key)?,"key":encrypt(&item_key,&session.key)?,"folderId":"folder1","login":{"username":encrypt(b"user",&item_key)?,"password":encrypt(b"secret",&item_key)?,"uris":[{"uri":encrypt(b"https://example.test",&item_key)?}]},"fields":[{"name":"preserve this unknown field"}]},{"id":"org1","organizationId":"org","type":1}]});
    session.apply_sync(&fixture)?;
    ensure!(
        session.permits_unprompted_access("item1"),
        "Unprotected item was blocked"
    );
    ensure!(
        !session.permits_unprompted_access("missing"),
        "Unknown item must be blocked"
    );
    for reprompt in [json!(1), json!(99), json!("unknown")] {
        session
            .raw
            .get_mut("item1")
            .context("Missing fixture item")?["reprompt"] = reprompt;
        ensure!(
            !session.permits_unprompted_access("item1"),
            "Protected item bypassed verification"
        );
    }
    session
        .raw
        .get_mut("item1")
        .context("Missing fixture item")?["reprompt"] = json!(0);
    session
        .raw
        .get_mut("item1")
        .context("Missing fixture item")?["viewPassword"] = json!(false);
    ensure!(
        !session.permits_unprompted_access("item1"),
        "Hidden password was accessible"
    );
    session
        .raw
        .get_mut("item1")
        .context("Missing fixture item")?["viewPassword"] = json!(true);
    session
        .raw
        .get_mut("item1")
        .context("Missing fixture item")?["edit"] = json!(false);
    ensure!(
        !session.permits_edit("item1"),
        "Read-only item was editable"
    );
    ensure!(
        session.data.items.len() == 2
            && session.skipped == 0
            && session.data.items[1].decryption_failure
            && session.item_access("org1") == ItemAccess::Denied
            && session.data.items[0].secret == "secret"
            && session.data.items[0].folder == "Work",
        "Per-item key/folder sync failed"
    );
    ensure!(
        session.raw["item1"]["fields"] == fixture["ciphers"][0]["fields"],
        "Unknown fields lost"
    );
    let mut corrupt = fixture.clone();
    corrupt["ciphers"][0]["name"] = "2.invalid".into();
    let mut healthy = fixture["ciphers"][0].clone();
    healthy["id"] = "healthy".into();
    corrupt["ciphers"]
        .as_array_mut()
        .context("Missing ciphers")?
        .push(healthy);
    session.apply_sync(&corrupt)?;
    ensure!(
        session.data.items.len() == 3
            && session.data.items[0].decryption_failure
            && session.data.items[0].name == "[error: cannot decrypt]"
            && session.data.items[0].secret.is_empty()
            && session.data.items[0].totp.is_none()
            && session.raw["item1"] == corrupt["ciphers"][0]
            && session.data.items[2].secret == "secret"
            && session.item_access("item1") == ItemAccess::Denied
            && !session.permits_unprompted_access("item1")
            && !session.permits_edit("item1"),
        "Per-cipher failure exposed stale secrets or blocked a healthy cipher"
    );
    session.apply_sync(&fixture)?;
    ensure!(
        !session.data.items[0].decryption_failure && session.data.items[0].secret == "secret",
        "A repaired cipher did not recover"
    );
    println!(
        "PASS: native server KDF/auth vectors, authenticated ciphers, endpoints, item keys, folder sync and isolated cipher failures"
    );
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fixture() -> (Session, Value) {
        let settings = json!({"kdf":0,"kdfIterations":5000});
        let master = derive("test-password", "owner@example.test", &settings).unwrap();
        let key = Zeroizing::new(vec![7; 64]);
        let encrypted = |s: &str| encrypt(s.as_bytes(), &key).unwrap();
        let sync = json!({"profile":{"id":"00000000-0000-4000-8000-000000000001","email":"owner@example.test","organizations":[]},"policies":[],"collections":[],"folders":[],"ciphers":[
            {"id":"one","type":1,"reprompt":1,"edit":true,"viewPassword":true,"name":encrypted("Account"),"login":{"username":encrypted("user"),"password":encrypted("secret"),"uris":[{"uri":encrypted("https://example.test")}]}},
            {"id":"two","type":1,"reprompt":1,"name":encrypted("Second"),"login":{"password":encrypted("second-secret")}}
        ]});
        let endpoints = Endpoints::new("Bitwarden US").unwrap();
        let cache = crate::server_cache::Cache::new(
            crate::server_cache::Header::new(&endpoints, "owner@example.test", settings),
            &master,
        );
        let mut session = Session {
            email: "owner@example.test".into(),
            client: Session::client().unwrap(),
            endpoints,
            access: Zeroizing::new("synthetic-access".into()),
            refresh: Zeroizing::new("synthetic-refresh".into()),
            expires: Instant::now(),
            key,
            modern: None,
            organization_keys: None,
            organization_context: Default::default(),
            organization_directory: None,
            send_inventory: None,
            raw: HashMap::new(),
            folders: HashMap::new(),
            premium: false,
            export_policy: Default::default(),
            last_sync: None,
            pending_events: None,
            data: Contents::default(),
            skipped: 0,
            cache: Some(cache),
            cache_base: None,
            subject: None,
            sharing_context: None,
            cached_unlock: false,
            remembered_device: None,
            verified_item: None,
            pin_forbidden: None,
            opened_at: now_millis(),
            push: Default::default(),
            search_cache: Default::default(),
        };
        session.apply_sync(&sync).unwrap();
        (session, sync)
    }

    #[test]
    fn master_password_reprompt_grants_only_the_selected_item() {
        let (mut session, _) = fixture();
        assert_eq!(session.item_access("one"), ItemAccess::PasswordRequired);
        assert!(session.verify_item("one", "wrong").is_err());
        assert!(session.display_contents().items[0].secret.is_empty());
        assert!(
            session.display_contents().items[0]
                .uri_rows()
                .iter()
                .all(|row| row.uri.is_empty())
        );
        session.verify_item("one", "test-password").unwrap();
        assert_eq!(session.item_access("one"), ItemAccess::Allowed);
        assert_eq!(session.display_contents().items[0].secret, "secret");
        assert_eq!(
            session.display_contents().items[0].uri_rows()[0].uri,
            "https://example.test"
        );
        assert_eq!(session.item_access("two"), ItemAccess::PasswordRequired);
        session.select_item(Some("two"));
        assert_eq!(session.item_access("one"), ItemAccess::PasswordRequired);
        assert!(
            session.display_contents().items[0]
                .uri_rows()
                .iter()
                .all(|row| row.uri.is_empty())
        );
        session.raw.get_mut("one").unwrap()["reprompt"] = 0.into();
        assert_eq!(session.item_access("one"), ItemAccess::Allowed);
    }

    #[test]
    fn verification_does_not_override_hidden_password_or_unknown_reprompt() {
        let (mut session, _) = fixture();
        session.raw.get_mut("one").unwrap()["viewPassword"] = false.into();
        session.verify_item("one", "test-password").unwrap();
        assert!(!session.permits_sensitive_access("one"));
        let data = session.display_contents();
        assert_eq!(data.items[0].username, "user");
        assert!(data.items[0].secret.is_empty());
        for value in [json!(99), json!("unknown"), json!(false)] {
            session.raw.get_mut("one").unwrap()["reprompt"] = value;
            assert_eq!(session.item_access("one"), ItemAccess::Denied);
            assert!(session.verify_item("one", "test-password").is_err());
        }
    }

    #[test]
    fn read_only_items_reject_edit_and_trash_before_any_request() {
        let (mut session, _) = fixture();
        session.raw.get_mut("one").unwrap()["edit"] = false.into();
        session.verify_item("one", "test-password").unwrap();
        for trash in [false, true] {
            let mut item = session.data.items[0].clone();
            item.name = "Changed".into();
            item.trash = trash;
            assert!(
                session
                    .prepare_save(&item)
                    .unwrap_err()
                    .to_string()
                    .contains("read only")
            );
        }
    }

    #[test]
    fn partial_edit_preserves_hidden_ciphertext_and_rejects_secret_changes() {
        let (mut session, _) = fixture();
        session.raw.get_mut("one").unwrap()["viewPassword"] = false.into();
        session.raw.get_mut("one").unwrap()["fields"] = json!([{"unknown":"preserve"}]);
        session.verify_item("one", "test-password").unwrap();
        let mut item = session.display_contents().items[0].clone();
        item.username = "updated".into();
        let (_, _, body) = session.prepare_save(&item).unwrap();
        assert_eq!(
            body["login"]["password"],
            session.raw["one"]["login"]["password"]
        );
        assert_eq!(body["fields"], session.raw["one"]["fields"]);
        assert_eq!(
            &*decrypt(body["login"]["username"].as_str().unwrap(), &session.key).unwrap(),
            b"updated"
        );
        item.secret = "must not be written".into();
        assert!(session.prepare_save(&item).is_err());
    }

    #[test]
    fn sync_and_cached_restore_do_not_retain_item_verification() {
        let (mut session, mut sync) = fixture();
        let directory = std::env::temp_dir().join(format!(
            "harbor-reprompt-{}",
            crate::vault::random_id().replace(['/', '+', '='], "")
        ));
        std::fs::create_dir(&directory).unwrap();
        let base = directory.join("harbor.vault");
        let private = crate::agent::generate();
        for (id, reprompt, view_password) in [
            ("ssh-allowed", 0, true),
            ("ssh-reprompt", 1, true),
            ("ssh-hidden", 0, false),
        ] {
            sync["ciphers"].as_array_mut().unwrap().push(json!({
                "id":id,"type":5,"reprompt":reprompt,"viewPassword":view_password,
                "name":encrypt(id.as_bytes(), &session.key).unwrap(),
                "sshKey":{"privateKey":encrypt(private.as_bytes(), &session.key).unwrap()}
            }));
        }
        session.apply_sync(&sync).unwrap();
        session.verify_item("one", "test-password").unwrap();
        session.enable_cache(&base).unwrap();
        let restored =
            Session::unlock_saved(&base, "Bitwarden US", "owner@example.test", "test-password")
                .unwrap();
        assert_eq!(restored.item_access("one"), ItemAccess::PasswordRequired);
        session.apply_sync(&sync).unwrap();
        assert_eq!(session.item_access("one"), ItemAccess::PasswordRequired);
        let mut desktop = crate::desktop::DesktopVault::new(base).unwrap();
        desktop
            .unlock_saved("Bitwarden US", "owner@example.test", "test-password")
            .unwrap();
        desktop
            .verify_item("ssh-reprompt", "test-password")
            .unwrap();
        let exported = desktop.agent_contents().unwrap();
        assert_eq!(exported.items.len(), 1);
        assert_eq!(exported.items[0].id, "ssh-allowed");
        drop(desktop);
        std::fs::remove_dir_all(directory).unwrap();
    }

    fn structured_fixture(kind: Kind) -> Session {
        let (mut session, mut sync) = fixture();
        let item_key = vec![9; 64];
        let section = if kind == Kind::Card {
            "card"
        } else {
            "identity"
        };
        let mut cipher = json!({"id":"structured","type":if kind==Kind::Card {3}else{4},"name":encrypt(b"Structured",&item_key).unwrap(),"key":encrypt(&item_key,&session.key).unwrap(),"edit":true,"viewPassword":true});
        cipher[section] = json!({"unknownFutureField":"preserve-this-opaque-value"});
        let details = Details::new(kind).unwrap();
        for descriptor in details.fields() {
            cipher[section][descriptor.key] = encrypt(
                format!("{}: value\nnext line", descriptor.key).as_bytes(),
                &item_key,
            )
            .unwrap()
            .into();
        }
        sync["ciphers"].as_array_mut().unwrap().push(cipher);
        session.apply_sync(&sync).unwrap();
        session
    }

    #[test]
    fn card_and_identity_save_encrypt_fields_and_preserve_unknown_payload() {
        for kind in [Kind::Card, Kind::Identity] {
            let mut session = structured_fixture(kind);
            let mut item = session
                .data
                .items
                .iter()
                .find(|item| item.id == "structured")
                .unwrap()
                .clone();
            let section = if kind == Kind::Card {
                "card"
            } else {
                "identity"
            };
            let key = session.item_key(&session.raw["structured"]).unwrap();
            let fields = item.details.as_ref().unwrap().fields();
            item.details
                .as_mut()
                .unwrap()
                .set(fields[0].key, "Changed\nชื่อ".into())
                .unwrap();
            let (_, _, body) = session.prepare_save(&item).unwrap();
            assert_eq!(
                body[section]["unknownFutureField"],
                session.raw["structured"][section]["unknownFutureField"]
            );
            assert_eq!(body["key"], session.raw["structured"]["key"]);
            for descriptor in fields {
                assert_eq!(
                    &*decrypt(body[section][descriptor.key].as_str().unwrap(), &key).unwrap(),
                    item.details
                        .as_ref()
                        .unwrap()
                        .value(descriptor.key)
                        .unwrap()
                        .as_bytes()
                );
            }
            let mut new = Item::new(kind);
            new.name = "New item".into();
            let (method, path, body) = session.prepare_save(&new).unwrap();
            assert_eq!(method, Method::POST);
            assert_eq!(path, "/ciphers");
            assert_eq!(body["type"], if kind == Kind::Card { 3 } else { 4 });
            assert!(body[section][fields[0].key].is_null());
            let legacy = session
                .data
                .items
                .iter_mut()
                .find(|item| item.id == "structured")
                .unwrap();
            legacy.details = None;
            legacy.secret = format!("{section}: opaque legacy text\nkeep exactly");
            let mut edit = legacy.clone();
            edit.name = "Legacy metadata edit".into();
            let (_, _, body) = session.prepare_save(&edit).unwrap();
            assert_eq!(body[section], session.raw["structured"][section]);
        }
    }

    #[test]
    fn hidden_structured_details_stay_redacted_and_partial_edits_preserve_ciphertext() {
        for kind in [Kind::Card, Kind::Identity] {
            let mut session = structured_fixture(kind);
            let section = if kind == Kind::Card {
                "card"
            } else {
                "identity"
            };
            session.raw.get_mut("structured").unwrap()["reprompt"] = 1.into();
            assert!(
                session
                    .display_contents()
                    .items
                    .iter()
                    .find(|item| item.id == "structured")
                    .unwrap()
                    .details
                    .is_none()
            );
            session.verify_item("structured", "test-password").unwrap();
            session.raw.get_mut("structured").unwrap()["viewPassword"] = false.into();
            let mut item = session
                .display_contents()
                .items
                .iter()
                .find(|item| item.id == "structured")
                .unwrap()
                .clone();
            assert!(item.details.is_none());
            item.name = "Metadata only".into();
            let (_, _, body) = session.prepare_save(&item).unwrap();
            assert_eq!(body[section], session.raw["structured"][section]);
            item.details = Details::new(kind);
            assert!(session.prepare_save(&item).is_err());
        }
    }
}
