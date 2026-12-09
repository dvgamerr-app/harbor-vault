//! Device-bound two-step proof, independent of authenticated vault cache and logout.
use crate::device_seal as crypto;
use anyhow::{Context, Result, ensure};
use base64::{Engine, engine::general_purpose::STANDARD};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::{
    fs,
    io::{Read, Write},
    path::{Path, PathBuf},
};
use zeroize::Zeroizing;

const MAX_FILE: usize = 64 * 1024;
const MAX_TOKEN: usize = 16 * 1024;

#[derive(Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
struct Binding {
    account: crate::server_cache::SavedAccount,
    device: String,
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Envelope {
    version: u32,
    sealed: String,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Secret {
    binding: Binding,
    token: Zeroizing<String>,
}
pub(crate) struct Store {
    path: PathBuf,
    binding: Binding,
    token: Option<Zeroizing<String>>,
    dirty: bool,
}
impl Store {
    pub(crate) fn new(
        base: &Path,
        endpoints: &crate::server::Endpoints,
        email: &str,
        device: &str,
    ) -> Result<Self> {
        ensure!(
            !device.is_empty() && device.len() <= 320 && !device.chars().any(char::is_control),
            "Invalid remembered device identity"
        );
        let account = crate::server_cache::SavedAccount::from_endpoints(endpoints, email)?;
        let account_path = crate::server_cache::account_path(base, endpoints, &account.email)?;
        let name = account_path
            .file_name()
            .context("No remembered account filename")?;
        Ok(Self {
            path: base.with_extension("remembered-devices").join(name),
            binding: Binding {
                account,
                device: device.to_owned(),
            },
            token: None,
            dirty: false,
        })
    }
    fn entropy(&self) -> Result<Vec<u8>> {
        let mut entropy = b"harbor-vault-remember-device-v1\0".to_vec();
        entropy.extend(serde_json::to_vec(&self.binding)?);
        Ok(entropy)
    }
    pub(crate) fn load(&mut self) -> Result<()> {
        self.token = None;
        let file = match fs::File::open(&self.path) {
            Ok(file) => file,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(()),
            Err(error) => return Err(error).context("Cannot read remembered device"),
        };
        let mut bytes = Vec::new();
        file.take(MAX_FILE as u64 + 1).read_to_end(&mut bytes)?;
        ensure!(
            bytes.len() <= MAX_FILE,
            "Remembered device file exceeds its size limit"
        );
        let envelope: Envelope =
            serde_json::from_slice(&bytes).context("Invalid remembered device file")?;
        ensure!(
            envelope.version == 1,
            "Unsupported remembered device version"
        );
        let sealed = STANDARD
            .decode(envelope.sealed)
            .context("Invalid remembered device encoding")?;
        let plaintext = crypto::open(&sealed, &self.entropy()?)?;
        let secret: Secret =
            serde_json::from_slice(&plaintext).context("Invalid remembered device proof")?;
        ensure!(
            secret.binding == self.binding,
            "Remembered device identity does not match"
        );
        validate(&secret.token)?;
        self.token = Some(secret.token);
        Ok(())
    }
    pub(crate) fn token(&self) -> Option<&str> {
        self.token.as_deref().map(String::as_str)
    }
    pub(crate) fn clear(&mut self) -> Result<()> {
        self.token = None;
        for path in [self.path.with_extension("pending"), self.path.clone()] {
            match fs::remove_file(path) {
                Ok(()) => {}
                Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
                Err(error) => return Err(error).context("Cannot forget invalid remembered device"),
            }
        }
        self.dirty = false;
        Ok(())
    }
    pub(crate) fn accept_reply(&mut self, reply: &Value) -> Result<()> {
        let Some(value) = [
            "TwoFactorToken",
            "twoFactorToken",
            "twofactortoken",
            "TWOFACTORTOKEN",
        ]
        .into_iter()
        .find_map(|key| reply.get(key)) else {
            return Ok(());
        };
        if value.is_null() {
            return Ok(());
        }
        let token = value.as_str().context("Invalid remembered device token")?;
        if token.is_empty() {
            self.token = None;
        } else {
            validate(token)?;
            self.token = Some(Zeroizing::new(token.to_owned()));
        }
        self.dirty = true;
        Ok(())
    }
    pub(crate) fn save(&mut self) -> Result<()> {
        if !self.dirty {
            return Ok(());
        }
        let Some(token) = &self.token else {
            return self.clear();
        };
        validate(token)?;
        let secret = crate::vault_transfer::Json(
            serde_json::json!({"binding":self.binding,"token":token.as_str()}),
        );
        let plaintext = Zeroizing::new(serde_json::to_vec(&secret.0)?);
        let sealed = crypto::seal(&plaintext, &self.entropy()?)?;
        let bytes = serde_json::to_vec(&Envelope {
            version: 1,
            sealed: STANDARD.encode(&*sealed),
        })?;
        ensure!(
            bytes.len() <= MAX_FILE,
            "Remembered device file exceeds its size limit"
        );
        fs::create_dir_all(
            self.path
                .parent()
                .context("No remembered device directory")?,
        )?;
        let pending = self.path.with_extension("pending");
        let mut file = fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&pending)
            .context(
                "Cannot save remembered device; previous pending encrypted file was retained",
            )?;
        file.write_all(&bytes)?;
        file.sync_all()?;
        drop(file);
        fs::rename(&pending, &self.path).context(
            "Remembered device save failed; previous file and pending encrypted data were retained",
        )?;
        self.dirty = false;
        Ok(())
    }
}
fn validate(token: &str) -> Result<()> {
    ensure!(
        !token.is_empty() && token.len() <= MAX_TOKEN && !token.chars().any(char::is_control),
        "Invalid remembered device token"
    );
    Ok(())
}
