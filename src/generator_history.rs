//! Account-scoped generated credentials, encrypted separately from public settings.
use crate::account_state::{self, ActiveAccount};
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
use zeroize::{Zeroize, ZeroizeOnDrop, Zeroizing};

pub const MAX_ENTRIES: usize = 200;
const FRAME_SIZE: usize = 2048;
const MAX_PLAINTEXT: usize = 16 * 1024 * 1024;
const MAX_FILE: usize = 32 * 1024 * 1024;
const PURPOSE: &[u8] = b"harbor-generator-history-v1";

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Category {
    Password,
    Username,
    Email,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Algorithm {
    Password,
    Passphrase,
    Word,
    PlusAddress,
    Catchall,
    WebsiteCatchall,
}
impl Algorithm {
    pub fn category(self) -> Category {
        match self {
            Self::Password | Self::Passphrase => Category::Password,
            Self::Word => Category::Username,
            _ => Category::Email,
        }
    }
    pub fn copy_label(self) -> &'static str {
        match self {
            Self::Password => "Copy password",
            Self::Passphrase => "Copy passphrase",
            Self::Word => "Copy username",
            _ => "Copy email",
        }
    }
}

#[derive(Clone, PartialEq, Eq, Serialize, Deserialize, Zeroize, ZeroizeOnDrop)]
#[serde(deny_unknown_fields)]
pub struct Entry {
    pub credential: String,
    #[zeroize(skip)]
    pub category: Category,
    pub generation_date: i64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[zeroize(skip)]
    pub algorithm: Option<Algorithm>,
}
impl std::fmt::Debug for Entry {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Entry")
            .field("credential", &"[REDACTED]")
            .field("category", &self.category)
            .field("generation_date", &self.generation_date)
            .field("algorithm", &self.algorithm)
            .finish()
    }
}
impl Entry {
    pub fn new(
        credential: &str,
        category: Category,
        generation_date: i64,
        algorithm: Option<Algorithm>,
    ) -> Result<Self> {
        let entry = Self {
            credential: credential.to_owned(),
            category,
            generation_date,
            algorithm,
        };
        entry.validate()?;
        Ok(entry)
    }
    fn validate(&self) -> Result<()> {
        ensure!(
            self.credential.len() <= 65536,
            "Generated credential is too large for history"
        );
        ensure!(
            chrono::DateTime::from_timestamp_millis(self.generation_date).is_some(),
            "Invalid generator history date"
        );
        ensure!(
            self.algorithm
                .is_none_or(|algorithm| algorithm.category() == self.category),
            "Generator history category does not match its algorithm"
        );
        Ok(())
    }
    pub fn copy_label(&self) -> &'static str {
        self.algorithm.map_or(
            match self.category {
                Category::Password => "Copy password",
                Category::Username => "Copy username",
                Category::Email => "Copy email",
            },
            Algorithm::copy_label,
        )
    }
    pub fn fingerprint(&self) -> [u8; 32] {
        Sha256::digest(self.credential.as_bytes()).into()
    }
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Envelope {
    version: u32,
    nonce: String,
    ciphertext: String,
}

pub fn path(base: &Path, account: &ActiveAccount) -> Result<PathBuf> {
    let identity = serde_json::to_vec(&account_state::normalize(account)?)?;
    let hash = Sha256::digest(identity)
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect::<String>();
    Ok(base
        .with_extension("generator-history")
        .join(format!("{hash}.json")))
}

fn cipher(master: &[u8], account: &ActiveAccount) -> Result<aead::LessSafeKey> {
    ensure!(
        matches!(master.len(), 32 | 64),
        "Invalid generator history key"
    );
    let identity = serde_json::to_vec(&account_state::normalize(account)?)?;
    let key = hmac::Key::new(hmac::HMAC_SHA256, master);
    let mut context = hmac::Context::with_key(&key);
    context.update(PURPOSE);
    context.update(&[0]);
    context.update(&identity);
    let mut derived = Zeroizing::new([0; 32]);
    derived.copy_from_slice(context.sign().as_ref());
    Ok(aead::LessSafeKey::new(
        aead::UnboundKey::new(&aead::AES_256_GCM, &*derived)
            .map_err(|_| anyhow::anyhow!("Cannot initialize generator history encryption"))?,
    ))
}

