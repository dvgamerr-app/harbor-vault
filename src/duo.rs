//! Duo two-step sign-in: the browser returns its result through a `bitwarden://` link, which
//! this app handles only while it waits for one.
use crate::{login_challenge::LoginControl, password_prelogin::property, server::Endpoints};
use anyhow::{Context, Result, ensure};
use reqwest::Url;
use serde_json::Value;
use std::time::Instant;
use zeroize::Zeroizing;

/// Opens Duo in the browser and waits for its answer: the `twoFactorToken` value.
///
/// # Errors
/// Reports a server that cannot reach Duo, cancellation, expiry and foreign answers.
pub(crate) fn token(
    provider: &Value,
    endpoints: &Endpoints,
    control: &LoginControl,
    expires: Instant,
) -> Result<Zeroizing<String>> {
    let address = property(provider, "AuthUrl").as_str().filter(|url| !url.is_empty()).context(
        "The server could not reach Duo. Try again later or choose another two-step login method",
    )?;
    let duo = Url::parse(address).context("Invalid Duo address")?;
    ensure!(duo.scheme() == "https", "Invalid Duo address");
    let state = duo
        .query_pairs()
        .find(|(name, _)| name == "state")
        .map(|(_, value)| Zeroizing::new(value.into_owned()))
        .context("Invalid Duo address")?;
    let message = r#"{"title":"You successfully logged in","message":"You may close this window","isCountdown":false}"#;
    let page = Url::parse_with_params(
        &format!("{}/duo-redirect-connector.html", endpoints.web_vault()?),
        [("duoFramelessUrl", address), ("handOffMessage", message)],
    )?;
    let link = platform::wait("Duo", page.as_str(), || {
        control.check()?;
        ensure!(
            Instant::now() < expires,
            "Login session expired. Sign in again"
        );
        Ok(())
    })?;
    answer(&link, &state)
}

fn answer(link: &str, state: &str) -> Result<Zeroizing<String>> {
    let link = Url::parse(link).map_err(|_| anyhow::anyhow!("Invalid answer from Duo"))?;
    let get = |key: &str| {
        link.query_pairs()
            .find(|(name, _)| name == key)
            .map(|(_, value)| Zeroizing::new(value.into_owned()))
            .filter(|value| !value.is_empty() && value.len() <= 8192)
            .context("Invalid answer from Duo")
    };
    let code = get("code")?;
    // An answer to another attempt must not finish this one.
    ensure!(
        link.host_str() == Some("duo-callback") && get("state")?.as_str() == state,
        "The answer from Duo belongs to another sign-in. Try again"
    );
    Ok(Zeroizing::new(format!("{}|{state}", code.as_str())))
}

/// Opens a page in the browser and waits for the `bitwarden://` link that ends its sign-in.
///
/// # Errors
/// Reports another app that owns the links, and whatever `alive` reports.
pub(crate) fn wait_for_link(
    service: &str,
    page: &str,
    alive: impl Fn() -> Result<()>,
) -> Result<Zeroizing<String>> {
    let link = platform::wait(service, page, alive)?;
    ensure!(
        link.starts_with("bitwarden://"),
        "The browser sent an invalid link"
    );
    Ok(link)
}

/// Passes a link that the browser opened to the instance that waits for it.
///
/// # Errors
/// Fails when no sign-in is waiting any more.
pub fn deliver(channel: &str, link: &str) -> Result<()> {
    ensure!(
        channel.len() <= 64 && channel.bytes().all(|byte| byte.is_ascii_alphanumeric()),
        "Invalid sign-in channel"
    );
    ensure!(
        link.starts_with("bitwarden://") && link.len() <= platform::MAX_LINK,
        "Invalid sign-in link"
    );
    platform::deliver(channel, link)
}

/// Gives the link type back to its previous app after a sign-in that was cut short. Another
/// running copy of this app that still waits for a link keeps it.
///
/// # Errors
/// Fails when the registry cannot be changed.
pub fn restore_links() -> Result<()> {
    if platform::waiting()? {
        return Ok(());
    }
    platform::restore()
}

