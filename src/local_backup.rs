//! Daily encrypted copies of the local vault file.
use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize};
use std::{
    fs::{self, File},
    io::Read,
    path::{Path, PathBuf},
};

const MAX_BYTES: usize = 65536;
/// Days with a copy that are kept.
const KEEP: usize = 14;

#[derive(Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Settings {
    folder: Option<PathBuf>,
}

/// The folder with the copies: the chosen one, or `harbor.backups` beside the vault.
///
/// # Errors
/// Fails when the saved choice cannot be read.
pub fn folder(base: &Path) -> Result<PathBuf> {
    let settings = match File::open(base.with_extension("backup-settings")) {
        Ok(file) => {
            let mut bytes = Vec::new();
            file.take(MAX_BYTES as u64 + 1)
                .read_to_end(&mut bytes)
                .context("Cannot read backup settings")?;
            ensure!(bytes.len() <= MAX_BYTES, "Backup settings are too large");
            serde_json::from_slice(&bytes).context("Invalid backup settings")?
        }
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Settings::default(),
        Err(error) => return Err(error).context("Cannot read backup settings"),
    };
    Ok(settings
        .folder
        .unwrap_or_else(|| base.with_extension("backups")))
}

/// Makes a copy in another folder and keeps later ones there; the copies made so far stay where
/// they are. Nothing is removed, so a failure costs no copies; call [`remove_old`] afterwards.
///
/// # Errors
/// Fails when the copy or the choice cannot be saved; the folder in use then stays.
pub(crate) fn set_folder(base: &Path, tag: &str, folder: &Path) -> Result<()> {
    write_to(folder, base, tag)?;
    let bytes = serde_json::to_vec(&Settings {
        folder: Some(folder.to_owned()),
    })?;
    crate::atomic_file::replace(
        &base.with_extension("backup-settings.pending"),
        &base.with_extension("backup-settings"),
        &bytes,
    )
    .context("Cannot save the backup folder")
}

/// Replaces today's copy with the current vault file, then removes the oldest days.
///
/// `tag` tells vaults apart that share a folder, so none replaces or removes another's copies.
/// Call this only when the file is known to be good: just opened or just written.
///
/// # Errors
/// Fails when the vault cannot be copied; earlier days are then kept.
pub(crate) fn write(base: &Path, tag: &str) -> Result<()> {
    let folder = folder(base)?;
    write_to(&folder, base, tag)?;
    remove_old(&folder, tag)
}

fn write_to(folder: &Path, base: &Path, tag: &str) -> Result<()> {
    fs::create_dir_all(folder).context("Cannot create the backup folder")?;
    let bytes = fs::read(base).context("Cannot read the vault")?;
    let name = format!(
        "harbor-{tag}-{}.vault",
        chrono::Local::now().format("%Y-%m-%d")
    );
    crate::atomic_file::replace(
        &folder.join(format!("{name}.pending")),
        &folder.join(name),
        &bytes,
    )
    .context("Cannot write the backup")
}

/// Removes the copies of one vault that are past the days to keep.
///
/// # Errors
/// Fails when the folder cannot be listed or a copy cannot be removed.
pub(crate) fn remove_old(folder: &Path, tag: &str) -> Result<()> {
    let prefix = format!("harbor-{tag}-");
    let mut copies = Vec::new();
    for entry in fs::read_dir(folder).context("Cannot list the backups")? {
        let name = entry.context("Cannot list the backups")?.file_name();
        if let Some(name) = name.to_str()
            && let Some(date) = name
                .strip_prefix(&prefix)
                .and_then(|rest| rest.strip_suffix(".vault"))
            && chrono::NaiveDate::parse_from_str(date, "%Y-%m-%d").is_ok()
        {
            copies.push(name.to_owned());
        }
    }
    // The names end in the date, so they sort by age.
    copies.sort();
    for name in copies.iter().rev().skip(KEEP) {
        fs::remove_file(folder.join(name)).context("Cannot remove an old backup")?;
    }
    Ok(())
}
