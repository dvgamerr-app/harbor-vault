//! Current-user-only, non-inheritable security attributes for local named pipes.
use anyhow::{Context, Result, ensure};
use std::{
    ffi::c_void,
    io, mem,
    os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle},
    ptr,
};
use tokio::net::windows::named_pipe::{NamedPipeServer, ServerOptions};
use windows_sys::Win32::{
    Foundation::{ERROR_INSUFFICIENT_BUFFER, LocalFree},
    Security::{
        Authorization::{
            ConvertSidToStringSidW, ConvertStringSecurityDescriptorToSecurityDescriptorW,
        },
        GetTokenInformation, SECURITY_ATTRIBUTES, TOKEN_QUERY, TOKEN_USER, TokenUser,
    },
    System::Threading::{GetCurrentProcess, OpenProcessToken},
};

struct Local(*mut c_void);
impl Drop for Local {
    fn drop(&mut self) {
        // SAFETY: these pointers are allocated by the Windows LocalAlloc-family conversion APIs.
        unsafe {
            LocalFree(self.0);
        }
    }
}
pub(super) struct Security {
    words: Vec<usize>,
}
impl Security {
    pub(super) fn current_user() -> Result<Self> {
        let mut token = ptr::null_mut();
        // SAFETY: the process pseudo-handle is valid and token points to writable handle storage.
        ensure!(
            unsafe { OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token) } != 0,
            "Cannot inspect IPC user: {}",
            io::Error::last_os_error()
        );
        // SAFETY: OpenProcessToken returned a newly owned handle.
        let token = unsafe { OwnedHandle::from_raw_handle(token) };
        let mut needed = 0;
        // SAFETY: a null, zero-length buffer queries the required token-information size.
        let queried = unsafe {
            GetTokenInformation(
                token.as_raw_handle(),
                TokenUser,
                ptr::null_mut(),
                0,
                &mut needed,
            )
        };
        ensure!(
            queried == 0
                && io::Error::last_os_error().raw_os_error()
                    == Some(ERROR_INSUFFICIENT_BUFFER as i32),
            "Cannot size IPC user information"
        );
        ensure!(
            needed as usize >= mem::size_of::<TOKEN_USER>() && needed <= 65536,
            "Invalid IPC user information size"
        );
        let mut user = vec![0usize; (needed as usize).div_ceil(mem::size_of::<usize>())];
        // SAFETY: the aligned buffer has at least the byte count returned by the preceding query.
        ensure!(
            unsafe {
                GetTokenInformation(
                    token.as_raw_handle(),
                    TokenUser,
                    user.as_mut_ptr().cast(),
                    needed,
                    &mut needed,
                )
            } != 0,
            "Cannot read IPC user: {}",
            io::Error::last_os_error()
        );
        // SAFETY: a successful TokenUser query initialized this aligned TOKEN_USER and its SID.
        let sid = unsafe { (*(user.as_ptr().cast::<TOKEN_USER>())).User.Sid };
        let mut text = ptr::null_mut();
        // SAFETY: sid remains backed by user; text receives a LocalFree-owned, terminated string.
        ensure!(
            unsafe { ConvertSidToStringSidW(sid, &mut text) } != 0,
            "Cannot encode IPC user: {}",
            io::Error::last_os_error()
        );
        let text_guard = Local(text.cast());
        let mut length = 0;
        // SAFETY: a successful conversion guarantees a null-terminated SID string.
        while unsafe { *text.add(length) } != 0 {
            length += 1;
        }
        // SAFETY: the conversion owns length readable UTF-16 units until text_guard is dropped.
        let sid = String::from_utf16(unsafe { std::slice::from_raw_parts(text, length) })
            .context("Invalid IPC user SID")?;
        drop(text_guard);
        let sddl: Vec<u16> = format!("D:P(A;;GA;;;{sid})")
            .encode_utf16()
            .chain(Some(0))
            .collect();
        let mut descriptor = ptr::null_mut();
        let mut size = 0;
        // SAFETY: sddl is terminated and output pointers are writable for this synchronous call.
        ensure!(
            unsafe {
                ConvertStringSecurityDescriptorToSecurityDescriptorW(
                    sddl.as_ptr(),
                    1,
                    &mut descriptor,
                    &mut size,
                )
            } != 0,
            "Cannot protect IPC pipe: {}",
            io::Error::last_os_error()
        );
        let descriptor_guard = Local(descriptor);
        ensure!(
            size > 0 && size <= 65536,
            "Invalid IPC security descriptor size"
        );
        let mut words = vec![0usize; (size as usize).div_ceil(mem::size_of::<usize>())];
        // SAFETY: both allocations cover size bytes; usize backing preserves descriptor alignment.
        unsafe {
            ptr::copy_nonoverlapping(
                descriptor.cast::<u8>(),
                words.as_mut_ptr().cast(),
                size as usize,
            );
        }
        drop(descriptor_guard);
        Ok(Self { words })
    }
    pub(super) fn create(&self, name: &str, first: bool) -> Result<NamedPipeServer> {
        let mut attributes = SECURITY_ATTRIBUTES {
            nLength: mem::size_of::<SECURITY_ATTRIBUTES>() as u32,
            lpSecurityDescriptor: self.words.as_ptr().cast_mut().cast(),
            bInheritHandle: 0,
        };
        // SAFETY: the aligned self-relative descriptor and attributes remain valid for CreateNamedPipe.
        unsafe {
            ServerOptions::new()
                .first_pipe_instance(first)
                .reject_remote_clients(true)
                .create_with_security_attributes_raw(
                    name,
                    (&mut attributes as *mut SECURITY_ATTRIBUTES).cast(),
                )
        }
        .context("Cannot listen on the protected native pipe")
    }
}