#[cfg(target_os = "windows")]
mod platform {
    use super::*;
    use rand::{Rng, distributions::Alphanumeric, rngs::OsRng};
    use std::{io, io::Write, ptr, time::Duration};
    use tokio::{io::AsyncReadExt, net::windows::named_pipe::ServerOptions, time::timeout};
    use windows_sys::Win32::{
        Foundation::{
            ERROR_FILE_NOT_FOUND, ERROR_PATH_NOT_FOUND, ERROR_SEM_TIMEOUT, ERROR_SUCCESS,
        },
        System::Pipes::WaitNamedPipeW,
        System::Registry::{
            HKEY_CURRENT_USER, KEY_READ, REG_SZ, RRF_RT_REG_SZ, RegCloseKey, RegDeleteKeyValueW,
            RegDeleteTreeW, RegGetValueW, RegOpenKeyExW, RegSetKeyValueW,
        },
        UI::{
            Shell::{
                ASSOCF_IS_PROTOCOL, ASSOCSTR_COMMAND, ASSOCSTR_FRIENDLYAPPNAME, AssocQueryStringW,
                ShellExecuteW,
            },
            WindowsAndMessaging::SW_SHOWNORMAL,
        },
    };

    pub(super) const MAX_LINK: usize = 16 * 1024;
    const SCHEME: &str = r"Software\Classes\bitwarden";
    const COMMAND: &str = r"Software\Classes\bitwarden\shell\open\command";
    /// How to undo a registration: the previous command, that there was none, or the first key
    /// that was added.
    const UNDO: &str = "HarborVaultUndo";
    /// Exists while the protocol marker of the key is also this app's.
    const UNDO_MARKER: &str = "HarborVaultUndoMarker";
    const MARKER: &str = "URL Protocol";

    fn wide(text: &str) -> Vec<u16> {
        text.encode_utf16().chain([0]).collect()
    }

    fn pipe(channel: &str) -> String {
        format!(r"\\.\pipe\harbor-vault-duo-{channel}")
    }

    fn read(key: &str, name: &str) -> Result<Option<String>> {
        let mut text = vec![0u16; 4096];
        let mut bytes = (text.len() * 2) as u32;
        // SAFETY: the strings are terminated and `bytes` is the size of the buffer.
        let status = unsafe {
            RegGetValueW(
                HKEY_CURRENT_USER,
                wide(key).as_ptr(),
                wide(name).as_ptr(),
                RRF_RT_REG_SZ,
                ptr::null_mut(),
                text.as_mut_ptr().cast(),
                &mut bytes,
            )
        };
        match status {
            ERROR_SUCCESS => {
                text.truncate((bytes as usize / 2).saturating_sub(1));
                Ok(Some(String::from_utf16_lossy(&text)))
            }
            ERROR_FILE_NOT_FOUND | ERROR_PATH_NOT_FOUND => Ok(None),
            code => Err(io::Error::from_raw_os_error(code as i32))
                .context("Cannot read the app for bitwarden:// links"),
        }
    }

    fn check(status: u32) -> Result<()> {
        ensure!(
            matches!(
                status,
                ERROR_SUCCESS | ERROR_FILE_NOT_FOUND | ERROR_PATH_NOT_FOUND
            ),
            "Cannot change the app for bitwarden:// links: {}",
            io::Error::from_raw_os_error(status as i32)
        );
        Ok(())
    }

    fn write(key: &str, name: &str, value: &str) -> Result<()> {
        let value = wide(value);
        // SAFETY: the strings are terminated and the size is that of `value`.
        check(unsafe {
            RegSetKeyValueW(
                HKEY_CURRENT_USER,
                wide(key).as_ptr(),
                wide(name).as_ptr(),
                REG_SZ,
                value.as_ptr().cast(),
                (value.len() * 2) as u32,
            )
        })
    }

