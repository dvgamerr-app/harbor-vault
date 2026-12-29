//! Website icons from the icon service of the account's server.
use anyhow::{Context, Result, ensure};
use reqwest::{StatusCode, Url, blocking::Client};
use std::{io::Read, sync::LazyLock, time::Duration};

const MAX_BYTES: u64 = 512 * 1024;

/// The icon service of a saved server address.
pub fn service(address: &str) -> String {
    match address {
        "Bitwarden US" => "https://icons.bitwarden.net".into(),
        "Bitwarden EU" => "https://icons.bitwarden.eu".into(),
        address => format!("{}/icons", address.trim_end_matches('/')),
    }
}

/// The host whose icon stands for a login, if its address is a public website.
pub fn host(uri: &str) -> Option<String> {
    let uri = uri.trim();
    let address = if !uri.contains("://") && uri.contains('.') {
        format!("http://{uri}")
    } else if uri.starts_with("http") && uri.contains('.') {
        uri.to_owned()
    } else {
        return None;
    };
    let host = Url::parse(&address).ok()?.host_str()?.to_owned();
    (!host.ends_with(".onion") && !host.ends_with(".i2p")).then_some(host)
}

/// Downloads an icon; `None` when the service has none.
///
/// # Errors
/// Reports connection failures, refusals and oversized replies.
pub fn load(service: &str, host: &str) -> Result<Option<Vec<u8>>> {
    static CLIENT: LazyLock<reqwest::Result<Client>> =
        LazyLock::new(|| Client::builder().timeout(Duration::from_secs(15)).build());
    let url = format!("{service}/{host}/icon.png");
    ensure!(url.starts_with("https://"), "Icons need a secure address");
    // The service gets no account or device information.
    let reply = CLIENT
        .as_ref()
        .context("Cannot load a website icon")?
        .get(url)
        .send()
        .context("Cannot load a website icon")?;
    if reply.status() == StatusCode::NOT_FOUND {
        return Ok(None);
    }
    let reply = reply.error_for_status()?;
    let mut bytes = Vec::new();
    reply.take(MAX_BYTES + 1).read_to_end(&mut bytes)?;
    ensure!(bytes.len() as u64 <= MAX_BYTES, "Website icon is too large");
    Ok(Some(bytes))
}
