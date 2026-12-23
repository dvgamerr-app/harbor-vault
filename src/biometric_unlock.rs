//! Windows Hello unlock of a saved server account.
//!
//! Hello signs a random per-enrollment challenge; the hash of that signature encrypts the user key.
//! There is deliberately no yes/no consent path: without a Hello signature the stored data is useless.
use crate::{
    desktop::DesktopVault,
    pin_unlock::{
        UnlockMode, UnlockStatus, read_record, record_path, remove_files, saved_account, unwrap,
        wrap, write_record,
    },
    server::{SavedAccount, Session},
};
use anyhow::{Context, Result, ensure};
use base64::{Engine, engine::general_purpose::STANDARD};
use rand::{RngCore, rngs::OsRng};
use serde::{Deserialize, Serialize};
use std::{
    collections::BTreeMap,
    path::{Path, PathBuf},
    sync::{Mutex, MutexGuard, PoisonError},
};
use zeroize::Zeroizing;

const KIND: &str = "hello-unlock";
const KEY_LABEL: &[u8] = b"harbor-hello-user-key-v1";
const PRF_LABEL: &[u8] = b"harbor-hello-signature-v1";

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Record {
    account: SavedAccount,
    mode: UnlockMode,
    challenge: String,
    /// The user key under the signature hash; only persistent mode writes it to disk.
    sealed_key: Option<String>,
    /// The signature hash under the user key, so a master-password unlock can rebuild memory.
    sealed_signature: Option<String>,
}

/// Wrapped user keys of the memory-only mode, keyed by the account's record path.
static MEMORY: Mutex<BTreeMap<PathBuf, String>> = Mutex::new(BTreeMap::new());

fn memory() -> MutexGuard<'static, BTreeMap<PathBuf, String>> {
    MEMORY.lock().unwrap_or_else(PoisonError::into_inner)
}

fn read(base: &Path, account: &SavedAccount) -> Result<(PathBuf, Option<Record>)> {
    let path = record_path(base, account, KIND)?;
    let record: Option<Record> = read_record(&path, account, KIND)?;
    ensure!(
        record
            .as_ref()
            .is_none_or(|record| record.account == *account),
        "Windows Hello data belongs to another account"
    );
    Ok((path, record))
}

/// Reports whether Windows can create Hello-protected keys for this user. Never shows a prompt.
///
/// # Errors
/// Reports Windows Runtime failures.
#[cfg(target_os = "windows")]
pub fn hello_available() -> Result<bool> {
    use windows::Security::Credentials::KeyCredentialManager;
    KeyCredentialManager::IsSupportedAsync()
        .and_then(|operation| operation.get())
        .context("Cannot query Windows Hello")
}

/// Windows Hello does not exist on this platform.
///
/// # Errors
/// Never fails.
#[cfg(not(target_os = "windows"))]
pub fn hello_available() -> Result<bool> {
    Ok(false)
}

/// Shows the Windows Hello prompt and hashes the deterministic signature over `challenge`.
#[cfg(target_os = "windows")]
fn sign(challenge: &[u8]) -> Result<Zeroizing<Vec<u8>>> {
    use sha2::{Digest, Sha256};
    use std::sync::atomic::{AtomicBool, Ordering};
    use windows::{
        Security::{
            Credentials::{KeyCredentialCreationOption, KeyCredentialManager, KeyCredentialStatus},
            Cryptography::CryptographicBuffer,
        },
        core::{Array, h},
    };
    use windows_sys::Win32::UI::WindowsAndMessaging::{FindWindowA, SetForegroundWindow};

    let done = AtomicBool::new(false);
    std::thread::scope(|scope| {
        // The Hello prompt opens behind the caller and fails unless it is brought forward.
        scope.spawn(|| {
            while !done.load(Ordering::Relaxed) {
                // SAFETY: the class name is NUL-terminated and a returned handle is only focused.
                unsafe {
                    let prompt = FindWindowA(
                        c"Credential Dialog Xaml Host".as_ptr().cast(),
                        std::ptr::null(),
                    );
                    if !prompt.is_null() {
                        SetForegroundWindow(prompt);
                    }
                }
                std::thread::sleep(std::time::Duration::from_millis(500));
            }
        });
        let result = (|| -> Result<Zeroizing<Vec<u8>>> {
            let name = h!("HarborVaultHello");
            let mut found = KeyCredentialManager::RequestCreateAsync(
                name,
                KeyCredentialCreationOption::FailIfExists,
            )?
            .get()?;
            if found.Status()? == KeyCredentialStatus::CredentialAlreadyExists {
                found = KeyCredentialManager::OpenAsync(name)?.get()?;
            }
            ensure!(
                found.Status()? == KeyCredentialStatus::Success,
                "Windows Hello key is unavailable"
            );
            let signature = found
                .Credential()?
                .RequestSignAsync(&CryptographicBuffer::CreateFromByteArray(challenge)?)?
                .get()?;
            ensure!(
                signature.Status()? == KeyCredentialStatus::Success,
                "Windows Hello was cancelled or failed"
            );
            let mut bytes = Array::<u8>::new();
            CryptographicBuffer::CopyToByteArray(&signature.Result()?, &mut bytes)?;
            let hash = Zeroizing::new(Sha256::digest(&*bytes).to_vec());
            zeroize::Zeroize::zeroize(&mut *bytes);
            Ok(hash)
        })();
        done.store(true, Ordering::Relaxed);
        result
    })
}

