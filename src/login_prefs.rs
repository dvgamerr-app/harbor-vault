//! Remembers the sign-in screen choice (local vs server, server, email); never a secret.
use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize};
use std::{
    fs,
    io::{Read, Write},
    path::Path,
};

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
    ensure!(
        !base.with_extension("login.pending").try_exists()?,
        "Sign-in settings have a pending update; existing files retained"
    );
    let file = match fs::File::open(file(base)) {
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
        .context("Invalid sign-in settings")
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
    let mut options = fs::OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    let mut file = options
        .open(&pending)
        .context("Cannot save sign-in settings; existing pending file retained")?;
    file.write_all(&bytes)?;
    file.sync_all()?;
    drop(file);
    fs::rename(&pending, &path)
        .context("Cannot replace sign-in settings; previous and pending files retained")
}
