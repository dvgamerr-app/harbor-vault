use anyhow::{Context, Result, bail, ensure};
use base64::{Engine, engine::general_purpose::STANDARD};
use rand::{RngCore, rngs::OsRng};
use ring::{aead, pbkdf2};
use serde::{Deserialize, Serialize};
use std::{
    fs::{self},
    num::NonZeroU32,
    path::{Path, PathBuf},
};
use zeroize::{Zeroize, ZeroizeOnDrop, Zeroizing};

const ITERATIONS: u32 = 600_000;
const MAX_VAULT_BYTES: u64 = 32 * 1024 * 1024;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Kind {
    #[default]
    Login,
    Note,
    Card,
    Identity,
    BankAccount,
    DriversLicense,
    Passport,
    Ssh,
    Passkey,
}
impl Kind {
    pub const ALL: [Self; 9] = [
        Self::Login,
        Self::Note,
        Self::Card,
        Self::Identity,
        Self::BankAccount,
        Self::DriversLicense,
        Self::Passport,
        Self::Ssh,
        Self::Passkey,
    ];
    /// Types offered in navigation and creation, matching the Bitwarden clients.
    pub const OFFERED: [Self; 5] = [
        Self::Login,
        Self::Card,
        Self::Identity,
        Self::Note,
        Self::Ssh,
    ];
    pub fn label(self) -> &'static str {
        match self {
            Self::Login => "Login",
            Self::Note => "Secure note",
            Self::Card => "Card",
            Self::Identity => "Identity",
            Self::BankAccount => "Bank account",
            Self::DriversLicense => "License",
            Self::Passport => "Passport",
            Self::Ssh => "SSH key",
            Self::Passkey => "Passkey",
        }
    }
    pub fn icon(self) -> &'static str {
        match self {
            Self::Login => "L",
            Self::Note => "N",
            Self::Card => "C",
            Self::Identity => "I",
            Self::BankAccount => "B",
            Self::DriversLicense => "ID",
            Self::Passport => "PP",
            Self::Ssh => ">_",
            Self::Passkey => "P",
        }
    }
}
#[derive(Clone, Default, PartialEq, Eq, Serialize, Deserialize, Zeroize, ZeroizeOnDrop)]
pub struct LoginUri {
    pub uri: String,
    pub match_detection: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[zeroize(skip)]
    pub(crate) source_index: Option<usize>,
}
impl LoginUri {
    pub fn new(uri: String) -> Self {
        Self {
            uri,
            ..Default::default()
        }
    }
}

#[derive(Clone, Default, PartialEq, Eq, Serialize, Deserialize, Zeroize, ZeroizeOnDrop)]
pub struct Item {
    pub id: String,
    #[zeroize(skip)]
    pub kind: Kind,
    pub name: String,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    #[zeroize(skip)]
    pub decryption_failure: bool,
    pub username: String,
    pub secret: String,
    // None preserves unloaded server ciphertext; Some("") explicitly clears it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub totp: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub details: Option<crate::structured::Details>,
    // None keeps unloaded server ciphertext; Some(empty) explicitly removes all fields.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub custom_fields: Option<Vec<crate::custom_fields::Field>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) custom_fields_revision: Option<String>,
    pub uri: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub uris: Option<Vec<LoginUri>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) uri_revision: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) transfer_metadata: Option<String>,
    pub notes: String,
    pub folder: String,
    #[zeroize(skip)]
    pub favorite: bool,
    #[zeroize(skip)]
    pub trash: bool,
    #[serde(default)]
    #[zeroize(skip)]
    pub archived: bool,
    pub credential_id: String,
    pub user_handle: String,
    #[zeroize(skip)]
    pub counter: u32,
}
impl Item {
    /// Keeps opaque credentials out of consumers that only need typed fields.
    pub fn without_transfer_metadata(&self) -> Self {
        let mut item = self.clone();
        item.transfer_metadata.zeroize();
        item.transfer_metadata = None;
        item
    }