    fn exists(key: &str) -> Result<bool> {
        let mut found = ptr::null_mut();
        // SAFETY: the string is terminated; an opened key is closed below.
        let status = unsafe {
            RegOpenKeyExW(
                HKEY_CURRENT_USER,
                wide(key).as_ptr(),
                0,
                KEY_READ,
                &mut found,
            )
        };
        if status == ERROR_SUCCESS {
            // SAFETY: the key was just opened.
            unsafe { RegCloseKey(found) };
            return Ok(true);
        }
        check(status)?;
        Ok(false)
    }

    fn remove(key: &str, name: &str) -> Result<()> {
        // SAFETY: the strings are terminated.
        check(unsafe {
            RegDeleteKeyValueW(HKEY_CURRENT_USER, wide(key).as_ptr(), wide(name).as_ptr())
        })
    }

    /// Whether the app that the links open still waits for one.
    pub(super) fn waiting() -> Result<bool> {
        let command = read(COMMAND, "")?.unwrap_or_default();
        let Some(channel) = command
            .split_once(" --duo-callback ")
            .and_then(|(_, rest)| rest.split(' ').next())
        else {
            return Ok(false);
        };
        // SAFETY: the string is terminated. This looks for the pipe without connecting to it.
        let found = unsafe { WaitNamedPipeW(wide(&pipe(channel)).as_ptr(), 1) } != 0;
        Ok(found || io::Error::last_os_error().raw_os_error() == Some(ERROR_SEM_TIMEOUT as i32))
    }

    /// Another app may own part of the key, so only what this app added is taken away.
    pub(super) fn restore() -> Result<()> {
        let Some(undo) = read(SCHEME, UNDO)? else {
            return Ok(());
        };
        if let Some(command) = undo.strip_prefix("command:") {
            write(COMMAND, "", command)?;
        } else if undo == "none" {
            remove(COMMAND, "")?;
        } else if let Some(added) = undo.strip_prefix("added:")
            && COMMAND.starts_with(added)
            && added.starts_with(SCHEME)
        {
            // SAFETY: the string is terminated; this app created the key.
            check(unsafe { RegDeleteTreeW(HKEY_CURRENT_USER, wide(added).as_ptr()) })?;
        } else {
            anyhow::bail!("Invalid record of the previous app for bitwarden:// links");
        }
        if read(SCHEME, UNDO_MARKER)?.is_some() {
            remove(SCHEME, MARKER)?;
            remove(SCHEME, UNDO_MARKER)?;
        }
        remove(SCHEME, UNDO)
    }

    /// What Windows uses for the links now.
    fn association(what: i32) -> Option<String> {
        let mut text = [0u16; 2048];
        let mut length = text.len() as u32;
        // SAFETY: the strings are terminated and `length` is the size of the buffer.
        let status = unsafe {
            AssocQueryStringW(
                ASSOCF_IS_PROTOCOL,
                what,
                wide("bitwarden").as_ptr(),
                ptr::null(),
                text.as_mut_ptr(),
                &mut length,
            )
        };
        (status == 0)
            .then(|| String::from_utf16_lossy(&text[..(length as usize).saturating_sub(1)]))
    }

    /// Handles `bitwarden://` links until it is dropped.
    struct Handler;
    impl Handler {
        fn register(channel: &str) -> Result<Self> {
            restore()?;
            let program = std::env::current_exe().context("Cannot find the application")?;
            let program = program
                .to_str()
                .context("Application path is not Unicode")?;
            let mut added = None;
            for (end, _) in COMMAND.match_indices('\\').chain([(COMMAND.len(), "")]) {
                let key = &COMMAND[..end];
                if key.starts_with(SCHEME) && !exists(key)? {
                    added = Some(key);
                    break;
                }
            }
            let undo = match added {
                Some(key) => format!("added:{key}"),
                None => read(COMMAND, "")?
                    .map_or_else(|| "none".into(), |command| format!("command:{command}")),
            };
            write(SCHEME, UNDO, &undo)?;
            // From here on, dropping the handler undoes a partial registration.
            let handler = Self;
            write(
                COMMAND,
                "",
                &format!("\"{program}\" --duo-callback {channel} \"%1\""),
            )?;
            if read(SCHEME, MARKER)?.is_none() {
                write(SCHEME, UNDO_MARKER, "")?;
                write(SCHEME, MARKER, "")?;
            }
            Ok(handler)
        }
    }
    impl Drop for Handler {
        fn drop(&mut self) {
            if let Err(error) = restore() {
                crate::diagnostics::record(
                    crate::diagnostics::Level::Error,
                    "duo",
                    &format!("{error:#}"),
                );
            }
        }
    }