#[cfg(not(target_os = "windows"))]
fn sign(_: &[u8]) -> Result<Zeroizing<Vec<u8>>> {
    anyhow::bail!("Windows Hello is unavailable on this platform")
}

fn status(base: &Path, account: &SavedAccount) -> Result<UnlockStatus> {
    let (path, record) = read(base, account)?;
    Ok(match record {
        None => UnlockStatus::Disabled,
        Some(record) if record.sealed_key.is_some() || memory().contains_key(&path) => {
            UnlockStatus::Available(record.mode)
        }
        Some(record) => UnlockStatus::NeedsMasterPassword(record.mode),
    })
}

fn enable(base: &Path, session: &Session, mode: UnlockMode) -> Result<()> {
    let account = session.saved_account()?;
    // Reading first reports corrupt or pending data instead of replacing it.
    let (path, _) = read(base, &account)?;
    let mut challenge = [0; 16];
    OsRng.fill_bytes(&mut challenge);
    let signature = sign(&challenge)?;
    let key = session.copy_account_key();
    let sealed = wrap(&signature, KEY_LABEL, &key)?;
    let persistent = mode == UnlockMode::Persistent;
    let record = Record {
        account: account.clone(),
        mode,
        challenge: STANDARD.encode(challenge),
        sealed_key: persistent.then(|| sealed.clone()),
        sealed_signature: if persistent {
            None
        } else {
            Some(wrap(&key, PRF_LABEL, &signature)?)
        },
    };
    write_record(&path, &account, KIND, &record)?;
    if persistent {
        memory().remove(&path);
    } else {
        memory().insert(path, sealed);
    }
    Ok(())
}

fn release(base: &Path, account: &SavedAccount) -> Result<Zeroizing<Vec<u8>>> {
    let (path, record) = read(base, account)?;
    let record = record.context("Windows Hello unlock is not set up for this account")?;
    let sealed = record
        .sealed_key
        .or_else(|| memory().get(&path).cloned())
        .context("Unlock with your master password once before using Windows Hello")?;
    let signature = sign(&STANDARD.decode(record.challenge)?)?;
    unwrap(&signature, KEY_LABEL, &sealed)
}

/// After a successful unlock in this process, restores the memory-only key without a prompt.
pub(crate) fn rearm(base: &Path, session: &Session) -> Result<()> {
    let (path, Some(record)) = read(base, &session.saved_account()?)? else {
        return Ok(());
    };
    if let Some(sealed) = &record.sealed_signature
        && !memory().contains_key(&path)
    {
        let key = session.copy_account_key();
        let signature = unwrap(&key, PRF_LABEL, sealed)?;
        let sealed = wrap(&signature, KEY_LABEL, &key)?;
        memory().insert(path, sealed);
    }
    Ok(())
}

/// Removes the account's Hello data; the Windows key is shared by accounts and stays.
pub(crate) fn forget(base: &Path, account: &SavedAccount) -> Result<()> {
    let path = record_path(base, account, KIND)?;
    memory().remove(&path);
    remove_files(&[path.clone(), path.with_extension("pending")])
}

impl DesktopVault {
    /// # Errors
    /// Reports invalid accounts and corrupt or pending Windows Hello data.
    pub fn hello_status(&self, address: &str, email: &str) -> Result<UnlockStatus> {
        status(self.path(), &saved_account(address, email)?)
    }

    /// Shows Windows Hello and enrolls the open server account. Call on a worker thread.
    ///
    /// # Errors
    /// Requires an open account with an offline cache; reports cancelled or unavailable Hello.
    pub fn enable_hello(&self, mode: UnlockMode) -> Result<()> {
        enable(self.path(), self.quick_unlock_session()?, mode)
    }

    /// Shows Windows Hello and unlocks the saved encrypted vault offline. Call on a worker thread.
    ///
    /// # Errors
    /// Reports cancelled Hello, missing enrollment, stale keys and cache failures.
    pub fn unlock_with_hello(&mut self, address: &str, email: &str) -> Result<()> {
        let account = saved_account(address, email)?;
        self.open_saved(address, email, |base| {
            let key = release(base, &account)?;
            Session::unlock_with_user_key(base, address, email, &key).context(
                "Cannot open the saved vault with Windows Hello; unlock with your master password and enable it again",
            )
        })
    }

    /// Removes the open account's Windows Hello data, including corrupt or pending files.
    ///
    /// # Errors
    /// Requires an open server account and reports file removal failures.
    pub fn disable_hello(&self) -> Result<()> {
        forget(self.path(), &self.server_session()?.saved_account()?)
    }
}
