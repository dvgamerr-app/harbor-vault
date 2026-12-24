//! Whole-file replacement that a failed or interrupted write cannot block.
use anyhow::{Context, Result};
use std::{fs, io::Write, path::Path};

/// Writes `bytes` to `pending`, then renames it over `path`.
///
/// `path` always holds a complete older or newer file, so a leftover `pending` is discarded.
pub(crate) fn replace(pending: &Path, path: &Path, bytes: &[u8]) -> Result<()> {
    match fs::remove_file(pending) {
        Err(error) if error.kind() != std::io::ErrorKind::NotFound => {
            return Err(error).context("Cannot discard an interrupted write");
        }
        _ => {}
    }
    let mut options = fs::OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    #[cfg(windows)]
    {
        use std::os::windows::fs::OpenOptionsExt;
        // Another process cannot discard or rename this file while it is being written.
        options.share_mode(0);
    }
    let mut file = options.open(pending)?;
    let result = file.write_all(bytes).and_then(|()| file.sync_all());
    drop(file);
    if let Err(error) = result.and_then(|()| fs::rename(pending, path)) {
        // The next write discards it again if this fails.
        let _ = fs::remove_file(pending);
        return Err(error.into());
    }
    Ok(())
}