pub fn load(base: &Path, account: &ActiveAccount, master: &[u8]) -> Result<Vec<Entry>> {
    let cipher = cipher(master, account)?;
    let file = match fs::File::open(path(base, account)?) {
        Ok(file) => file,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(error) => return Err(error.into()),
    };
    let mut bytes = Vec::new();
    file.take(MAX_FILE as u64 + 1).read_to_end(&mut bytes)?;
    ensure!(
        bytes.len() <= MAX_FILE,
        "Generator history file exceeds its size limit"
    );
    let envelope: Envelope =
        serde_json::from_slice(&bytes).context("Invalid generator history file")?;
    ensure!(
        envelope.version == 1,
        "Unsupported generator history version"
    );
    let nonce: [u8; 12] = STANDARD
        .decode(envelope.nonce)?
        .try_into()
        .map_err(|_| anyhow::anyhow!("Invalid generator history nonce"))?;
    let mut bytes = Zeroizing::new(STANDARD.decode(envelope.ciphertext)?);
    ensure!(
        bytes.len() <= MAX_PLAINTEXT + 16,
        "Generator history payload exceeds its size limit"
    );
    let plaintext = cipher
        .open_in_place(
            aead::Nonce::assume_unique_for_key(nonce),
            aead::Aad::from(PURPOSE),
            &mut bytes,
        )
        .map_err(|_| anyhow::anyhow!("Wrong account key or damaged generator history"))?;
    ensure!(
        !plaintext.is_empty() && plaintext.len() % FRAME_SIZE == 0,
        "Invalid generator history padding"
    );
    let length = u32::from_le_bytes(
        plaintext[..4]
            .try_into()
            .expect("Frame contains a length header"),
    ) as usize;
    ensure!(
        length <= plaintext.len() - 4,
        "Invalid generator history length"
    );
    ensure!(
        plaintext[4 + length..].iter().all(|byte| *byte == 0),
        "Invalid generator history padding"
    );
    let entries: Vec<Entry> = serde_json::from_slice(&plaintext[4..4 + length])
        .map_err(|_| anyhow::anyhow!("Invalid decrypted generator history"))?;
    validate(&entries)?;
    Ok(entries)
}

fn validate(entries: &[Entry]) -> Result<()> {
    ensure!(
        entries.len() <= MAX_ENTRIES,
        "Too many generator history entries"
    );
    let mut seen = std::collections::HashSet::new();
    for entry in entries {
        entry.validate()?;
        ensure!(
            seen.insert(entry.credential.as_str()),
            "Duplicate generated credential in history"
        );
    }
    Ok(())
}

fn write(base: &Path, account: &ActiveAccount, master: &[u8], entries: &[Entry]) -> Result<()> {
    validate(entries)?;
    let json = Zeroizing::new(serde_json::to_vec(entries)?);
    let frame_length = (json.len() + 4).next_multiple_of(FRAME_SIZE);
    ensure!(
        frame_length <= MAX_PLAINTEXT,
        "Generator history exceeds its size limit"
    );
    let mut plaintext = Zeroizing::new(vec![0; frame_length]);
    plaintext[..4].copy_from_slice(&u32::try_from(json.len())?.to_le_bytes());
    plaintext[4..4 + json.len()].copy_from_slice(&json);
    let mut nonce = [0; 12];
    OsRng.fill_bytes(&mut nonce);
    cipher(master, account)?
        .seal_in_place_append_tag(
            aead::Nonce::assume_unique_for_key(nonce),
            aead::Aad::from(PURPOSE),
            &mut *plaintext,
        )
        .map_err(|_| anyhow::anyhow!("Cannot encrypt generator history"))?;
    let bytes = serde_json::to_vec(&Envelope {
        version: 1,
        nonce: STANDARD.encode(nonce),
        ciphertext: STANDARD.encode(&*plaintext),
    })?;
    ensure!(
        bytes.len() <= MAX_FILE,
        "Generator history file exceeds its size limit"
    );
    let path = path(base, account)?;
    let directory = path.parent().context("No generator history directory")?;
    let mut builder = fs::DirBuilder::new();
    #[cfg(unix)]
    {
        use std::os::unix::fs::DirBuilderExt;
        builder.mode(0o700);
    }
    builder.recursive(true).create(directory)?;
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
        .context("Cannot save generator history; previous pending file retained")?;
    file.write_all(&bytes)?;
    file.sync_all()?;
    drop(file);
    fs::rename(&pending, &path)
        .context("Cannot replace generator history; previous and pending files retained")
}

pub fn track(
    base: &Path,
    account: &ActiveAccount,
    master: &[u8],
    entry: Entry,
) -> Result<Option<Entry>> {
    entry.validate()?;
    let mut entries = load(base, account, master)?;
    if entries.iter().any(|old| old.credential == entry.credential) {
        return Ok(None);
    }
    entries.insert(0, entry);
    entries.truncate(MAX_ENTRIES);
    write(base, account, master, &entries)?;
    Ok(Some(entries.remove(0)))
}

pub fn take(
    base: &Path,
    account: &ActiveAccount,
    master: &[u8],
    credential: &str,
) -> Result<Option<Entry>> {
    let mut entries = load(base, account, master)?;
    let Some(index) = entries
        .iter()
        .position(|entry| entry.credential == credential)
    else {
        return Ok(None);
    };
    let entry = entries.remove(index);
    write(base, account, master, &entries)?;
    Ok(Some(entry))
}

pub fn clear(base: &Path, account: &ActiveAccount, master: &[u8]) -> Result<()> {
    if load(base, account, master)?.is_empty() {
        return Ok(());
    }
    write(base, account, master, &[])
}

/// Logout removes this identity's committed and interrupted encrypted files only.
pub fn remove(base: &Path, account: &ActiveAccount) -> Result<()> {
    let path = path(base, account)?;
    for target in [path.with_extension("pending"), path] {
        match fs::remove_file(target) {
            Ok(()) => {}
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
            Err(error) => return Err(error).context("Cannot remove generator history"),
        }
    }
    Ok(())
}
