//! Non-secret native window geometry, separate from vault and account preferences.
use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize};
use std::{
    fs,
    io::{Read, Write},
    path::{Path, PathBuf},
};

const MAX_BYTES: usize = 4096;

/// Shares window placement across application builds without moving vault data.
pub fn application_path() -> Result<PathBuf> {
    let root = std::env::var_os("LOCALAPPDATA").context("LOCALAPPDATA is unavailable")?;
    let directory = PathBuf::from(root).join("Harbor Vault");
    ensure!(directory.is_absolute(), "LOCALAPPDATA must be absolute");
    fs::create_dir_all(&directory).context("Cannot create window settings directory")?;
    Ok(directory.join("harbor.vault"))
}

/// Copies legacy placement only when no shared placement has been recorded.
pub fn migrate_legacy(base: &Path, legacy: &Path) -> Result<()> {
    if load(base)?.is_none()
        && let Some(state) = load(legacy)?
    {
        save(base, state)?;
    }
    Ok(())
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Geometry {
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
    pub maximized: bool,
}
impl Geometry {
    pub fn validate(self) -> Result<Self> {
        ensure!(
            self.width > 0 && self.height > 0,
            "Window size must be positive"
        );
        ensure!(
            i32::try_from(self.width)
                .ok()
                .and_then(|width| self.x.checked_add(width))
                .is_some()
                && i32::try_from(self.height)
                    .ok()
                    .and_then(|height| self.y.checked_add(height))
                    .is_some(),
            "Window geometry overflows"
        );
        Ok(self)
    }

    /// Keeps reachable saved bounds; disconnected or hidden titlebars return to the fallback display.
    pub fn visible_on(self, areas: &[[i32; 4]], fallback: [i32; 4]) -> Result<Self> {
        self.validate()?;
        ensure!(
            fallback[2] > fallback[0] && fallback[3] > fallback[1],
            "Invalid display work area"
        );
        let reachable = areas.iter().any(|area| {
            let horizontal = (i64::from(self.x) + i64::from(self.width)).min(i64::from(area[2]))
                - i64::from(self.x).max(i64::from(area[0]));
            let vertical = (i64::from(self.y) + 32).min(i64::from(area[3]))
                - i64::from(self.y).max(i64::from(area[1]));
            horizontal >= i64::from(self.width.min(80)) && vertical >= 24
        });
        if reachable {
            return Ok(self);
        }
        let width = self.width.min(u32::try_from(
            i64::from(fallback[2]) - i64::from(fallback[0]),
        )?);
        let height = self.height.min(u32::try_from(
            i64::from(fallback[3]) - i64::from(fallback[1]),
        )?);
        Ok(Self {
            x: i32::try_from(
                i64::from(fallback[0])
                    + (i64::from(fallback[2]) - i64::from(fallback[0]) - i64::from(width)) / 2,
            )?,
            y: i32::try_from(
                i64::from(fallback[1])
                    + (i64::from(fallback[3]) - i64::from(fallback[1]) - i64::from(height)) / 2,
            )?,
            width,
            height,
            ..self
        })
    }
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Record {
    version: u32,
    geometry: Geometry,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    monitor: Option<Monitor>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Monitor {
    pub name: String,
    pub work_x: i32,
    pub work_y: i32,
}
impl Monitor {
    fn validate(&self) -> Result<()> {
        ensure!(
            !self.name.is_empty()
                && self.name.len() <= 128
                && !self.name.chars().any(char::is_control),
            "Invalid saved monitor name"
        );
        Ok(())
    }

    pub fn relocate(&self, geometry: Geometry, work_origin: [i32; 2]) -> Result<Geometry> {
        self.validate()?;
        Geometry {
            x: i32::try_from(
                i64::from(geometry.x) - i64::from(self.work_x) + i64::from(work_origin[0]),
            )?,
            y: i32::try_from(
                i64::from(geometry.y) - i64::from(self.work_y) + i64::from(work_origin[1]),
            )?,
            ..geometry
        }
        .validate()
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WindowState {
    pub geometry: Geometry,
    pub monitor: Option<Monitor>,
}

pub fn load(base: &Path) -> Result<Option<WindowState>> {
    ensure!(
        !base
            .with_extension("window-settings.pending")
            .try_exists()?,
        "Window settings have a pending update; existing files retained"
    );
    let file = match fs::File::open(base.with_extension("window-settings")) {
        Ok(file) => file,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(error.into()),
    };
    let mut bytes = Vec::new();
    file.take(MAX_BYTES as u64 + 1).read_to_end(&mut bytes)?;
    ensure!(
        bytes.len() <= MAX_BYTES,
        "Window settings exceed their size limit"
    );
    let record: Record = serde_json::from_slice(&bytes).context("Invalid window settings")?;
    ensure!(record.version == 1, "Unsupported window settings version");
    if let Some(monitor) = &record.monitor {
        monitor.validate()?;
    }
    Ok(Some(WindowState {
        geometry: record.geometry.validate()?,
        monitor: record.monitor,
    }))
}

pub fn save(base: &Path, state: WindowState) -> Result<()> {
    let previous = load(base).context("Previous window settings retained")?;
    if let Some(monitor) = &state.monitor {
        monitor.validate()?;
    }
    state.geometry.validate()?;
    if previous.as_ref() == Some(&state) {
        return Ok(());
    }
    let bytes = serde_json::to_vec(&Record {
        version: 1,
        geometry: state.geometry.validate()?,
        monitor: state.monitor,
    })?;
    ensure!(
        bytes.len() <= MAX_BYTES,
        "Window settings exceed their size limit"
    );
    let pending = base.with_extension("window-settings.pending");
    let mut options = fs::OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    let mut file = options
        .open(&pending)
        .context("Cannot save window settings; previous pending file retained")?;
    file.write_all(&bytes)?;
    file.sync_all()?;
    drop(file);
    fs::rename(&pending, base.with_extension("window-settings"))
        .context("Cannot replace window settings; previous and pending files retained")
}
