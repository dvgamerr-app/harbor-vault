//! Public personal generator configuration, scoped to a portable account.
use crate::{
    account_state::{self, ActiveAccount},
    forwarders,
    generator::{PassphraseOptions, PasswordOptions},
};
use anyhow::{Context, Result, ensure};
use base64::{Engine, engine::general_purpose::STANDARD};
use rand::{RngCore, rngs::OsRng};
use ring::{aead, hmac};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    fs,
    io::{Read, Write},
    path::{Path, PathBuf},
};
use zeroize::Zeroizing;

const MAX_BYTES: usize = 65536;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum PasswordType {
    #[default]
    Password,
    Passphrase,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum GeneratorType {
    #[default]
    Password,
    Username,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum UsernameType {
    #[default]
    Word,
    #[serde(rename = "subaddress")]
    PlusAddress,
    Catchall,
}
impl UsernameType {
    pub fn ui_value(self) -> &'static str {
        match self {
            Self::Word => "word",
            Self::PlusAddress => "plus",
            Self::Catchall => "catchall",
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct UsernameOptions {
    pub kind: UsernameType,
    pub word_capitalize: bool,
    pub word_include_number: bool,
    pub email: String,
    pub domain: String,
    pub catchall_website: bool,
}
impl UsernameOptions {
    fn apply_account_defaults(&mut self, account: &ActiveAccount) {
        let email = match account {
            ActiveAccount::Saved(account) => account.email.as_str(),
            ActiveAccount::Local {} => "",
        };
        if self
            .email
            .trim_matches(crate::search::whitespace)
            .is_empty()
        {
            self.email = email.to_owned();
        }
        if self
            .domain
            .trim_matches(crate::search::whitespace)
            .is_empty()
        {
            static PARSER: std::sync::OnceLock<regex::Regex> = std::sync::OnceLock::new();
            let parser = PARSER.get_or_init(|| {
                regex::Regex::new(r"[^@]+@(?<domain>[^\r\n\x{2028}\x{2029}]+)")
                    .expect("Static source account-domain pattern")
            });
            self.domain = parser
                .captures(email)
                .map(|capture| capture["domain"].to_owned())
                .unwrap_or_default();
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Options {
    pub kind: PasswordType,
    pub password: PasswordOptions,
    pub passphrase: PassphraseOptions,
    #[serde(default)]
    pub selected: GeneratorType,
    #[serde(default)]
    pub username: UsernameOptions,
}
impl Options {
    pub fn validate(&self) -> Result<()> {
        ensure!(
            self.password.effective_length()? == self.password.length,
            "Saved password length is below the required character counts"
        );
        self.passphrase.validate()
    }
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Entry {
    account: ActiveAccount,
    options: Options,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Preferences {
    version: u32,
    accounts: Vec<Entry>,
}

fn read(base: &Path) -> Result<Preferences> {
    let file = match fs::File::open(base.with_extension("generator-settings")) {
        Ok(file) => file,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            return Ok(Preferences {
                version: 2,
                accounts: Vec::new(),
            });
        }
        Err(error) => return Err(error.into()),
    };
    let mut bytes = Vec::new();
    file.take(MAX_BYTES as u64 + 1).read_to_end(&mut bytes)?;
    ensure!(
        bytes.len() <= MAX_BYTES,
        "Generator settings exceed their size limit"
    );
    let mut preferences: Preferences =
        serde_json::from_slice(&bytes).context("Invalid generator settings")?;
    ensure!(
        matches!(preferences.version, 1 | 2),
        "Unsupported generator settings version"
    );
    for (index, entry) in preferences.accounts.iter().enumerate() {
        ensure!(
            account_state::normalize(&entry.account)? == entry.account,
            "Generator account identity is not canonical"
        );
        ensure!(
            !preferences.accounts[..index]
                .iter()
                .any(|other| other.account == entry.account),
            "Duplicate generator account settings"
        );
        entry.options.validate()?;
    }
    preferences.version = 2;
    Ok(preferences)
}

pub fn load(base: &Path, account: &ActiveAccount) -> Result<Options> {
    let account = account_state::normalize(account)?;
    let mut options = read(base)?
        .accounts
        .into_iter()
        .find(|entry| entry.account == account)
        .map_or_else(Options::default, |entry| entry.options);
    options.username.apply_account_defaults(&account);
    Ok(options)
}

pub fn save(base: &Path, account: &ActiveAccount, options: &Options) -> Result<()> {
    options.validate()?;
    let account = account_state::normalize(account)?;
    let mut preferences = read(base).context("Previous generator settings retained")?;
    match preferences
        .accounts
        .iter_mut()
        .find(|entry| entry.account == account)
    {
        Some(entry) => entry.options = options.clone(),
        None => preferences.accounts.push(Entry {
            account,
            options: options.clone(),
        }),
    }
    write(base, &preferences)
}

/// Removes only this account's options on logout; Lock keeps them on disk.
pub fn remove(base: &Path, account: &ActiveAccount) -> Result<()> {
    let account = account_state::normalize(account)?;
    let mut preferences = read(base).context("Previous generator settings retained")?;
    let count = preferences.accounts.len();
    preferences
        .accounts
        .retain(|entry| entry.account != account);
    if preferences.accounts.len() != count {
        write(base, &preferences)?;
    }
    Ok(())
}

fn write(base: &Path, preferences: &Preferences) -> Result<()> {
    let bytes = serde_json::to_vec(preferences)?;
    ensure!(
        bytes.len() <= MAX_BYTES,
        "Generator settings exceed their size limit"
    );
    let pending = base.with_extension("generator-settings.pending");
    let mut options = fs::OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    let mut file = options
        .open(&pending)
        .context("Cannot save generator settings; previous pending file retained")?;
    file.write_all(&bytes)?;
    file.sync_all()?;
    drop(file);
    fs::rename(&pending, base.with_extension("generator-settings"))
        .context("Cannot replace generator settings; previous and pending files retained")
}

const FORWARDER_PURPOSE: &[u8] = b"harbor-generator-forwarders-v1";
const FORWARDER_FRAME: usize = 4096;

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct ForwarderEnvelope {
    version: u32,
    nonce: String,
    ciphertext: String,
}

fn forwarder_path(base: &Path, account: &ActiveAccount) -> Result<PathBuf> {
    let identity = serde_json::to_vec(&account_state::normalize(account)?)?;
    let hash: String = Sha256::digest(identity)
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect();
    Ok(base
        .with_extension("generator-forwarders")
        .join(format!("{hash}.json")))
}

fn forwarder_cipher(master: &[u8], account: &ActiveAccount) -> Result<aead::LessSafeKey> {
    ensure!(
        matches!(master.len(), 32 | 64),
        "Invalid forwarder settings key"
    );
    let identity = serde_json::to_vec(&account_state::normalize(account)?)?;
    let mut context = hmac::Context::with_key(&hmac::Key::new(hmac::HMAC_SHA256, master));
    context.update(FORWARDER_PURPOSE);
    context.update(&[0]);
    context.update(&identity);
    let mut derived = Zeroizing::new([0; 32]);
    derived.copy_from_slice(context.sign().as_ref());
    Ok(aead::LessSafeKey::new(
        aead::UnboundKey::new(&aead::AES_256_GCM, &*derived)
            .map_err(|_| anyhow::anyhow!("Cannot initialize forwarder settings encryption"))?,
    ))
}

/// Decrypts this account's forwarding service settings.
///
/// # Errors
/// Rejects a damaged file or a different account key, leaving the file in place.
pub fn load_forwarders(
    base: &Path,
    account: &ActiveAccount,
    master: &[u8],
) -> Result<forwarders::Saved> {
    let cipher = forwarder_cipher(master, account)?;
    let file = match fs::File::open(forwarder_path(base, account)?) {
        Ok(file) => file,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            return Ok(forwarders::Saved::default());
        }
        Err(error) => return Err(error.into()),
    };
    let mut bytes = Vec::new();
    file.take(MAX_BYTES as u64 + 1).read_to_end(&mut bytes)?;
    ensure!(
        bytes.len() <= MAX_BYTES,
        "Forwarder settings exceed their size limit"
    );
    let envelope: ForwarderEnvelope =
        serde_json::from_slice(&bytes).context("Invalid forwarder settings file")?;
    ensure!(
        envelope.version == 1,
        "Unsupported forwarder settings version"
    );
    let nonce: [u8; 12] = STANDARD
        .decode(envelope.nonce)?
        .try_into()
        .map_err(|_| anyhow::anyhow!("Invalid forwarder settings nonce"))?;
    let mut bytes = Zeroizing::new(STANDARD.decode(envelope.ciphertext)?);
    let plaintext = cipher
        .open_in_place(
            aead::Nonce::assume_unique_for_key(nonce),
            aead::Aad::from(FORWARDER_PURPOSE),
            &mut bytes,
        )
        .map_err(|_| anyhow::anyhow!("Wrong account key or damaged forwarder settings"))?;
    serde_json::from_slice(plaintext)
        .map_err(|_| anyhow::anyhow!("Invalid decrypted forwarder settings"))
}

/// Encrypts and replaces this account's forwarding service settings.
///
/// # Errors
/// Keeps the previous file when it cannot be read or an interrupted write is pending.
pub fn save_forwarders(
    base: &Path,
    account: &ActiveAccount,
    master: &[u8],
    settings: &forwarders::Saved,
) -> Result<()> {
    load_forwarders(base, account, master).context("Previous forwarder settings retained")?;
    let mut plaintext = Zeroizing::new(Vec::with_capacity(MAX_BYTES));
    serde_json::to_writer(&mut *plaintext, settings)?;
    // Whitespace padding keeps token lengths out of the file size.
    let length = plaintext.len().next_multiple_of(FORWARDER_FRAME);
    ensure!(
        length <= MAX_BYTES / 2,
        "Forwarder settings exceed their size limit"
    );
    plaintext.resize(length, b' ');
    let mut nonce = [0; 12];
    OsRng.fill_bytes(&mut nonce);
    forwarder_cipher(master, account)?
        .seal_in_place_append_tag(
            aead::Nonce::assume_unique_for_key(nonce),
            aead::Aad::from(FORWARDER_PURPOSE),
            &mut *plaintext,
        )
        .map_err(|_| anyhow::anyhow!("Cannot encrypt forwarder settings"))?;
    let bytes = serde_json::to_vec(&ForwarderEnvelope {
        version: 1,
        nonce: STANDARD.encode(nonce),
        ciphertext: STANDARD.encode(&*plaintext),
    })?;
    let path = forwarder_path(base, account)?;
    let mut builder = fs::DirBuilder::new();
    #[cfg(unix)]
    {
        use std::os::unix::fs::DirBuilderExt;
        builder.mode(0o700);
    }
    builder
        .recursive(true)
        .create(path.parent().context("No forwarder settings directory")?)?;
    let pending = path.with_extension("pending");
    let mut options = fs::OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    let mut file = options
        .open(&pending)
        .context("Cannot save forwarder settings; previous pending file retained")?;
    file.write_all(&bytes)?;
    file.sync_all()?;
    drop(file);
    fs::rename(&pending, &path)
        .context("Cannot replace forwarder settings; previous and pending files retained")
}

/// Logout removes this identity's committed and interrupted encrypted files only.
pub fn remove_forwarders(base: &Path, account: &ActiveAccount) -> Result<()> {
    let path = forwarder_path(base, account)?;
    for target in [path.with_extension("pending"), path] {
        match fs::remove_file(target) {
            Ok(()) => {}
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
            Err(error) => return Err(error).context("Cannot remove forwarder settings"),
        }
    }
    Ok(())
}