    /// Basic search uses the raw bank-name subtitle; the table uses its localized type/suffix.
    pub fn search_subtitle(&self) -> Result<String> {
        if self.kind == Kind::BankAccount {
            return match &self.details {
                Some(crate::structured::Details::BankAccount(bank)) => Ok(bank.bank_name.clone()),
                None => Ok(String::new()),
                _ => anyhow::bail!("Bank account details do not match the item type"),
            };
        }
        self.table_subtitle()
    }

    pub fn table_subtitle(&self) -> Result<String> {
        if self.decryption_failure {
            return Ok(String::new());
        }
        Ok(match self.kind {
            Kind::Login => crate::vault_transfer::login_subtitle(self)?,
            Kind::Passkey => self.username.clone(),
            Kind::Card
            | Kind::Identity
            | Kind::BankAccount
            | Kind::DriversLicense
            | Kind::Passport => self
                .details
                .as_ref()
                .map(crate::structured::Details::table_subtitle)
                .unwrap_or_default(),
            Kind::Ssh => crate::agent::fingerprint(&crate::agent::public_blob(&self.secret)?),
            Kind::Note => String::new(),
        })
    }
    pub fn uri_rows(&self) -> Vec<LoginUri> {
        self.uris
            .clone()
            .filter(|rows| !rows.is_empty())
            .unwrap_or_else(|| vec![LoginUri::new(self.uri.clone())])
    }
    pub fn set_uris(&mut self, rows: Vec<LoginUri>) {
        self.uri = rows.first().map(|row| row.uri.clone()).unwrap_or_default();
        self.uris = Some(rows);
    }
    pub fn update_primary_uri(&mut self) {
        if let Some(rows) = &mut self.uris {
            if let Some(first) = rows.first_mut() {
                first.uri.clone_from(&self.uri);
            } else if !self.uri.is_empty() {
                rows.push(LoginUri::new(self.uri.clone()));
            }
        }
    }
    pub fn website_uri(&self) -> Option<&str> {
        let usable = |uri: &str| !uri.trim().to_lowercase().starts_with("desktopapp://");
        if let Some(rows) = &self.uris {
            rows.iter()
                .find(|row| usable(&row.uri))
                .map(|row| row.uri.as_str())
        } else {
            usable(&self.uri).then_some(self.uri.as_str())
        }
    }
    pub fn new(kind: Kind) -> Self {
        {
            let mut item = Self::default();
            item.id = random_id();
            item.kind = kind;
            item.details = crate::structured::Details::new(kind);
            item
        }
    }
}
#[derive(Default, Clone, Serialize, Deserialize, Zeroize, ZeroizeOnDrop)]
pub struct Contents {
    pub items: Vec<Item>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub folders: Vec<String>,
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Envelope {
    version: u32,
    iterations: u32,
    salt: String,
    nonce: String,
    ciphertext: String,
}
pub struct Unlocked {
    pub data: Contents,
    pub key: Zeroizing<[u8; 32]>,
    salt: [u8; 16],
}
impl Unlocked {
    /// A name for this vault that stays the same for its lifetime and reveals nothing secret.
    pub(crate) fn tag(&self) -> String {
        self.salt[..4]
            .iter()
            .map(|byte| format!("{byte:02x}"))
            .collect()
    }
}
pub fn ephemeral(data: Contents) -> Unlocked {
    Unlocked {
        data,
        key: Zeroizing::new([0; 32]),
        salt: [0; 16],
    }
}
pub fn random_id() -> String {
    let mut b = [0; 16];
    OsRng.fill_bytes(&mut b);
    STANDARD.encode(b)
}
fn derive(password: &str, salt: &[u8; 16]) -> Zeroizing<[u8; 32]> {
    let mut key = Zeroizing::new([0; 32]);
    pbkdf2::derive(
        pbkdf2::PBKDF2_HMAC_SHA256,
        NonZeroU32::new(ITERATIONS).expect("KDF iterations are nonzero"),
        salt,
        password.as_bytes(),
        &mut *key,
    );
    key
}
fn cipher(key: &[u8; 32]) -> Result<aead::LessSafeKey> {
    Ok(aead::LessSafeKey::new(
        aead::UnboundKey::new(&aead::AES_256_GCM, key)
            .map_err(|_| anyhow::anyhow!("Cannot initialize vault encryption"))?,
    ))
}
pub fn create(password: &str) -> Result<Unlocked> {
    ensure!(
        password.chars().count() >= 12,
        "Use at least 12 characters for your master password"
    );
    let mut salt = [0; 16];
    OsRng.fill_bytes(&mut salt);
    Ok(Unlocked {
        data: Contents::default(),
        key: derive(password, &salt),
        salt,
    })
}
/// Verifies against this unlocked session, without trusting a replacement disk file.
pub fn verify_password(vault: &Unlocked, password: &str) -> Result<()> {
    pbkdf2::verify(
        pbkdf2::PBKDF2_HMAC_SHA256,
        NonZeroU32::new(ITERATIONS).expect("KDF iterations are nonzero"),
        &vault.salt,
        password.as_bytes(),
        vault.key.as_ref(),
    )
    .map_err(|_| anyhow::anyhow!("Master password is incorrect"))
}

pub fn encode(vault: &Unlocked) -> Result<Vec<u8>> {
    let version = if vault
        .data
        .items
        .iter()
        .any(|item| item.transfer_metadata.is_some())
    {
        4
    } else if vault
        .data
        .items
        .iter()
        .any(|item| item.custom_fields.is_some())
    {
        3
    } else if vault.data.items.iter().any(|item| item.uris.is_some()) {
        2
    } else {
        1
    };
    let mut nonce = [0; 12];
    OsRng.fill_bytes(&mut nonce);
    let mut plaintext = Zeroizing::new(serde_json::to_vec(&vault.data)?);
    cipher(&vault.key)?
        .seal_in_place_append_tag(
            aead::Nonce::assume_unique_for_key(nonce),
            aead::Aad::from(if version == 4 {
                b"harbor-vault-v4"
            } else if version == 3 {
                b"harbor-vault-v3"
            } else if version == 2 {
                b"harbor-vault-v2"
            } else {
                b"harbor-vault-v1"
            }),
            &mut *plaintext,
        )
        .map_err(|_| anyhow::anyhow!("Encryption failed"))?;
    let bytes = serde_json::to_vec(&Envelope {
        version,
        iterations: ITERATIONS,
        salt: STANDARD.encode(vault.salt),
        nonce: STANDARD.encode(nonce),
        ciphertext: STANDARD.encode(&*plaintext),
    })?;
    ensure!(
        bytes.len() as u64 <= MAX_VAULT_BYTES,
        "Vault exceeds the supported size"
    );
    Ok(bytes)
}
pub fn decode(bytes: &[u8], password: &str) -> Result<Unlocked> {
    ensure!(
        bytes.len() as u64 <= MAX_VAULT_BYTES,
        "Vault exceeds the supported size"
    );
    let e: Envelope = serde_json::from_slice(bytes).context("Invalid vault file")?;
    ensure!(
        matches!(e.version, 1..=4) && e.iterations == ITERATIONS,
        "Unsupported vault format or KDF settings"
    );
    let salt: [u8; 16] = STANDARD
        .decode(e.salt)?
        .try_into()
        .map_err(|_| anyhow::anyhow!("Invalid salt"))?;
    let nonce: [u8; 12] = STANDARD
        .decode(e.nonce)?
        .try_into()
        .map_err(|_| anyhow::anyhow!("Invalid nonce"))?;
    let key = derive(password, &salt);
    let mut plaintext = Zeroizing::new(STANDARD.decode(e.ciphertext)?);
    let decrypted = cipher(&key)?
        .open_in_place(
            aead::Nonce::assume_unique_for_key(nonce),
            aead::Aad::from(if e.version == 4 {
                b"harbor-vault-v4"
            } else if e.version == 3 {
                b"harbor-vault-v3"
            } else if e.version == 2 {
                b"harbor-vault-v2"
            } else {
                b"harbor-vault-v1"
            }),
            &mut plaintext,
        )
        .map_err(|_| anyhow::anyhow!("Password is incorrect, or vault data was modified"))?;
    let data: Contents = serde_json::from_slice(decrypted).context("Invalid decrypted vault")?;
    for item in &data.items {
        ensure!(
            e.version == 4 || item.transfer_metadata.is_none(),
            "Transfer metadata requires local vault v4"
        );
        crate::vault_transfer::validate_metadata(item)?;
    }
    Ok(Unlocked { data, key, salt })
}
pub fn load(path: &Path, password: &str) -> Result<Unlocked> {
    ensure!(
        fs::metadata(path)?.len() <= MAX_VAULT_BYTES,
        "Vault exceeds the supported size"
    );
    decode(&fs::read(path)?, password)
}
pub fn save(path: &Path, vault: &Unlocked) -> Result<()> {
    let bytes = encode(vault)?;
    let tmp = path.with_extension("pending");
    crate::atomic_file::replace(&tmp, path, &bytes)
        .context("Vault save failed; the previous vault was kept")
}
/// Each macOS user has their own vault: the application bundle is shared between users.
#[cfg(target_os = "macos")]
pub fn path() -> Result<PathBuf> {
    use std::os::unix::fs::DirBuilderExt;
    let home = PathBuf::from(std::env::var_os("HOME").context("HOME is unavailable")?);
    ensure!(home.is_absolute(), "HOME must be absolute");
    let folder = home.join("Library/Application Support/Harbor Vault");
    fs::DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(&folder)
        .context("Cannot create the vault folder")?;
    Ok(folder.join("harbor.vault"))
}
#[cfg(not(target_os = "macos"))]
pub fn path() -> Result<PathBuf> {
    Ok(std::env::current_exe()?
        .parent()
        .context("No application folder")?
        .join("harbor.vault"))
}
pub fn password(length: usize) -> String {
    use rand::Rng;
    const ALPHABET: &[u8] = b"ABCDEFGHJKLMNPQRSTUVWXYZabcdefghijkmnopqrstuvwxyz23456789!@#$%&*";
    (0..length)
        .map(|_| ALPHABET[OsRng.gen_range(0..ALPHABET.len())] as char)
        .collect()
}
pub fn validate(item: &Item) -> Result<()> {
    crate::vault_transfer::validate_metadata(item)?;
    if let Some(fields) = &item.custom_fields {
        crate::custom_fields::validate(fields)?;
    }
    ensure!(!item.name.trim().is_empty(), "Give this item a name");
    ensure!(
        item.totp.as_ref().is_none_or(|seed| seed.len() <= 16_384),
        "Authenticator key is too large"
    );
    ensure!(
        item.name.len() <= 1024 && item.secret.len() <= 65536 && item.notes.len() <= 65536,
        "Item is too large"
    );
    if let Some(details) = &item.details {
        ensure!(
            details.kind() == item.kind,
            "Structured fields do not match the item type"
        );
        let bytes: usize = details
            .fields()
            .iter()
            .map(|field| details.value(field.key).map_or(0, str::len))
            .sum();
        ensure!(bytes <= 65536, "Structured fields are too large");
    }
    if item.kind == Kind::Passkey {
        bail!("Passkeys must be created by a credential registration request")
    }
    if item.kind == Kind::Ssh {
        crate::agent::public_blob(&item.secret)?;
    }
    Ok(())
}
