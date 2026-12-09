//! Account-scoped clipboard preferences and ownership deadlines.
use crate::account_state::{self, ActiveAccount};
use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize};
use std::{
    fs,
    io::{Read, Write},
    path::Path,
    time::{Duration, Instant},
};
use zeroize::Zeroizing;

const MAX_BYTES: usize = 65536;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Delay {
    Never,
    TenSeconds,
    TwentySeconds,
    ThirtySeconds,
    OneMinute,
    TwoMinutes,
    #[default]
    FiveMinutes,
}
impl Delay {
    pub const ALL: [Self; 7] = [
        Self::Never,
        Self::TenSeconds,
        Self::TwentySeconds,
        Self::ThirtySeconds,
        Self::OneMinute,
        Self::TwoMinutes,
        Self::FiveMinutes,
    ];
    pub fn label(self) -> &'static str {
        match self {
            Self::Never => "Never",
            Self::TenSeconds => "10 seconds",
            Self::TwentySeconds => "20 seconds",
            Self::ThirtySeconds => "30 seconds",
            Self::OneMinute => "1 minute",
            Self::TwoMinutes => "2 minutes",
            Self::FiveMinutes => "5 minutes",
        }
    }
    pub fn duration(self) -> Option<Duration> {
        let seconds = match self {
            Self::Never => return None,
            Self::TenSeconds => 10,
            Self::TwentySeconds => 20,
            Self::ThirtySeconds => 30,
            Self::OneMinute => 60,
            Self::TwoMinutes => 120,
            Self::FiveMinutes => 300,
        };
        Some(Duration::from_secs(seconds))
    }
}

pub struct OwnedCopy {
    value: Zeroizing<String>,
    deadline: Option<Instant>,
}
impl OwnedCopy {
    pub fn new(value: Zeroizing<String>, delay: Delay, now: Instant) -> Self {
        Self {
            value,
            deadline: delay.duration().map(|duration| now + duration),
        }
    }
    pub fn matches(&self, value: Option<&str>) -> bool {
        value == Some(self.value.as_str())
    }
    pub fn expired(&self, now: Instant) -> bool {
        self.deadline.is_some_and(|deadline| now >= deadline)
    }
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Entry {
    account: ActiveAccount,
    delay: Delay,
    #[serde(default, rename = "minimizeOnCopy", skip_serializing_if = "is_false")]
    minimize_on_copy: bool,
}
fn is_false(value: &bool) -> bool {
    !value
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Options {
    pub delay: Delay,
    pub minimize_on_copy: bool,
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Preferences {
    version: u32,
    accounts: Vec<Entry>,
}

fn read(base: &Path) -> Result<Preferences> {
    let file = match fs::File::open(base.with_extension("clipboard-settings")) {
        Ok(file) => file,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            return Ok(Preferences {
                version: 1,
                accounts: Vec::new(),
            });
        }
        Err(error) => return Err(error.into()),
    };
    let mut bytes = Vec::new();
    file.take(MAX_BYTES as u64 + 1).read_to_end(&mut bytes)?;
    ensure!(
        bytes.len() <= MAX_BYTES,
        "Clipboard settings exceed their size limit"
    );
    let preferences: Preferences =
        serde_json::from_slice(&bytes).context("Invalid clipboard settings")?;
    ensure!(
        preferences.version == 1,
        "Unsupported clipboard settings version"
    );
    for (index, entry) in preferences.accounts.iter().enumerate() {
        ensure!(
            account_state::normalize(&entry.account)? == entry.account,
            "Clipboard account identity is not canonical"
        );
        ensure!(
            !preferences.accounts[..index]
                .iter()
                .any(|other| other.account == entry.account),
            "Duplicate clipboard account settings"
        );
    }
    Ok(preferences)
}

pub fn load(base: &Path, account: &ActiveAccount) -> Result<Delay> {
    Ok(load_options(base, account)?.delay)
}

pub fn load_options(base: &Path, account: &ActiveAccount) -> Result<Options> {
    let account = account_state::normalize(account)?;
    Ok(read(base)?
        .accounts
        .into_iter()
        .find(|entry| entry.account == account)
        .map_or_else(Options::default, |entry| Options {
            delay: entry.delay,
            minimize_on_copy: entry.minimize_on_copy,
        }))
}

pub fn save(base: &Path, account: &ActiveAccount, delay: Delay) -> Result<()> {
    update(base, account, |entry| entry.delay = delay)
}

pub fn save_options(base: &Path, account: &ActiveAccount, options: Options) -> Result<()> {
    update(base, account, |entry| {
        entry.delay = options.delay;
        entry.minimize_on_copy = options.minimize_on_copy;
    })
}

fn update(base: &Path, account: &ActiveAccount, edit: impl FnOnce(&mut Entry)) -> Result<()> {
    let account = account_state::normalize(account)?;
    let mut preferences = read(base).context("Previous clipboard settings were retained")?;
    let entry = match preferences
        .accounts
        .iter_mut()
        .find(|entry| entry.account == account)
    {
        Some(entry) => entry,
        None => {
            preferences.accounts.push(Entry {
                account,
                delay: Delay::default(),
                minimize_on_copy: false,
            });
            preferences
                .accounts
                .last_mut()
                .expect("Just inserted account")
        }
    };
    edit(entry);
    let bytes = serde_json::to_vec(&preferences)?;
    ensure!(
        bytes.len() <= MAX_BYTES,
        "Clipboard settings exceed their size limit"
    );
    let path = base.with_extension("clipboard-settings");
    let pending = base.with_extension("clipboard-settings.pending");
    let mut options = fs::OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    let mut file = options
        .open(&pending)
        .context("Cannot save clipboard settings; previous pending file retained")?;
    file.write_all(&bytes)?;
    file.sync_all()?;
    drop(file);
    fs::rename(&pending, &path)
        .context("Cannot replace clipboard settings; previous and pending files retained")?;
    Ok(())
}
