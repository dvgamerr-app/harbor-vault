//! Desktop-wide capture preference, separate from account and vault records.
use anyhow::{Context, Result, ensure};
use fs2::FileExt;
use serde::{Deserialize, Serialize};
use std::{
    fs::{File, OpenOptions},
    io::{Read, Write},
    path::PathBuf,
};

const MAX_BYTES: u64 = 4096;

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Record {
    version: u32,
    prevent_screenshots: bool,
}

#[derive(Debug)]
pub struct Store {
    base: PathBuf,
}
impl Store {
    pub fn new(base: PathBuf) -> Result<Self> {
        ensure!(base.is_absolute(), "Capture settings path must be absolute");
        Ok(Self { base })
    }

    fn lock(&self) -> Result<File> {
        let file = OpenOptions::new()
            .create(true)
            .truncate(false)
            .read(true)
            .write(true)
            .open(self.base.with_extension("capture-settings.lock"))?;
        file.lock_exclusive()
            .context("Cannot lock capture settings")?;
        Ok(file)
    }

    fn read(&self) -> Result<Option<bool>> {
        ensure!(
            !self
                .base
                .with_extension("capture-settings.pending")
                .try_exists()?,
            "Capture settings have a pending update; existing files retained"
        );
        let file = match File::open(self.base.with_extension("capture-settings")) {
            Ok(file) => file,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
            Err(error) => return Err(error.into()),
        };
        let mut bytes = Vec::new();
        file.take(MAX_BYTES + 1).read_to_end(&mut bytes)?;
        ensure!(
            bytes.len() as u64 <= MAX_BYTES,
            "Capture settings exceed their size limit"
        );
        let record: Record = serde_json::from_slice(&bytes).context("Invalid capture settings")?;
        ensure!(record.version == 1, "Unsupported capture settings version");
        Ok(Some(record.prevent_screenshots))
    }

    /// Missing settings use the source default: screenshots are allowed.
    pub fn load(&self) -> Result<bool> {
        let _lock = self.lock()?;
        Ok(self.read()?.unwrap_or(false))
    }

    pub fn save(&self, prevent: bool) -> Result<()> {
        let _lock = self.lock()?;
        if self.read()? == Some(prevent) {
            return Ok(());
        }
        let bytes = serde_json::to_vec(&Record {
            version: 1,
            prevent_screenshots: prevent,
        })?;
        let pending = self.base.with_extension("capture-settings.pending");
        let mut file = OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&pending)?;
        file.write_all(&bytes)?;
        file.sync_all()?;
        drop(file);
        std::fs::rename(pending, self.base.with_extension("capture-settings"))
            .context("Cannot replace capture settings; previous and pending files retained")
    }
}

/// Applies Windows capture exclusion only to the supplied live native window.
#[cfg(target_os = "windows")]
pub fn apply(window: &impl raw_window_handle::HasWindowHandle, prevent: bool) -> Result<()> {
    use raw_window_handle::RawWindowHandle;
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        SetWindowDisplayAffinity, WDA_EXCLUDEFROMCAPTURE, WDA_NONE,
    };
    let RawWindowHandle::Win32(handle) = window.window_handle()?.as_raw() else {
        anyhow::bail!("Expected a Windows capture settings window");
    };
    // SAFETY: the borrowed handle is live; Windows checks process ownership and top-level scope.
    if unsafe {
        SetWindowDisplayAffinity(
            handle.hwnd.get() as _,
            if prevent {
                WDA_EXCLUDEFROMCAPTURE
            } else {
                WDA_NONE
            },
        )
    } == 0
    {
        return Err(std::io::Error::last_os_error())
            .context("Cannot apply Windows capture preference");
    }
    Ok(())
}
