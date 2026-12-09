//! Desktop-wide presentation preferences, separate from account and vault records.
use anyhow::{Context, Result, ensure};
use fs2::FileExt;
use serde::{Deserialize, Serialize};
use std::{
    fs::{File, OpenOptions},
    io::{Read, Write},
    path::PathBuf,
};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum CopyMode {
    #[default]
    Combined,
    Quick,
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Record {
    version: u32,
    copy_buttons: CopyMode,
}

#[derive(Debug)]
pub struct Store {
    base: PathBuf,
}
impl Store {
    pub fn new(base: PathBuf) -> Result<Self> {
        ensure!(
            base.is_absolute(),
            "Appearance settings path must be absolute"
        );
        Ok(Self { base })
    }
    fn lock(&self) -> Result<File> {
        let file = OpenOptions::new()
            .create(true)
            .truncate(false)
            .read(true)
            .write(true)
            .open(self.base.with_extension("appearance-settings.lock"))?;
        file.lock_exclusive()
            .context("Cannot lock appearance settings")?;
        Ok(file)
    }
    fn read(&self) -> Result<Option<CopyMode>> {
        ensure!(
            !self
                .base
                .with_extension("appearance-settings.pending")
                .try_exists()?,
            "Appearance settings have a pending update; existing files retained"
        );
        let file = match File::open(self.base.with_extension("appearance-settings")) {
            Ok(file) => file,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
            Err(error) => return Err(error.into()),
        };
        let mut bytes = Vec::new();
        file.take(4097).read_to_end(&mut bytes)?;
        ensure!(
            bytes.len() <= 4096,
            "Appearance settings exceed their size limit"
        );
        let record: Record =
            serde_json::from_slice(&bytes).context("Invalid appearance settings")?;
        ensure!(
            record.version == 1,
            "Unsupported appearance settings version"
        );
        Ok(Some(record.copy_buttons))
    }
    pub fn load(&self) -> Result<CopyMode> {
        let _lock = self.lock()?;
        Ok(self.read()?.unwrap_or_default())
    }
    pub fn save(&self, mode: CopyMode) -> Result<()> {
        let _lock = self.lock()?;
        if self.read()? == Some(mode) {
            return Ok(());
        }
        let bytes = serde_json::to_vec(&Record {
            version: 1,
            copy_buttons: mode,
        })?;
        let pending = self.base.with_extension("appearance-settings.pending");
        let mut file = OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&pending)?;
        file.write_all(&bytes)?;
        file.sync_all()?;
        drop(file);
        std::fs::rename(pending, self.base.with_extension("appearance-settings"))
            .context("Cannot replace appearance settings; previous and pending files retained")
    }
}
