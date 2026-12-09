//! Numeric session timeout values and portable account preferences.
use crate::account_state::{self, ActiveAccount};
use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize};
use std::{
    fs,
    io::{Read, Write},
    path::Path,
    time::Duration,
};

const MAX_BYTES: usize = 65536;
pub const PRESETS: [(u64, &str); 7] = [
    (0, "Immediately"),
    (1, "1 minute"),
    (5, "5 minutes"),
    (15, "15 minutes"),
    (30, "30 minutes"),
    (60, "1 hour"),
    (240, "4 hours"),
];

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "u64", into = "u64")]
pub struct Timeout(u64);
impl Default for Timeout {
    fn default() -> Self {
        Self(5)
    }
}
impl TryFrom<u64> for Timeout {
    type Error = anyhow::Error;
    fn try_from(minutes: u64) -> Result<Self> {
        ensure!(
            minutes.checked_mul(60).is_some(),
            "Session timeout is too large"
        );
        Ok(Self(minutes))
    }
}
impl From<Timeout> for u64 {
    fn from(value: Timeout) -> Self {
        value.0
    }
}
impl Timeout {
    pub fn custom(hours: &str, minutes: &str) -> Result<Self> {
        let hours = hours
            .trim()
            .parse::<u64>()
            .context("Hours must be a nonnegative whole number")?;
        let minutes = minutes
            .trim()
            .parse::<u64>()
            .context("Minutes must be a whole number from 0 to 59")?;
        ensure!(minutes <= 59, "Minutes must be from 0 to 59");
        let total = hours
            .checked_mul(60)
            .and_then(|hours| hours.checked_add(minutes))
            .context("Session timeout is too large")?;
        ensure!(total > 0, "Custom timeout must be at least 1 minute");
        Self::try_from(total)
    }
    pub fn parts(self) -> (u64, u64) {
        (self.0 / 60, self.0 % 60)
    }
    pub fn expired(self, idle: Duration, focused: bool) -> bool {
        !focused && idle >= Duration::from_secs(self.0 * 60)
    }
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Entry {
    account: ActiveAccount,
    timeout: Timeout,
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Preferences {
    version: u32,
    accounts: Vec<Entry>,
}

fn read(base: &Path) -> Result<Preferences> {
    let file = match fs::File::open(base.with_extension("session-settings")) {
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
        "Session settings exceed their size limit"
    );
    let preferences: Preferences =
        serde_json::from_slice(&bytes).context("Invalid session settings")?;
    ensure!(
        preferences.version == 1,
        "Unsupported session settings version"
    );
    for (index, entry) in preferences.accounts.iter().enumerate() {
        ensure!(
            account_state::normalize(&entry.account)? == entry.account,
            "Session account identity is not canonical"
        );
        ensure!(
            !preferences.accounts[..index]
                .iter()
                .any(|old| old.account == entry.account),
            "Duplicate session account settings"
        );
    }
    Ok(preferences)
}
pub fn load(base: &Path, account: &ActiveAccount) -> Result<Timeout> {
    let account = account_state::normalize(account)?;
    Ok(read(base)?
        .accounts
        .into_iter()
        .find(|entry| entry.account == account)
        .map_or_else(Timeout::default, |entry| entry.timeout))
}
pub fn save(base: &Path, account: &ActiveAccount, timeout: Timeout) -> Result<()> {
    let account = account_state::normalize(account)?;
    let mut preferences = read(base).context("Previous session settings retained")?;
    match preferences
        .accounts
        .iter_mut()
        .find(|entry| entry.account == account)
    {
        Some(entry) => entry.timeout = timeout,
        None => preferences.accounts.push(Entry { account, timeout }),
    }
    let bytes = serde_json::to_vec(&preferences)?;
    ensure!(
        bytes.len() <= MAX_BYTES,
        "Session settings exceed their size limit"
    );
    let path = base.with_extension("session-settings");
    let pending = base.with_extension("session-settings.pending");
    let mut options = fs::OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    let mut file = options
        .open(&pending)
        .context("Cannot save session settings; previous pending file retained")?;
    file.write_all(&bytes)?;
    file.sync_all()?;
    drop(file);
    fs::rename(&pending, &path)
        .context("Cannot replace session settings; previous and pending files retained")?;
    Ok(())
}
