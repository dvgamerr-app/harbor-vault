//! Registry IO is confined here; protocol, permission and manifest logic remain separate.
use super::{Browser, Hive, Registry, View};
use anyhow::{Context, Result, ensure};
use std::{io, ptr};
use windows_sys::Win32::{
    Foundation::{ERROR_FILE_NOT_FOUND, ERROR_MORE_DATA, ERROR_PATH_NOT_FOUND, ERROR_SUCCESS},
    Globalization::{CSTR_EQUAL, CompareStringOrdinal},
    System::Registry::{
        HKEY, HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, KEY_QUERY_VALUE, KEY_SET_VALUE,
        KEY_WOW64_32KEY, KEY_WOW64_64KEY, REG_OPTION_NON_VOLATILE, REG_SZ, RRF_RT_REG_SZ,
        RRF_SUBKEY_WOW6432KEY, RRF_SUBKEY_WOW6464KEY, RegCloseKey, RegCreateKeyExW, RegGetValueW,
        RegSetValueExW,
    },
};
const MAX_UNITS: usize = 32768;
pub(super) fn wide_path(value: &str) -> Result<Vec<u16>> {
    let mut wide = value.encode_utf16().collect::<Vec<_>>();
    ensure!(
        !wide.contains(&0) && wide.len() < MAX_UNITS,
        "Invalid browser host registry string"
    );
    wide.push(0);
    Ok(wide)
}
pub(super) fn same_path(left: &str, right: &str) -> Result<bool> {
    let left = wide_path(&left.replace('/', "\\"))?;
    let right = wide_path(&right.replace('/', "\\"))?;
    // SAFETY: Both buffers are valid UTF-16 with explicitly bounded lengths excluding their NUL.
    let result = unsafe {
        CompareStringOrdinal(
            left.as_ptr(),
            (left.len() - 1) as i32,
            right.as_ptr(),
            (right.len() - 1) as i32,
            1,
        )
    };
    ensure!(result != 0, "Cannot compare browser manifest paths");
    Ok(result == CSTR_EQUAL)
}
pub(super) struct WindowsRegistry;
impl Registry for WindowsRegistry {
    fn read(&self, hive: Hive, view: View, browser: Browser) -> Result<Option<String>> {
        read_value(
            match hive {
                Hive::User => HKEY_CURRENT_USER,
                Hive::Machine => HKEY_LOCAL_MACHINE,
            },
            Some(browser.key),
            view,
        )
    }
    fn write_user(&mut self, view: View, browser: Browser, manifest: &str) -> Result<()> {
        for hive in [Hive::User, Hive::Machine] {
            for observed in [View::Bits32, View::Bits64] {
                if let Some(current) = self.read(hive, observed, browser)? {
                    ensure!(
                        same_path(&current, manifest)?,
                        "Browser registration changed to another app; it was retained"
                    );
                }
            }
        }
        let subkey = wide_path(browser.key)?;
        let mut handle = ptr::null_mut();
        let access = KEY_QUERY_VALUE
            | KEY_SET_VALUE
            | match view {
                View::Bits32 => KEY_WOW64_32KEY,
                View::Bits64 => KEY_WOW64_64KEY,
            };
        // SAFETY: The path and output handle live for the call; only the fixed HKCU leaf is opened.
        let status = unsafe {
            RegCreateKeyExW(
                HKEY_CURRENT_USER,
                subkey.as_ptr(),
                0,
                ptr::null(),
                REG_OPTION_NON_VOLATILE,
                access,
                ptr::null(),
                &mut handle,
                ptr::null_mut(),
            )
        };
        ensure!(
            status == ERROR_SUCCESS,
            "Cannot open browser host registration: {}",
            io::Error::from_raw_os_error(status as i32)
        );
        let key = Key(handle);
        if let Some(current) = read_value(key.0, None, view)? {
            ensure!(
                same_path(&current, manifest)?,
                "Browser registration changed to another app; it was retained"
            );
        }
        let value = wide_path(manifest)?;
        // SAFETY: The owned key permits setting values; data includes its UTF-16 terminator.
        let status = unsafe {
            RegSetValueExW(
                key.0,
                ptr::null(),
                0,
                REG_SZ,
                value.as_ptr().cast(),
                (value.len() * 2) as u32,
            )
        };
        ensure!(
            status == ERROR_SUCCESS,
            "Cannot save browser host registration: {}",
            io::Error::from_raw_os_error(status as i32)
        );
        Ok(())
    }
}
struct Key(HKEY);
impl Drop for Key {
    fn drop(&mut self) {
        // SAFETY: This wrapper owns the successful RegCreateKeyExW handle exactly once.
        let status = unsafe { RegCloseKey(self.0) };
        if status != ERROR_SUCCESS {
            eprintln!(
                "Cannot close browser host registry handle: {}",
                io::Error::from_raw_os_error(status as i32)
            );
        }
    }
}
fn read_value(root: HKEY, subkey: Option<&str>, view: View) -> Result<Option<String>> {
    let subkey = subkey.map(wide_path).transpose()?;
    let subkey = subkey.as_ref().map_or(ptr::null(), |v| v.as_ptr());
    let flags = RRF_RT_REG_SZ
        | if subkey.is_null() {
            0
        } else {
            match view {
                View::Bits32 => RRF_SUBKEY_WOW6432KEY,
                View::Bits64 => RRF_SUBKEY_WOW6464KEY,
            }
        };
    for _ in 0..4 {
        let mut bytes = 0u32;
        // SAFETY: This first query requests only the bounded value's required size.
        let status = unsafe {
            RegGetValueW(
                root,
                subkey,
                ptr::null(),
                flags,
                ptr::null_mut(),
                ptr::null_mut(),
                &mut bytes,
            )
        };
        if matches!(status, ERROR_FILE_NOT_FOUND | ERROR_PATH_NOT_FOUND) {
            return Ok(None);
        }
        ensure!(
            status == ERROR_SUCCESS,
            "Cannot inspect browser host registry value: {}",
            io::Error::from_raw_os_error(status as i32)
        );
        ensure!(
            bytes.is_multiple_of(2) && (bytes as usize) / 2 <= MAX_UNITS,
            "Browser host registry value exceeds its size limit"
        );
        let mut value = vec![0u16; (bytes as usize / 2 + 1).min(MAX_UNITS)];
        bytes = (value.len() * 2) as u32;
        // SAFETY: The writable buffer covers bytes; no expansion or non-string value is accepted.
        let status = unsafe {
            RegGetValueW(
                root,
                subkey,
                ptr::null(),
                flags,
                ptr::null_mut(),
                value.as_mut_ptr().cast(),
                &mut bytes,
            )
        };
        if status == ERROR_MORE_DATA {
            continue;
        }
        if matches!(status, ERROR_FILE_NOT_FOUND | ERROR_PATH_NOT_FOUND) {
            return Ok(None);
        }
        ensure!(
            status == ERROR_SUCCESS,
            "Cannot read browser host registry value: {}",
            io::Error::from_raw_os_error(status as i32)
        );
        return decode_value(value, bytes).map(Some);
    }
    anyhow::bail!("Browser host registration kept changing; no replacement was made")
}

fn decode_value(mut value: Vec<u16>, bytes: u32) -> Result<String> {
    ensure!(
        value.len() <= MAX_UNITS
            && bytes.is_multiple_of(2)
            && bytes as usize <= value.len() * 2
            && bytes > 0,
        "Invalid browser host registry value size"
    );
    value.truncate(bytes as usize / 2);
    ensure!(
        value.pop() == Some(0) && !value.contains(&0),
        "Invalid browser host registry string"
    );
    String::from_utf16(&value).context("Browser manifest path is not valid Unicode")
}
