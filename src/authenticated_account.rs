//! DPAPI-protected SSO grants without a decrypted user key or vault snapshot.
use crate::{
    device_seal,
    server::{Endpoints, SavedAccount, SavedAccounts},
};
use anyhow::{Context, Result, ensure};
use base64::{Engine, engine::general_purpose::STANDARD};
use serde::{Deserialize, Serialize};
use std::{
    fs,
    io::{Read, Write},
    path::{Path, PathBuf},
};
use zeroize::Zeroizing;

const MAX_FILE: usize = 256 * 1024;
const MAX_SECRET: usize = 128 * 1024;
#[derive(Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
struct Binding {
    account: SavedAccount,
    device: String,
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Envelope {
    version: u32,
    account: SavedAccount,
    sealed: String,
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Snapshot {
    binding: Binding,
    pub subject: String,
    pub organization: String,
    pub expires_at: i64,
    pub token: Zeroizing<String>,
    pub features: serde_json::Value,
}
impl Snapshot {
    pub(crate) fn new(
        account: SavedAccount,
        device: &str,
        subject: String,
        organization: String,
        expires_at: i64,
        token: Zeroizing<String>,
        features: serde_json::Value,
    ) -> Self {
        Self {
            binding: Binding {
                account,
                device: device.into(),
            },
            subject,
            organization,
            expires_at,
            token,
            features,
        }
    }
    pub(crate) fn account(&self) -> &SavedAccount {
        &self.binding.account
    }
    pub(crate) fn remaining(&self) -> Result<u64> {
        let remaining = self.seconds_remaining()?;
        ensure!(remaining > 0, "SSO session expired. Sign in again");
        Ok(u64::try_from(remaining)?)
    }
    pub(crate) fn seconds_remaining(&self) -> Result<i64> {
        let remaining = self
            .expires_at
            .checked_sub(chrono::Utc::now().timestamp())
            .context("Invalid authenticated account expiry")?;
        ensure!(
            self.expires_at > 0 && remaining <= 86400,
            "Invalid authenticated account expiry"
        );
        Ok(remaining)
    }
}
fn binding(account: &SavedAccount, device: &str) -> Result<Binding> {
    let canonical =
        SavedAccount::from_endpoints(&Endpoints::new(&account.address)?, &account.email)?;
    ensure!(
        &canonical == account,
        "Invalid authenticated account identity"
    );
    ensure!(
        !device.is_empty() && device.len() <= 320 && !device.chars().any(char::is_control),
        "Invalid authenticated device"
    );
    Ok(Binding {
        account: canonical,
        device: device.into(),
    })
}
fn path(base: &Path, account: &SavedAccount) -> Result<PathBuf> {
    let account_path = crate::server_cache::account_path(
        base,
        &Endpoints::new(&account.address)?,
        &account.email,
    )?;
    Ok(base.with_extension("authenticated-accounts").join(
        account_path
            .file_name()
            .context("Invalid authenticated account filename")?,
    ))
}
fn entropy(binding: &Binding) -> Result<Vec<u8>> {
    let mut bytes = b"harbor-vault-authenticated-account-v1\0".to_vec();
    bytes.extend(serde_json::to_vec(binding)?);
    Ok(bytes)
}
fn read(path: &Path) -> Result<Envelope> {
    let mut bytes = Vec::new();
    fs::File::open(path)?
        .take(MAX_FILE as u64 + 1)
        .read_to_end(&mut bytes)?;
    ensure!(
        bytes.len() <= MAX_FILE,
        "Authenticated account file exceeds its size limit"
    );
    let envelope: Envelope =
        serde_json::from_slice(&bytes).context("Invalid authenticated account file")?;
    ensure!(
        envelope.version == 1,
        "Unsupported authenticated account version"
    );
    Ok(envelope)
}
pub(crate) fn save(base: &Path, snapshot: &Snapshot) -> Result<()> {
    snapshot.remaining()?;
    let binding = binding(snapshot.account(), &snapshot.binding.device)?;
    let plaintext = Zeroizing::new(serde_json::to_vec(snapshot)?);
    ensure!(
        plaintext.len() <= MAX_SECRET,
        "Authenticated account grant exceeds its size limit"
    );
    let sealed = device_seal::seal(&plaintext, &entropy(&binding)?)?;
    let bytes = serde_json::to_vec(&Envelope {
        version: 1,
        account: binding.account,
        sealed: STANDARD.encode(sealed.as_slice()),
    })?;
    ensure!(
        bytes.len() <= MAX_FILE,
        "Authenticated account file exceeds its size limit"
    );
    let path = path(base, snapshot.account())?;
    fs::create_dir_all(
        path.parent()
            .context("Invalid authenticated account directory")?,
    )?;
    let pending = path.with_extension("pending");
    let mut file = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&pending)
        .context("Cannot save authenticated account; previous pending file retained")?;
    file.write_all(&bytes)?;
    file.sync_all()?;
    drop(file);
    fs::rename(&pending, &path)
        .context("Cannot replace authenticated account; previous and pending files retained")
}
pub(crate) fn load(base: &Path, account: &SavedAccount, device: &str) -> Result<Option<Snapshot>> {
    let expected = binding(account, device)?;
    let file = path(base, account)?;
    if !file.try_exists()? {
        return Ok(None);
    }
    let envelope = read(&file)?;
    ensure!(
        envelope.account == expected.account,
        "Authenticated account metadata does not match"
    );
    let sealed = STANDARD.decode(envelope.sealed)?;
    let plaintext = device_seal::open(&sealed, &entropy(&expected)?)?;
    ensure!(
        plaintext.len() <= MAX_SECRET,
        "Authenticated account grant exceeds its size limit"
    );
    let snapshot: Snapshot =
        serde_json::from_slice(&plaintext).context("Invalid protected authenticated account")?;
    ensure!(
        snapshot.binding == expected,
        "Authenticated account binding does not match"
    );
    snapshot.seconds_remaining()?;
    Ok(Some(snapshot))
}
pub(crate) fn forget(base: &Path, account: &SavedAccount) -> Result<()> {
    let path = path(base, account)?;
    for file in [path.with_extension("pending"), path] {
        match fs::remove_file(file) {
            Ok(()) => {}
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
            Err(e) => return Err(e).context("Cannot forget authenticated account"),
        }
    }
    Ok(())
}
pub(crate) fn exists(base: &Path, account: &SavedAccount) -> Result<bool> {
    path(base, account)?
        .try_exists()
        .context("Cannot inspect authenticated account")
}
pub(crate) fn merge_catalog(base: &Path, catalog: &mut SavedAccounts) -> Result<()> {
    let directory = base.with_extension("authenticated-accounts");
    let files = match fs::read_dir(directory) {
        Ok(files) => files,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(()),
        Err(e) => return Err(e).context("Cannot list authenticated accounts"),
    };
    for (index, entry) in files.enumerate() {
        ensure!(index < 1024, "Too many authenticated accounts");
        let entry = entry?;
        if !entry.file_type()?.is_file() || entry.path().extension().is_some_and(|v| v == "pending")
        {
            continue;
        }
        let account = (|| {
            let envelope = read(&entry.path())?;
            let canonical = SavedAccount::from_endpoints(
                &Endpoints::new(&envelope.account.address)?,
                &envelope.account.email,
            )?;
            ensure!(
                canonical == envelope.account && path(base, &canonical)? == entry.path(),
                "Authenticated account metadata does not match its filename"
            );
            Ok::<_, anyhow::Error>(canonical)
        })();
        match account {
            Ok(account) if !catalog.accounts.contains(&account) => catalog.accounts.push(account),
            Ok(_) => {}
            Err(error) => catalog
                .errors
                .push(format!("Cannot read authenticated account: {error:#}")),
        }
    }
    Ok(())
}
