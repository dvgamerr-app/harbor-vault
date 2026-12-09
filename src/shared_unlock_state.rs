//! Non-secret account-bound sharing preferences and persisted SDK lock timestamps.
use crate::server::{Endpoints, SavedAccount};
use anyhow::{Context, Result, ensure};
use fs2::FileExt;
use serde::{Deserialize, Serialize};
use std::{
    fs,
    io::{Read, Write},
    path::{Path, PathBuf},
};

const MAX_BYTES: usize = 8192;
// JavaScript's source driver serializes millisecond timestamps as safe integers.
const MAX_TIMESTAMP: u64 = (1_u64 << 53) - 1;

/// Source sharing defaults; Desktop participation does not depend on allow-desktop.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Settings {
    pub allow_sharing_unlock_state_with_desktop: bool,
    pub unlock_sharing_disabled: bool,
}

/// A fresh disk snapshot; no user key, device key or authentication proof is stored.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct State {
    pub settings: Settings,
    pub last_manual_lock: Option<u64>,
}

#[derive(Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Binding {
    account: SavedAccount,
    subject: String,
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Record {
    version: u32,
    binding: Binding,
    state: State,
}

fn path(base: &Path, account: &SavedAccount) -> Result<PathBuf> {
    let endpoints = Endpoints::new(&account.address)?;
    ensure!(
        &SavedAccount::from_endpoints(&endpoints, &account.email)? == account,
        "Sharing account identity is not canonical"
    );
    let cache = crate::server_cache::account_path(base, &endpoints, &account.email)?;
    Ok(base.with_extension("shared-unlock").join(
        cache
            .file_name()
            .context("Invalid sharing account filename")?,
    ))
}
fn locked(path: &Path) -> Result<fs::File> {
    fs::create_dir_all(path.parent().context("Missing sharing directory")?)?;
    let mut options = fs::OpenOptions::new();
    options.read(true).write(true).create(true).truncate(false);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    let file = options.open(path.with_extension("lock"))?;
    file.lock_exclusive().context("Cannot lock sharing state")?;
    Ok(file)
}

/// Keeps settings separate from device trust, and reloads state on every operation.
#[derive(Debug)]
pub struct Store {
    path: PathBuf,
    binding: Binding,
}
impl Store {
    /// Binds to a canonical authenticated account and its source UUID subject.
    /// # Errors
    /// Rejects malformed subjects and non-canonical account identities.
    pub fn new(base: &Path, account: &SavedAccount, subject: &str) -> Result<Self> {
        let _: bitwarden_core::UserId = subject.parse().context("Invalid sharing subject")?;
        Ok(Self {
            path: path(base, account)?,
            binding: Binding {
                account: account.clone(),
                subject: subject.into(),
            },
        })
    }
    fn read(&self) -> Result<Option<State>> {
        let file = match fs::File::open(&self.path) {
            Ok(file) => file,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
            Err(error) => return Err(error.into()),
        };
        let mut bytes = Vec::new();
        file.take(MAX_BYTES as u64 + 1).read_to_end(&mut bytes)?;
        ensure!(
            bytes.len() <= MAX_BYTES,
            "Sharing state exceeds its size limit"
        );
        let record: Record =
            serde_json::from_slice(&bytes).map_err(|_| anyhow::anyhow!("Invalid sharing state"))?;
        ensure!(
            record.version == 1 && record.binding == self.binding,
            "Sharing state identity or version changed"
        );
        ensure!(
            record
                .state
                .last_manual_lock
                .is_none_or(|at| at <= MAX_TIMESTAMP),
            "Invalid sharing lock timestamp"
        );
        Ok(Some(record.state))
    }
    /// Reads the persisted value without a memory cache; missing records use source defaults.
    /// # Errors
    /// Retains and reports corrupt, oversized, mismatched or unreadable records.
    pub fn state(&self) -> Result<State> {
        Ok(self.read()?.unwrap_or_default())
    }
    pub(crate) fn complete_state(&self) -> Result<State> {
        let _lock = locked(&self.path)?;
        ensure!(
            !self.path.with_extension("pending").try_exists()?,
            "Sharing state has an incomplete pending update"
        );
        self.state()
    }
    fn update(&self, change: impl FnOnce(&mut State)) -> Result<()> {
        let _lock = locked(&self.path)?;
        let previous = self.read()?;
        let mut state = previous.unwrap_or_default();
        change(&mut state);
        if previous == Some(state) {
            return Ok(());
        }
        let bytes = serde_json::to_vec(&Record {
            version: 1,
            binding: Binding {
                account: self.binding.account.clone(),
                subject: self.binding.subject.clone(),
            },
            state,
        })?;
        ensure!(
            bytes.len() <= MAX_BYTES,
            "Sharing state exceeds its size limit"
        );
        let pending = self.path.with_extension("pending");
        let mut options = fs::OpenOptions::new();
        options.write(true).create_new(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            options.mode(0o600);
        }
        let mut file = options
            .open(&pending)
            .context("Cannot save sharing state; previous and pending records retained")?;
        file.write_all(&bytes)?;
        file.sync_all()?;
        drop(file);
        fs::rename(pending, &self.path)
            .context("Cannot replace sharing state; previous and pending records retained")
    }
    /// Writes source settings, preserving the most recently persisted lock timestamp.
    /// # Errors
    /// Reports existing record validation, locking and atomic-write failures.
    pub fn set_settings(&self, settings: Settings) -> Result<()> {
        self.update(|state| state.settings = settings)
    }
    /// Persists a TDE proceed choice; unchecked also clears desktop sharing permission.
    /// # Errors
    /// Reports storage failures before the caller proceeds to approval or key creation.
    pub fn persist_trust_choice(&self, choice: crate::sso::DeviceTrustChoice) -> Result<()> {
        self.update(|state| {
            state.settings.unlock_sharing_disabled =
                choice == crate::sso::DeviceTrustChoice::NotThisDevice;
            if state.settings.unlock_sharing_disabled {
                state.settings.allow_sharing_unlock_state_with_desktop = false;
            }
        })
    }
    /// Stores the SDK's manual or received lock timestamp before its lock callback runs.
    /// # Errors
    /// Rejects timestamps outside the source JavaScript integer range and storage failures.
    pub fn set_last_manual_lock(&self, at: u64) -> Result<()> {
        ensure!(at <= MAX_TIMESTAMP, "Invalid sharing lock timestamp");
        self.update(|state| state.last_manual_lock = Some(at))
    }
}

/// Clears one account's settings and lock state on logout, retaining device trust.
/// # Errors
/// Reports identity, locking or deletion failures so logout can retain its retry route.
pub fn forget(base: &Path, account: &SavedAccount) -> Result<()> {
    let path = path(base, account)?;
    if !path
        .parent()
        .context("Missing sharing directory")?
        .try_exists()?
    {
        return Ok(());
    }
    let _lock = locked(&path)?;
    for path in [path.with_extension("pending"), path] {
        match fs::remove_file(path) {
            Ok(()) => {}
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
            Err(error) => return Err(error.into()),
        }
    }
    Ok(())
}
