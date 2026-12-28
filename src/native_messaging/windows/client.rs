//! Identifies the program at the other end of a local named pipe.
use anyhow::{Context, Result, ensure};
use std::{
    ffi::OsString,
    io,
    os::windows::{
        ffi::OsStringExt,
        io::{AsRawHandle, FromRawHandle, OwnedHandle},
    },
    path::{Path, PathBuf},
};
use tokio::net::windows::named_pipe::NamedPipeServer;
use windows_sys::Win32::System::{
    Pipes::GetNamedPipeClientProcessId,
    Threading::{OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION, QueryFullProcessImageNameW},
};

/// Accepts only a client that runs `program`. This keeps other programs off the pipe, but it is not
/// a boundary against malware of the same user, which can start `program` itself.
pub(super) fn ensure_program(pipe: &NamedPipeServer, program: &Path) -> Result<()> {
    let client = client_program(pipe)?;
    ensure!(
        client.canonicalize()? == program.canonicalize()?,
        "{} is not {}",
        client.display(),
        program.display()
    );
    Ok(())
}

pub(crate) fn client_program(pipe: &NamedPipeServer) -> Result<PathBuf> {
    let mut id = 0;
    // SAFETY: the pipe handle is open and id is writable.
    ensure!(
        unsafe { GetNamedPipeClientProcessId(pipe.as_raw_handle(), &mut id) } != 0,
        "Cannot identify the client: {}",
        io::Error::last_os_error()
    );
    // SAFETY: this call takes no pointers.
    let process = unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, id) };
    ensure!(
        !process.is_null(),
        "Cannot inspect the client: {}",
        io::Error::last_os_error()
    );
    // SAFETY: OpenProcess returned a newly owned handle.
    let process = unsafe { OwnedHandle::from_raw_handle(process) };
    let mut name = vec![0; 32768];
    let mut length = u32::try_from(name.len())?;
    // SAFETY: name has room for length UTF-16 units, and the process handle is open.
    ensure!(
        unsafe {
            QueryFullProcessImageNameW(process.as_raw_handle(), 0, name.as_mut_ptr(), &mut length)
        } != 0,
        "Cannot read the client's program: {}",
        io::Error::last_os_error()
    );
    let name = name
        .get(..length as usize)
        .context("Invalid client program path")?;
    Ok(OsString::from_wide(name).into())
}
