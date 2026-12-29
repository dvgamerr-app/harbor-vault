//! Desktop-wide presentation preferences, separate from account and vault records.
use anyhow::{Context, Result, ensure};
use fs2::FileExt;
use serde::{Deserialize, Serialize};
use std::{
    fs::{File, OpenOptions},
    io::Read,
    path::PathBuf,
};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum CopyMode {
    #[default]
    Combined,
    Quick,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ThemeChoice {
    #[default]
    System,
    Light,
    Dark,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Preferences {
    version: u32,
    pub copy_buttons: CopyMode,
    #[serde(default)]
    pub theme: ThemeChoice,
    /// Steps away from 100%.
    #[serde(default)]
    pub zoom: i8,
    #[serde(default)]
    pub always_on_top: bool,
    #[serde(default = "shown")]
    pub website_icons: bool,
    /// A code of [`crate::locale::LANGUAGES`]; empty follows the system.
    #[serde(default)]
    pub language: String,
}
fn shown() -> bool {
    true
}
impl Default for Preferences {
    fn default() -> Self {
        Self {
            version: 1,
            copy_buttons: CopyMode::default(),
            theme: ThemeChoice::default(),
            zoom: 0,
            always_on_top: false,
            website_icons: true,
            language: String::new(),
        }
    }
}
impl Preferences {
    /// Two steps enlarge everything by a fifth.
    pub const ZOOM_STEPS: std::ops::RangeInclusive<i8> = -4..=6;

    pub fn scale(&self) -> f32 {
        1.2f32.powf(f32::from(self.zoom) / 2.)
    }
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
    fn read(&self) -> Result<Option<Preferences>> {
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
        let record: Preferences =
            serde_json::from_slice(&bytes).context("Invalid appearance settings")?;
        ensure!(
            record.version == 1,
            "Unsupported appearance settings version"
        );
        ensure!(
            Preferences::ZOOM_STEPS.contains(&record.zoom),
            "Unsupported zoom"
        );
        Ok(Some(record))
    }
    pub fn load(&self) -> Result<Preferences> {
        let _lock = self.lock()?;
        Ok(self.read()?.unwrap_or_default())
    }
    pub fn save(&self, preferences: &Preferences) -> Result<()> {
        let _lock = self.lock()?;
        if self.read()?.as_ref() == Some(preferences) {
            return Ok(());
        }
        let bytes = serde_json::to_vec(preferences)?;
        let pending = self.base.with_extension("appearance-settings.pending");
        crate::atomic_file::replace(
            &pending,
            &self.base.with_extension("appearance-settings"),
            &bytes,
        )
        .context("Cannot replace appearance settings; previous data retained")
    }
}
