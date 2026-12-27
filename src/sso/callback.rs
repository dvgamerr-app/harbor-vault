//! Source development SSO callback, owned by one ephemeral login attempt.
use anyhow::{Context, Result, ensure};
use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use rand::{Rng, distributions::Alphanumeric, rngs::OsRng};
use sha2::{Digest, Sha256};
use std::{
    io::{Read, Write},
    net::{TcpListener, TcpStream, ToSocketAddrs},
    time::{Duration, Instant},
};
use zeroize::Zeroizing;

pub(super) struct Proof {
    pub code: Zeroizing<String>,
    pub verifier: Zeroizing<String>,
    pub redirect: String,
    pub organization: String,
}
pub(super) struct Callback {
    listeners: Vec<TcpListener>,
    state: Zeroizing<String>,
    verifier: Zeroizing<String>,
    redirect: String,
    expires: Instant,
}
enum Request {
    Incomplete,
    NotFound,
    Proof(Zeroizing<String>, String),
}
impl Callback {
    pub fn bind() -> Result<Self> {
        let mut last = None;
        let mut addresses: Vec<_> = ("localhost", 0)
            .to_socket_addrs()
            .context("Cannot resolve the SSO localhost callback")?
            .collect();
        addresses.sort_unstable();
        addresses.dedup();
        ensure!(
            !addresses.is_empty() && addresses.iter().all(|address| address.ip().is_loopback()),
            "SSO localhost must resolve to loopback addresses"
        );
        // Browsers may select either localhost family; both must belong to this attempt.
        'ports: for port in 8065..=8070 {
            let mut listeners = Vec::new();
            for address in &addresses {
                let mut address = *address;
                address.set_port(port);
                match TcpListener::bind(address) {
                    Ok(listener) => {
                        listener.set_nonblocking(true)?;
                        listeners.push(listener);
                    }
                    Err(error) if error.kind() == std::io::ErrorKind::AddrInUse => {
                        last = Some(error);
                        continue 'ports;
                    }
                    Err(error) => return Err(error).context("Cannot start SSO callback"),
                }
            }
            let random = || {
                Zeroizing::new(
                    OsRng
                        .sample_iter(&Alphanumeric)
                        .take(64)
                        .map(char::from)
                        .collect(),
                )
            };
            return Ok(Self {
                listeners,
                state: random(),
                verifier: random(),
                redirect: format!("http://localhost:{port}"),
                expires: Instant::now() + crate::login_challenge::LOGIN_TIMEOUT,
            });
        }
        Err(last.context("No SSO callback port is available")?)
            .context("All SSO ports 8065–8070 are in use")
    }
    pub fn expired(&self) -> bool {
        Instant::now() >= self.expires
    }
    pub fn url(&self, address: &str, email: &str, organization: &str) -> Result<String> {
        let endpoints = crate::server::Endpoints::new(address)?;
        let base = match address {
            "Bitwarden US" => "https://vault.bitwarden.com",
            "Bitwarden EU" => "https://vault.bitwarden.eu",
            _ => endpoints
                .api
                .strip_suffix("/api")
                .context("Invalid SSO environment")?,
        };
        let challenge = URL_SAFE_NO_PAD.encode(Sha256::digest(self.verifier.as_bytes()));
        Ok(build_url(
            base,
            &self.redirect,
            &self.state,
            &challenge,
            email,
            organization,
        ))
    }
    pub fn poll(&self) -> Result<Option<Proof>> {
        ensure!(!self.expired(), "SSO session expired. Sign in again");
        let mut accepted = None;
        for listener in &self.listeners {
            match listener.accept() {
                Ok(connection) => {
                    accepted = Some(connection);
                    break;
                }
                Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => {}
                Err(error) => return Err(error).context("Cannot receive SSO callback"),
            }
        }
        let Some((mut stream, peer)) = accepted else {
            return Ok(None);
        };
        ensure!(peer.ip().is_loopback(), "SSO callback must use localhost");
        // Windows hands the listener's non-blocking mode on, which would drop a slow request.
        stream.set_nonblocking(false)?;
        stream.set_read_timeout(Some(Duration::from_secs(2)))?;
        stream.set_write_timeout(Some(Duration::from_secs(2)))?;
        let parsed = self.read_callback(&mut stream);
        match parsed {
            Ok(Request::Incomplete) => Ok(None),
            Ok(Request::NotFound) => {
                if let Err(error) = reply(&mut stream, "404 Not Found", "Not found") {
                    eprintln!("Cannot answer an unrelated SSO callback request: {error:#}");
                }
                Ok(None)
            }
            Ok(Request::Proof(code, organization)) => {
                // Closing the browser tab does not invalidate a validated authorization code.
                if let Err(error) = reply(
                    &mut stream,
                    "200 OK",
                    "Successfully authenticated with the desktop app. You may close this tab and return to the app.",
                ) {
                    eprintln!(
                        "Cannot display the SSO completion message; continuing native sign-in: {error:#}"
                    );
                }
                Ok(Some(Proof {
                    code,
                    organization,
                    verifier: self.verifier.clone(),
                    redirect: self.redirect.clone(),
                }))
            }
            Err(error) => {
                if let Err(reply_error) = reply(
                    &mut stream,
                    "400 Bad Request",
                    "SSO callback rejected. Return to the app and start sign-in again.",
                ) {
                    eprintln!("Cannot display the SSO callback rejection: {reply_error:#}");
                }
                // Any local program can reach this port, so a bad request must not end sign-in.
                eprintln!("Ignored an invalid SSO callback: {error:#}");
                Ok(None)
            }
        }
    }
    fn read_callback(&self, stream: &mut TcpStream) -> Result<Request> {
        let mut bytes = Zeroizing::new(Vec::new());
        let deadline = Instant::now() + Duration::from_secs(2);
        while !bytes.ends_with(b"\r\n\r\n") {
            ensure!(bytes.len() < 8192, "SSO callback exceeds its request limit");
            if Instant::now() >= deadline {
                return Ok(Request::Incomplete);
            }
            let mut byte = [0];
            match stream.read(&mut byte) {
                Ok(0) => return Ok(Request::Incomplete),
                Ok(_) => {}
                Err(error) if error.kind() == std::io::ErrorKind::Interrupted => continue,
                Err(error)
                    if matches!(
                        error.kind(),
                        std::io::ErrorKind::UnexpectedEof
                            | std::io::ErrorKind::ConnectionReset
                            | std::io::ErrorKind::ConnectionAborted
                            | std::io::ErrorKind::BrokenPipe
                            | std::io::ErrorKind::WouldBlock
                            | std::io::ErrorKind::TimedOut
                    ) =>
                {
                    return Ok(Request::Incomplete);
                }
                Err(error) => return Err(error).context("Cannot read SSO callback"),
            }
            bytes.push(byte[0]);
        }
        let text = std::str::from_utf8(&bytes).context("Invalid SSO callback request")?;
        let mut lines = text.split("\r\n");
        let parts: Vec<_> = lines.next().unwrap_or_default().split(' ').collect();
        ensure!(
            parts.len() == 3 && parts[0] == "GET" && parts[2] == "HTTP/1.1",
            "Invalid SSO callback method"
        );
        ensure!(
            parts[1].starts_with('/') && !parts[1].starts_with("//"),
            "Invalid SSO callback route"
        );
        let mut host = None;
        for line in lines.filter(|line| !line.is_empty()) {
            let (name, value) = line
                .split_once(':')
                .context("Invalid SSO callback header")?;
            if name.eq_ignore_ascii_case("host") {
                ensure!(host.is_none(), "Duplicate SSO callback host");
                host = Some(value.trim());
            }
            ensure!(
                !name.eq_ignore_ascii_case("transfer-encoding")
                    && (!name.eq_ignore_ascii_case("content-length") || value.trim() == "0"),
                "SSO callback cannot contain a body"
            );
        }
        ensure!(
            host == self.redirect.strip_prefix("http://"),
            "SSO callback host does not match"
        );
        let url = reqwest::Url::parse(&format!("{}{}", self.redirect, parts[1]))
            .context("Invalid SSO callback URL")?;
        ensure!(url.fragment().is_none(), "Invalid SSO callback fragment");
        if url.path() != "/" {
            return Ok(Request::NotFound);
        }
        let mut code = None;
        let mut state = None;
        for (key, value) in url.query_pairs() {
            match key.as_ref() {
                "code" => {
                    ensure!(code.is_none(), "Duplicate SSO authorization code");
                    code = Some(Zeroizing::new(value.into_owned()));
                }
                "state" => {
                    ensure!(state.is_none(), "Duplicate SSO state");
                    state = Some(Zeroizing::new(value.into_owned()));
                }
                _ => {}
            }
        }
        let Some(code) = code else {
            return Ok(Request::NotFound);
        };
        ensure!(
            !code.is_empty() && code.len() <= 4096 && !code.chars().any(char::is_control),
            "Invalid SSO authorization code"
        );
        let state = state.context("Missing SSO state")?;
        ensure!(
            state.len() <= 1024 && !state.chars().any(char::is_control),
            "Invalid SSO state"
        );
        let mut parts = state.split("_identifier=");
        ensure!(
            parts.next() == Some(self.state.as_str()),
            "SSO callback state does not match"
        );
        Ok(Request::Proof(
            code,
            parts.next().unwrap_or_default().to_owned(),
        ))
    }
}
fn reply(stream: &mut TcpStream, status: &str, text: &str) -> Result<()> {
    write!(stream, "HTTP/1.1 {status}\r\nContent-Type: text/plain; charset=utf-8\r\nContent-Length: {}\r\nCache-Control: no-store\r\nConnection: close\r\n\r\n{text}", text.len()).context("Cannot answer SSO callback")
}
fn component(value: &str) -> String {
    use std::fmt::Write as _;
    let mut encoded = String::new();
    for byte in value.bytes() {
        if byte.is_ascii_alphanumeric() || b"-_.!~*'()".contains(&byte) {
            encoded.push(char::from(byte));
        } else {
            write!(encoded, "%{byte:02X}").expect("Writing to a String cannot fail");
        }
    }
    encoded
}
fn build_url(
    base: &str,
    redirect: &str,
    state: &str,
    challenge: &str,
    email: &str,
    organization: &str,
) -> String {
    let mut url = format!(
        "{base}/#/sso?clientId=desktop&redirectUri={}&state={state}&codeChallenge={challenge}",
        component(redirect)
    );
    if !email.is_empty() {
        url.push_str(&format!("&email={}", component(email)));
    }
    if !organization.is_empty() {
        url.push_str(&format!("&identifier={}", component(organization)));
    }
    url
}