    pub(super) fn wait(
        service: &str,
        page: &str,
        alive: impl Fn() -> Result<()>,
    ) -> Result<Zeroizing<String>> {
        let cannot_receive = || format!("Cannot receive the answer from {service}");
        let channel: String = OsRng
            .sample_iter(&Alphanumeric)
            .take(32)
            .map(char::from)
            .collect();
        tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()?
            .block_on(async {
                let mut server = ServerOptions::new()
                    .first_pipe_instance(true)
                    .reject_remote_clients(true)
                    .create(pipe(&channel))
                    .with_context(|| format!("Cannot wait for the answer from {service}"))?;
                let _handler = Handler::register(&channel)?;
                // Windows prefers a Store app or the user's own choice over this registration.
                if !association(ASSOCSTR_COMMAND).is_some_and(|command| command.contains(&channel))
                {
                    let app = association(ASSOCSTR_FRIENDLYAPPNAME)
                        .unwrap_or_else(|| "another app".into());
                    anyhow::bail!(
                        "Windows opens bitwarden:// links with {app}, so Harbor Vault cannot \
                         receive the answer from {service}. Uninstall that app, or choose another \
                         way to sign in"
                    );
                }
                // SAFETY: the strings are terminated and outlive the call.
                let opened = unsafe {
                    ShellExecuteW(
                        ptr::null_mut(),
                        wide("open").as_ptr(),
                        wide(page).as_ptr(),
                        ptr::null(),
                        ptr::null(),
                        SW_SHOWNORMAL,
                    )
                };
                ensure!(
                    opened as usize > 32,
                    "Cannot open the browser for {service}"
                );
                let tick = Duration::from_millis(200);
                loop {
                    alive()?;
                    if let Ok(connected) = timeout(tick, server.connect()).await {
                        connected.with_context(cannot_receive)?;
                        break;
                    }
                }
                let mut link = Zeroizing::new(Vec::new());
                let mut limited = (&mut server).take(MAX_LINK as u64);
                match timeout(Duration::from_secs(5), limited.read_to_end(&mut link)).await {
                    Ok(Ok(_)) => {}
                    // The sender closes its end when the link is complete.
                    Ok(Err(error)) if error.kind() == io::ErrorKind::BrokenPipe => {}
                    Ok(Err(error)) => {
                        return Err(error).with_context(cannot_receive);
                    }
                    Err(_) => anyhow::bail!(cannot_receive()),
                }
                String::from_utf8(std::mem::take(&mut *link))
                    .map(Zeroizing::new)
                    .map_err(|_| anyhow::anyhow!("Invalid answer from {service}"))
            })
    }

    pub(super) fn deliver(channel: &str, link: &str) -> Result<()> {
        std::fs::OpenOptions::new()
            .write(true)
            .open(pipe(channel))
            .and_then(|mut pipe| pipe.write_all(link.as_bytes()))
            .context("No sign-in is waiting for this link. Start signing in again")
    }
}

#[cfg(not(target_os = "windows"))]
mod platform {
    use super::*;
    pub(super) const MAX_LINK: usize = 16 * 1024;
    pub(super) fn wait(
        service: &str,
        _page: &str,
        _alive: impl Fn() -> Result<()>,
    ) -> Result<Zeroizing<String>> {
        anyhow::bail!("Signing in with {service} is supported only on Windows")
    }
    pub(super) fn deliver(_channel: &str, _link: &str) -> Result<()> {
        anyhow::bail!("Signing in through a link is supported only on Windows")
    }
    pub(super) fn waiting() -> Result<bool> {
        Ok(false)
    }
    pub(super) fn restore() -> Result<()> {
        Ok(())
    }
}
