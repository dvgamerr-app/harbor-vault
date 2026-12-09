//! Bounded account activity order; contains identities without authentication material.
use crate::{
    account_state::{self, ActiveAccount},
    server::SavedAccount,
};
use anyhow::{Context, Result, ensure};
use fs2::FileExt;
use serde::{Deserialize, Serialize};
use std::{
    fs::{self, File, OpenOptions},
    io::{Read, Write},
    path::Path,
};
const MAX_BYTES: usize = 16384;
const MAX_ENTRIES: usize = 128;
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Record {
    version: u32,
    accounts: Vec<SavedAccount>,
}
fn locked(base: &Path) -> Result<File> {
    let file = OpenOptions::new()
        .create(true)
        .truncate(false)
        .read(true)
        .write(true)
        .open(base.with_extension("account-order.lock"))?;
    file.lock_exclusive()
        .context("Cannot lock account activity order")?;
    Ok(file)
}
fn read(base: &Path) -> Result<Vec<SavedAccount>> {
    ensure!(
        !base.with_extension("account-order.pending").try_exists()?,
        "Account activity order has a pending update"
    );
    let file = match File::open(base.with_extension("account-order")) {
        Ok(file) => file,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(error) => return Err(error.into()),
    };
    let mut bytes = Vec::new();
    file.take(MAX_BYTES as u64 + 1).read_to_end(&mut bytes)?;
    ensure!(
        bytes.len() <= MAX_BYTES,
        "Account activity order exceeds its size limit"
    );
    let record: Record =
        serde_json::from_slice(&bytes).context("Invalid account activity order")?;
    ensure!(
        record.version == 1 && record.accounts.len() <= MAX_ENTRIES,
        "Unsupported account activity order"
    );
    for (index, account) in record.accounts.iter().enumerate() {
        ensure!(
            account_state::normalize(&ActiveAccount::Saved(account.clone()))?
                == ActiveAccount::Saved(account.clone()),
            "Account activity identity is not canonical"
        );
        ensure!(
            !record.accounts[..index].contains(account),
            "Duplicate account activity identity"
        );
    }
    Ok(record.accounts)
}
pub(crate) fn sort(base: &Path, accounts: &mut [SavedAccount]) -> Result<()> {
    let _lock = locked(base)?;
    let order = read(base)?;
    accounts.sort_by_key(|account| {
        order
            .iter()
            .position(|known| known == account)
            .unwrap_or(usize::MAX)
    });
    Ok(())
}
pub(crate) fn remember(base: &Path, account: &SavedAccount, known: &[SavedAccount]) -> Result<()> {
    let _lock = locked(base)?;
    let mut accounts = read(base)?;
    accounts.retain(|entry| entry != account && known.contains(entry));
    accounts.insert(0, account.clone());
    ensure!(
        accounts.len() <= MAX_ENTRIES,
        "Too many account activity entries"
    );
    let bytes = serde_json::to_vec(&Record {
        version: 1,
        accounts,
    })?;
    ensure!(
        bytes.len() <= MAX_BYTES,
        "Account activity order exceeds its size limit"
    );
    let pending = base.with_extension("account-order.pending");
    let mut file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&pending)
        .context("Cannot stage account activity; existing data retained")?;
    file.write_all(&bytes)?;
    file.sync_all()?;
    drop(file);
    fs::rename(pending, base.with_extension("account-order"))
        .context("Cannot replace account activity; existing and pending files retained")
}
