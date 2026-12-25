//! Remembers the sign-in screen choice (local vs server, server, email); never a secret.
use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize};
use std::{fs, io::Read, path::Path};

const MAX_BYTES: usize = 4096;

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LoginPrefs {
    pub server_mode: bool,
    /// "Bitwarden US", "Bitwarden EU" or "Self-hosted".
    pub server_choice: String,
    /// Reachable self-hosted address; empty until a connection succeeded.
    pub address: String,
    /// Email of the last successful sign-in.
    pub email: String,
}

fn file(base: &Path) -> std::path::PathBuf {
    base.with_extension("login")
}

/// Returns absent settings only when no file exists; damaged settings remain on disk.
pub fn load(base: &Path) -> Result<Option<LoginPrefs>> {
    let path = file(base);
    let file = match fs::File::open(&path) {
        Ok(file) => file,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(error).context("Cannot open sign-in settings"),
    };
    let mut bytes = Vec::new();
    file.take(MAX_BYTES as u64 + 1)
        .read_to_end(&mut bytes)
        .context("Cannot read sign-in settings")?;
    ensure!(bytes.len() <= MAX_BYTES, "Sign-in settings are too large");
    serde_json::from_slice(&bytes)
        .map(Some)
        .with_context(|| format!("Invalid sign-in settings in {}", path.display()))
}

/// Replaces valid settings only after the complete new contents have been flushed.
pub fn save(base: &Path, prefs: &LoginPrefs) -> Result<()> {
    let previous = load(base).context("Previous sign-in settings retained")?;
    if previous.as_ref() == Some(prefs) {
        return Ok(());
    }
    let bytes = serde_json::to_vec(prefs)?;
    ensure!(bytes.len() <= MAX_BYTES, "Sign-in settings are too large");
    let path = file(base);
    let pending = path.with_extension("login.pending");
    crate::atomic_file::replace(&pending, &path, &bytes)
        .context("Cannot replace sign-in settings; previous data retained")
}
