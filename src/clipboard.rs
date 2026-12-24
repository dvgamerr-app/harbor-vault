//! Account-scoped clipboard preferences and ownership deadlines.
use crate::account_state::{self, ActiveAccount};
use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize};
use std::{
    fs,
    io::Read,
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
    crate::atomic_file::replace(&pending, &path, &bytes)
        .context("Cannot replace clipboard settings; previous data retained")?;
    Ok(())
}

/// Copies text that Windows keeps out of clipboard history and cloud sync.
///
/// # Errors
/// Fails when another program holds the clipboard or it refuses the text.
#[cfg(target_os = "windows")]
pub fn write_private(text: &str) -> Result<()> {
    use windows_sys::Win32::{
        Foundation::GlobalFree,
        System::{
            DataExchange::{
                CloseClipboard, EmptyClipboard, OpenClipboard, RegisterClipboardFormatW,
                SetClipboardData,
            },
            Memory::{GMEM_MOVEABLE, GlobalAlloc, GlobalLock, GlobalUnlock},
        },
    };
    const CF_UNICODETEXT: u32 = 13;
    struct Open;
    impl Drop for Open {
        fn drop(&mut self) {
            // SAFETY: this guard exists only while this thread has the clipboard open.
            unsafe { CloseClipboard() };
        }
    }
    fn set(format: u32, bytes: &[u8]) -> Result<()> {
        ensure!(format != 0, "Cannot register a clipboard format");
        // SAFETY: the allocation is as long as the copy, and the clipboard owns it on success.
        unsafe {
            let memory = GlobalAlloc(GMEM_MOVEABLE, bytes.len());
            let target = if memory.is_null() {
                std::ptr::null_mut()
            } else {
                GlobalLock(memory)
            };
            if target.is_null() {
                GlobalFree(memory);
                anyhow::bail!("Out of memory");
            }
            std::ptr::copy_nonoverlapping(bytes.as_ptr(), target.cast(), bytes.len());
            GlobalUnlock(memory);
            if SetClipboardData(format, memory).is_null() {
                let error = std::io::Error::last_os_error();
                GlobalFree(memory);
                return Err(error).context("Windows refused the clipboard text");
            }
        }
        Ok(())
    }
    fn named(name: &str) -> u32 {
        let name: Vec<u16> = name.encode_utf16().chain([0]).collect();
        // SAFETY: the name is NUL-terminated and outlives the call.
        unsafe { RegisterClipboardFormatW(name.as_ptr()) }
    }
    let text: Zeroizing<Vec<u8>> = Zeroizing::new(
        text.encode_utf16()
            .chain([0])
            .flat_map(u16::to_ne_bytes)
            .collect(),
    );
    // Other programs hold the clipboard for moments at a time.
    let mut tries = 0;
    // SAFETY: a null window is allowed; the guard below closes the clipboard.
    while unsafe { OpenClipboard(std::ptr::null_mut()) } == 0 {
        tries += 1;
        ensure!(tries < 10, "Another program is using the clipboard");
        std::thread::sleep(Duration::from_millis(5));
    }
    let _open = Open;
    // SAFETY: this thread has the clipboard open.
    ensure!(
        unsafe { EmptyClipboard() } != 0,
        "Cannot clear the clipboard"
    );
    let no = 0u32.to_ne_bytes();
    set(named("ExcludeClipboardContentFromMonitorProcessing"), &no)?;
    set(named("CanIncludeInClipboardHistory"), &no)?;
    set(named("CanUploadToCloudClipboard"), &no)?;
    set(CF_UNICODETEXT, &text)
}
