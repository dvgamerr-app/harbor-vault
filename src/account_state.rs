//! Startup identity metadata; never an authentication or decrypted-session record.
use crate::server::SavedAccount;
use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize};
use std::{
    fs,
    io::{Read, Write},
    path::Path,
};

const MAX_BYTES: usize = 8192;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum ActiveAccount {
    // The struct variant makes Serde reject unknown local-account fields.
    Local {},
    Saved(SavedAccount),
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Preferences {
    version: u32,
    active: Option<ActiveAccount>,
}

pub(crate) fn normalize(active: &ActiveAccount) -> Result<ActiveAccount> {
    Ok(match active {
        ActiveAccount::Local {} => ActiveAccount::Local {},
        ActiveAccount::Saved(account) => ActiveAccount::Saved(SavedAccount::from_endpoints(
            &crate::server::Endpoints::new(&account.address)?,
            &account.email,
        )?),
    })
}

pub fn load(base: &Path) -> Result<Option<ActiveAccount>> {
    let file = match fs::File::open(base.with_extension("preferences")) {
        Ok(file) => file,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(error.into()),
    };
    let mut bytes = Vec::new();
    file.take(MAX_BYTES as u64 + 1).read_to_end(&mut bytes)?;
    ensure!(
        bytes.len() <= MAX_BYTES,
        "Startup account settings exceed their size limit"
    );
    let preferences: Preferences = serde_json::from_slice(&bytes)
        .map_err(|_| anyhow::anyhow!("Invalid startup account settings"))?;
    ensure!(
        preferences.version == 1,
        "Unsupported startup account settings version"
    );
    if let Some(active) = &preferences.active {
        ensure!(
            &normalize(active)? == active,
            "Startup account identity is not canonical"
        );
    }
    Ok(preferences.active)
}

pub fn save(base: &Path, active: Option<&ActiveAccount>) -> Result<()> {
    load(base).context("Previous startup settings could not be validated; kept unchanged")?;
    let active = active.map(normalize).transpose()?;
    let bytes = serde_json::to_vec(&Preferences { version: 1, active })?;
    ensure!(
        bytes.len() <= MAX_BYTES,
        "Startup account settings exceed their size limit"
    );
    let path = base.with_extension("preferences");
    let pending = path.with_extension("preferences.pending");
    let mut options = fs::OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    let mut file = options
        .open(&pending)
        .context("Cannot remember account; previous pending startup settings were retained")?;
    file.write_all(&bytes)?;
    file.sync_all()?;
    drop(file);
    fs::rename(&pending, &path)
        .context("Cannot replace startup settings; previous and pending files were retained")?;
    Ok(())
}

pub fn resolve(
    active: Option<ActiveAccount>,
    accounts: &[SavedAccount],
    local_exists: bool,
) -> Option<ActiveAccount> {
    match active {
        None => None,
        Some(ActiveAccount::Local {}) if local_exists => Some(ActiveAccount::Local {}),
        Some(ActiveAccount::Saved(account)) if accounts.contains(&account) => {
            Some(ActiveAccount::Saved(account))
        }
        Some(_) => accounts
            .first()
            .cloned()
            .map(ActiveAccount::Saved)
            .or_else(|| local_exists.then_some(ActiveAccount::Local {})),
    }
}
