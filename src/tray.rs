//! Desktop-wide tray preferences, the Windows notification area icon and start at login.
use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize};
use std::{fs::File, io::Read, path::Path};

#[cfg(target_os = "windows")]
#[path = "tray_windows.rs"]
mod windows;
#[cfg(target_os = "windows")]
pub use windows::{Tray, allow_foreground, reveal_running, set_start_at_login, starts_at_login};

const MAX_BYTES: usize = 4096;

/// Missing settings keep every option off.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Options {
    pub minimize_to_tray: bool,
    pub close_to_tray: bool,
    pub start_to_tray: bool,
    /// The SSH agent is on: it starts with the app and closing the window keeps it running.
    #[serde(default)]
    pub ssh_agent: bool,
    #[serde(default)]
    pub ssh_prompt: crate::agent::Prompt,
    /// Ctrl+Alt+H opens the window from any program.
    #[serde(default)]
    pub hotkey: bool,
}
impl Options {
    /// The icon exists only while an option needs it.
    pub fn needs_tray(self) -> bool {
        self.minimize_to_tray
            || self.close_to_tray
            || self.start_to_tray
            || self.ssh_agent
            || self.hotkey
    }
}

/// Reads the settings beside `base`.
///
/// # Errors
/// Fails on unreadable, oversized, invalid or half-written settings, which stay on disk.
pub fn load(base: &Path) -> Result<Options> {
    let file = match File::open(base.with_extension("tray-settings")) {
        Ok(file) => file,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(Options::default()),
        Err(error) => return Err(error).context("Cannot open tray settings"),
    };
    let mut bytes = Vec::new();
    file.take(MAX_BYTES as u64 + 1)
        .read_to_end(&mut bytes)
        .context("Cannot read tray settings")?;
    ensure!(bytes.len() <= MAX_BYTES, "Tray settings are too large");
    serde_json::from_slice(&bytes).context("Invalid tray settings")
}

/// Replaces valid settings only after the complete new contents have been flushed.
///
/// # Errors
/// Fails when the previous settings are damaged or the new file cannot be written.
pub fn save(base: &Path, options: Options) -> Result<()> {
    load(base).context("Previous tray settings retained")?;
    let bytes = serde_json::to_vec(&options)?;
    let pending = base.with_extension("tray-settings.pending");
    crate::atomic_file::replace(&pending, &base.with_extension("tray-settings"), &bytes)
        .context("Cannot replace tray settings; previous data retained")
}
