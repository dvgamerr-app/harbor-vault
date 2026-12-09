//! Windows user-bound protection shared by scoped authentication stores.
use anyhow::Result;
#[cfg(target_os = "windows")]
use anyhow::{Context, ensure};
use zeroize::Zeroizing;
#[cfg(target_os = "windows")]
const MAX_FILE: usize = 256 * 1024;
pub(crate) use platform::{open, seal};
#[cfg(target_os = "windows")]
mod platform {
    use super::*;
    use windows_sys::Win32::{
        Foundation::LocalFree,
        Security::Cryptography::{
            CRYPT_INTEGER_BLOB, CRYPTPROTECT_UI_FORBIDDEN, CryptProtectData, CryptUnprotectData,
        },
    };
    use zeroize::Zeroize;
    struct NativeBlob(CRYPT_INTEGER_BLOB);
    impl Drop for NativeBlob {
        fn drop(&mut self) {
            if !self.0.pbData.is_null() {
                // SAFETY: DPAPI owns this complete allocation until LocalFree; wipe before releasing it.
                unsafe {
                    std::slice::from_raw_parts_mut(self.0.pbData, self.0.cbData as usize).zeroize();
                    LocalFree(self.0.pbData.cast());
                }
            }
        }
    }
    fn blob(bytes: &[u8]) -> Result<CRYPT_INTEGER_BLOB> {
        Ok(CRYPT_INTEGER_BLOB {
            cbData: u32::try_from(bytes.len()).context("DPAPI input is too large")?,
            pbData: bytes.as_ptr().cast_mut(),
        })
    }
    fn output(value: &NativeBlob) -> Result<Zeroizing<Vec<u8>>> {
        ensure!(
            !value.0.pbData.is_null() && value.0.cbData > 0 && value.0.cbData as usize <= MAX_FILE,
            "Invalid DPAPI output size"
        );
        // SAFETY: a successful DPAPI call allocated cbData bytes, retained by NativeBlob through this copy.
        Ok(Zeroizing::new(
            unsafe { std::slice::from_raw_parts(value.0.pbData, value.0.cbData as usize) }.to_vec(),
        ))
    }
    pub(crate) fn seal(bytes: &[u8], entropy: &[u8]) -> Result<Zeroizing<Vec<u8>>> {
        let input = blob(bytes)?;
        let entropy = blob(entropy)?;
        let mut out = NativeBlob(CRYPT_INTEGER_BLOB::default());
        // SAFETY: input/entropy stay live and unmodified; optional prompt/reserved/description are null; output is exclusive.
        let ok = unsafe {
            CryptProtectData(
                &input,
                std::ptr::null(),
                &entropy,
                std::ptr::null(),
                std::ptr::null(),
                CRYPTPROTECT_UI_FORBIDDEN,
                &mut out.0,
            )
        };
        if ok == 0 {
            return Err(std::io::Error::last_os_error())
                .context("Windows cannot protect device-bound secret");
        }
        output(&out)
    }
    pub(crate) fn open(bytes: &[u8], entropy: &[u8]) -> Result<Zeroizing<Vec<u8>>> {
        let input = blob(bytes)?;
        let entropy = blob(entropy)?;
        let mut out = NativeBlob(CRYPT_INTEGER_BLOB::default());
        // SAFETY: input/entropy stay live; no UI, description allocation or reserved pointers; output is exclusive.
        let ok = unsafe {
            CryptUnprotectData(
                &input,
                std::ptr::null_mut(),
                &entropy,
                std::ptr::null(),
                std::ptr::null(),
                CRYPTPROTECT_UI_FORBIDDEN,
                &mut out.0,
            )
        };
        if ok == 0 {
            return Err(std::io::Error::last_os_error())
                .context("Windows cannot open device-bound secret");
        }
        output(&out)
    }
}
#[cfg(not(target_os = "windows"))]
mod platform {
    use super::*;
    pub(crate) fn seal(_: &[u8], _: &[u8]) -> Result<Zeroizing<Vec<u8>>> {
        anyhow::bail!("Device-bound storage is unavailable on this platform")
    }
    pub(crate) fn open(_: &[u8], _: &[u8]) -> Result<Zeroizing<Vec<u8>>> {
        anyhow::bail!("Device-bound storage is unavailable on this platform")
    }
}
