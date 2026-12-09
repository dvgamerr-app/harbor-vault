//! Long-lived one-time admin approval proof, protected independently of SSO credentials.
use crate::{
    device_seal,
    server::{self, Endpoints, SavedAccount},
};
use anyhow::{Context, Result, ensure};
use base64::{Engine, engine::general_purpose::STANDARD};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    fs,
    io::{Read, Write},
    path::{Path, PathBuf},
};
use zeroize::Zeroizing;

#[derive(Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
struct Binding {
    account: SavedAccount,
    subject: String,
    device: String,
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Snapshot {
    pub id: String,
    pub created: DateTime<Utc>,
    pub private_key: Zeroizing<String>,
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Envelope {
    version: u32,
    binding: Binding,
    sealed: String,
}
pub(crate) struct Store {
    binding: Binding,
    path: PathBuf,
}
impl Store {
    pub(crate) fn new(
        base: &Path,
        endpoints: &Endpoints,
        email: &str,
        subject: &str,
        device: &str,
    ) -> Result<Self> {
        server::validate_identifier(subject)?;
        server::validate_identifier(device)?;
        let binding = Binding {
            account: SavedAccount::from_endpoints(endpoints, email)?,
            subject: subject.into(),
            device: device.into(),
        };
        let name = Sha256::digest(serde_json::to_vec(&binding)?)
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect::<String>();
        Ok(Self {
            binding,
            path: base
                .with_extension("admin-requests")
                .join(format!("{name}.json")),
        })
    }
    fn entropy(&self) -> Result<Vec<u8>> {
        let mut bytes = b"harbor-vault-admin-request-v1\0".to_vec();
        bytes.extend(serde_json::to_vec(&self.binding)?);
        Ok(bytes)
    }
    pub(crate) fn load(&self) -> Result<Option<Snapshot>> {
        let file = match fs::File::open(&self.path) {
            Ok(file) => file,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
            Err(error) => return Err(error).context("Cannot read admin approval request"),
        };
        let mut bytes = Vec::new();
        file.take(96 * 1024 + 1).read_to_end(&mut bytes)?;
        ensure!(
            bytes.len() <= 96 * 1024,
            "Admin approval record exceeds its size limit"
        );
        let envelope: Envelope =
            serde_json::from_slice(&bytes).context("Invalid admin approval record")?;
        ensure!(
            envelope.version == 1 && envelope.binding == self.binding,
            "Admin approval identity does not match"
        );
        let sealed = STANDARD
            .decode(envelope.sealed)
            .context("Invalid admin approval encoding")?;
        let plaintext = device_seal::open(&sealed, &self.entropy()?)?;
        ensure!(
            plaintext.len() <= 16 * 1024,
            "Admin approval secret exceeds its size limit"
        );
        let snapshot: Snapshot = serde_json::from_slice(&plaintext)
            .context("Invalid protected admin approval request")?;
        validate(&snapshot)?;
        Ok(Some(snapshot))
    }
    pub(crate) fn save(&self, snapshot: &Snapshot) -> Result<()> {
        validate(snapshot)?;
        ensure!(
            self.load()?.is_none(),
            "An admin approval request is already stored"
        );
        let plaintext = Zeroizing::new(serde_json::to_vec(snapshot)?);
        let sealed = device_seal::seal(&plaintext, &self.entropy()?)?;
        let bytes = serde_json::to_vec(&Envelope {
            version: 1,
            binding: Binding {
                account: self.binding.account.clone(),
                subject: self.binding.subject.clone(),
                device: self.binding.device.clone(),
            },
            sealed: STANDARD.encode(sealed.as_slice()),
        })?;
        ensure!(
            bytes.len() <= 96 * 1024,
            "Admin approval record exceeds its size limit"
        );
        fs::create_dir_all(
            self.path
                .parent()
                .context("Invalid admin approval directory")?,
        )?;
        let pending = self.path.with_extension("pending");
        let mut file = fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&pending)
            .context("Cannot save admin approval; previous pending record retained")?;
        file.write_all(&bytes)?;
        file.sync_all()?;
        drop(file);
        fs::rename(pending, &self.path)
            .context("Cannot replace admin approval record; previous and pending files retained")
    }
    pub(crate) fn clear(&self) -> Result<()> {
        match fs::remove_file(&self.path) {
            Ok(()) => Ok(()),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(()),
            Err(error) => Err(error).context("Cannot remove consumed admin approval request"),
        }
    }
}
fn validate(snapshot: &Snapshot) -> Result<()> {
    server::validate_identifier(&snapshot.id)?;
    ensure!(
        snapshot.id.len() <= 64
            && !snapshot.private_key.is_empty()
            && snapshot.private_key.len() <= 8192,
        "Invalid protected admin approval request"
    );
    ensure!(
        snapshot.created <= Utc::now() + chrono::Duration::seconds(60),
        "Invalid admin approval creation time"
    );
    Ok(())
}
