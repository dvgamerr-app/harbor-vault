//! Email forwarding aliases; settings persistence lives with the generator preferences.
use anyhow::{Context, Result, bail, ensure};
use base64::{Engine, engine::general_purpose::STANDARD};
use reqwest::{Url, blocking::Client, header::HeaderValue};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{
    collections::{BTreeMap, HashSet},
    io::Read,
    net::IpAddr,
    sync::LazyLock,
    time::Duration,
};
use zeroize::Zeroizing;

const MAX_RESPONSE: u64 = 1024 * 1024;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Service {
    AddyIo,
    DuckDuckGo,
    Fastmail,
    FirefoxRelay,
    ForwardEmail,
    SimpleLogin,
}

impl Service {
    pub const ALL: [Self; 6] = [
        Self::AddyIo,
        Self::DuckDuckGo,
        Self::Fastmail,
        Self::FirefoxRelay,
        Self::ForwardEmail,
        Self::SimpleLogin,
    ];
    pub fn name(self) -> &'static str {
        match self {
            Self::AddyIo => "Addy.io",
            Self::DuckDuckGo => "DuckDuckGo",
            Self::Fastmail => "Fastmail",
            Self::FirefoxRelay => "Firefox Relay",
            Self::ForwardEmail => "Forward Email",
            Self::SimpleLogin => "SimpleLogin",
        }
    }
    /// Whether [`Settings::base_url`] may replace the vendor address.
    pub fn self_hosted(self) -> bool {
        matches!(self, Self::AddyIo | Self::SimpleLogin)
    }
    /// Whether [`Settings::domain`] is required.
    pub fn needs_domain(self) -> bool {
        matches!(self, Self::AddyIo | Self::ForwardEmail)
    }
    fn vendor_url(self) -> &'static str {
        match self {
            Self::AddyIo => "https://app.addy.io",
            Self::DuckDuckGo => "https://quack.duckduckgo.com/api",
            Self::Fastmail => "https://api.fastmail.com",
            Self::FirefoxRelay => "https://relay.firefox.com/api",
            Self::ForwardEmail => "https://api.forwardemail.net",
            Self::SimpleLogin => "https://app.simplelogin.io",
        }
    }
}

/// One service's configuration. Fields a service does not use are ignored.
#[derive(Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct Settings {
    pub token: Zeroizing<String>,
    pub domain: String,
    /// Empty selects the vendor address.
    pub base_url: String,
    /// The exact `base_url` the user chose to trust although it is local or private.
    pub allow_unsafe_url_for: String,
    /// Fastmail only: start the address with the website's name.
    pub website_prefix: bool,
}
impl std::fmt::Debug for Settings {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Settings")
            .field("token", &"[REDACTED]")
            .field("domain", &self.domain)
            .field("website_prefix", &self.website_prefix)
            .finish_non_exhaustive()
    }
}

/// Every configured service of one account, with the last selection.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Saved {
    pub selected: Option<Service>,
    pub services: BTreeMap<Service, Settings>,
}

/// Asks the service for a new forwarding address. Blocks for up to 30 seconds per request.
///
/// # Errors
/// Reports incomplete settings, a disallowed address, network failures and the service's refusal.
pub fn generate(
    service: Service,
    settings: &Settings,
    website: Option<&str>,
) -> Result<Zeroizing<String>> {
    let base = base_url(service, settings)?;
    generate_at(&base, service, settings, website.unwrap_or_default())
}

fn base_url(service: Service, settings: &Settings) -> Result<String> {
    let custom = settings.base_url.as_str();
    if !service.self_hosted() || custom.is_empty() {
        return Ok(service.vendor_url().into());
    }
    let url = Url::parse(custom).map_err(|_| anyhow::anyhow!("Invalid {} url.", service.name()))?;
    ensure!(
        url.scheme() == "https"
            && url.username().is_empty()
            && url.password().is_none()
            && url.query().is_none()
            && url.fragment().is_none()
            && url.host_str().is_some_and(|host| {
                settings.allow_unsafe_url_for == custom || !private_host(host)
            }),
        "This URL isn't allowed. It must use https and can't point to a local or private network address."
    );
    Ok(url.as_str().trim_end_matches('/').to_owned())
}

fn private_host(host: &str) -> bool {
    let host = host.trim_end_matches('.').to_ascii_lowercase();
    if host == "localhost" || host.ends_with(".localhost") {
        return true;
    }
    let v4 = |ip: std::net::Ipv4Addr| {
        let [a, b, ..] = ip.octets();
        a == 0
            || a == 127
            || a == 10
            || (a == 172 && (16..=31).contains(&b))
            || (a == 192 && b == 168)
            || (a == 100 && (64..=127).contains(&b))
            || (a == 169 && b == 254)
    };
    match host.trim_matches(['[', ']']).parse::<IpAddr>() {
        Ok(IpAddr::V4(ip)) => v4(ip),
        Ok(IpAddr::V6(ip)) => {
            let first = ip.segments()[0];
            ip.is_loopback()
                || ip.is_unspecified()
                || first & 0xffc0 == 0xfe80
                || first & 0xfe00 == 0xfc00
                || ip.to_ipv4_mapped().is_some_and(v4)
                || (ip.segments()[..6] == [0; 6] && ip.to_ipv4().is_some_and(v4))
        }
        Err(_) => false,
    }
}

struct Call<'a> {
    client: Client,
    service: Service,
    token: &'a str,
}

impl Call<'_> {
    fn send(&self, url: Url, body: Option<Value>, post: bool, accepted: &[u16]) -> Result<Value> {
        let name = self.service.name();
        let (header, value) = match self.service {
            Service::FirefoxRelay => ("Authorization", format!("Token {}", self.token)),
            Service::ForwardEmail => (
                "Authorization",
                format!(
                    "Basic {}",
                    *Zeroizing::new(STANDARD.encode(Zeroizing::new(format!("{}:", self.token))))
                ),
            ),
            Service::SimpleLogin => ("Authentication", self.token.to_owned()),
            _ => ("Authorization", format!("Bearer {}", self.token)),
        };
        let value = Zeroizing::new(value);
        let mut value = HeaderValue::from_str(&value)
            .map_err(|_| anyhow::anyhow!("Invalid {name} API token"))?;
        value.set_sensitive(true);
        let mut request = if post {
            self.client.post(url)
        } else {
            self.client.get(url)
        };
        request = request
            .header(header, value)
            .header("Content-Type", "application/json")
            .header("Accept", "application/json");
        if let Some(body) = body {
            request = request.body(serde_json::to_vec(&body)?);
        }
        let response = request
            .send()
            .map_err(reqwest::Error::without_url)
            .with_context(|| format!("Cannot reach {name}"))?;
        let status = response.status();
        let mut bytes = Zeroizing::new(Vec::new());
        response
            .take(MAX_RESPONSE + 1)
            .read_to_end(&mut bytes)
            .with_context(|| format!("Cannot read the {name} response"))?;
        ensure!(
            bytes.len() as u64 <= MAX_RESPONSE,
            "{name} response is too large"
        );
        let code = status.as_u16();
        if code >= 400 {
            let message = error_message(&bytes)
                .unwrap_or_else(|| status.canonical_reason().map(str::to_owned))
                .map(|message| self.redact(&message));
            match (code, message) {
                (401, None) => bail!("Invalid {name} API token"),
                (401, Some(message)) => bail!("Invalid {name} API token: {message}"),
                (403, None) => bail!(
                    "{name} refused your request. Please contact your service provider for assistance."
                ),
                (403, Some(message)) => bail!("{name} refused your request: {message}"),
                (_, None) => bail!("Unknown {name} error occurred."),
                (_, Some(message)) => bail!("{name} error: {message}"),
            }
        }
        ensure!(accepted.contains(&code), "Unknown {name} error occurred.");
        serde_json::from_slice(&bytes)
            .map_err(|_| anyhow::anyhow!("Unknown {name} error occurred."))
    }

    /// Keeps a service that echoes the credential from placing it in an error.
    fn redact(&self, message: &str) -> String {
        let basic = Zeroizing::new(STANDARD.encode(Zeroizing::new(format!("{}:", self.token))));
        message
            .replace(self.token, "[REDACTED]")
            .replace(basic.as_str(), "[REDACTED]")
            .chars()
            .filter(|c| !c.is_control())
            .take(300)
            .collect()
    }

    fn failure(&self, message: Option<&str>) -> anyhow::Error {
        let name = self.service.name();
        match message.filter(|message| !message.is_empty()) {
            Some(message) => anyhow::anyhow!("{name} error: {}", self.redact(message)),
            None => anyhow::anyhow!("Unknown {name} error occurred."),
        }
    }
}

/// `None` falls back to the status text; `Some(None)` shows no detail, both as the source does.
fn error_message(bytes: &[u8]) -> Option<Option<String>> {
    let body = String::from_utf8_lossy(bytes);
    if !body.starts_with(['{', '"', '\'']) {
        return (!body.is_empty() && !body.contains('<')).then(|| Some(body.into_owned()));
    }
    let Ok(parsed) = serde_json::from_str::<Value>(&body) else {
        return Some(None);
    };
    if let Some(text) = parsed.as_str() {
        return (!text.is_empty()).then(|| Some(text.to_owned()));
    }
    let part = |name| match &parsed[name] {
        Value::Null => None,
        Value::String(text) => Some(text.clone()),
        other => Some(other.to_string()),
    };
    let message = match (part("error"), part("message")) {
        (Some(error), Some(message)) => Some(format!("{error}: {message}")),
        (error, message) => error.or(message),
    };
    Some(message.filter(|message| !message.is_empty()))
}

pub(crate) fn generate_at(
    base: &str,
    service: Service,
    settings: &Settings,
    website: &str,
) -> Result<Zeroizing<String>> {
    let name = service.name();
    let token = settings.token.as_str();
    ensure!(!token.is_empty(), "Invalid {name} API token");
    let domain = settings.domain.as_str();
    if service.needs_domain() {
        ensure!(!domain.is_empty(), "Invalid {name} domain.");
    }
    let call = Call {
        client: Client::builder()
            .https_only(true)
            .redirect(reqwest::redirect::Policy::none())
            .timeout(Duration::from_secs(30))
            .user_agent("HarborVault/0.1")
            .build()?,
        service,
        token,
    };
    let url = |path: &str| {
        Url::parse(&format!("{base}{path}")).map_err(|_| anyhow::anyhow!("Invalid {name} url."))
    };
    const CREATED: &[u16] = &[200, 201];
    let text = |value: &Value| value.as_str().filter(|v| !v.is_empty()).map(str::to_owned);
    let address = match service {
        Service::AddyIo => {
            let response = call.send(
                url("/api/v1/aliases")?,
                Some(json!({
                    "domain": domain,
                    "description": generated_by(&host(website), 200),
                })),
                true,
                CREATED,
            )?;
            text(&response["data"]["email"])
        }
        Service::DuckDuckGo => {
            let response = call.send(url("/email/addresses")?, None, true, CREATED)?;
            text(&response["address"]).map(|alias| format!("{alias}@duck.com"))
        }
        Service::FirefoxRelay => {
            let response = call.send(
                url("/v1/relayaddresses/")?,
                Some(json!({
                    "enabled": true,
                    "generated_for": truncate(website, 255),
                    "description": generated_by(&host(website), 64),
                })),
                true,
                CREATED,
            )?;
            text(&response["full_address"])
        }
        Service::ForwardEmail => {
            // The domain becomes a path segment.
            ensure!(
                domain.split('.').all(|label| !label.is_empty()
                    && label
                        .chars()
                        .all(|c| c.is_alphanumeric() || "-_".contains(c))),
                "Invalid {name} domain."
            );
            let response = call.send(
                url(&format!("/v1/domains/{domain}/aliases"))?,
                Some(json!({
                    "labels": website,
                    "description": generated_by(website, usize::MAX),
                })),
                true,
                CREATED,
            )?;
            let domain = response["domain"]["name"].as_str().unwrap_or(domain);
            text(&response["name"]).map(|alias| format!("{alias}@{domain}"))
        }
        Service::SimpleLogin => {
            let mut target = url("/api/alias/random/new")?;
            let hostname = host(website);
            if !hostname.is_empty() {
                target.query_pairs_mut().append_pair("hostname", &hostname);
            }
            let response = call.send(
                target,
                Some(json!({ "note": generated_by(website, usize::MAX) })),
                true,
                CREATED,
            )?;
            text(&response["alias"])
        }
        Service::Fastmail => {
            const MASKED: &str = "https://www.fastmail.com/dev/maskedemail";
            let session = call.send(url("/jmap/session")?, None, false, &[200])?;
            let account = text(&session["primaryAccounts"][MASKED])
                .with_context(|| format!("Unable to obtain {name} masked email account ID."))?;
            let origin = web_url(website)
                .map(|url| url.origin().ascii_serialization())
                .unwrap_or_else(|| website.to_owned());
            let prefix = if settings.website_prefix {
                email_prefix(&website_prefix(website))
            } else {
                String::new()
            };
            let response = call.send(
                url("/jmap/api/")?,
                Some(json!({
                    "using": [MASKED, "urn:ietf:params:jmap:core"],
                    "methodCalls": [["MaskedEmail/set", {
                        "accountId": account,
                        "create": {"new-masked-email": {
                            "state": "enabled",
                            "description": host(website),
                            "forDomain": origin,
                            "emailPrefix": prefix,
                        }},
                    }, "0"]],
                })),
                true,
                &[200],
            )?;
            let result = &response["methodResponses"][0];
            let description = match result[0].as_str() {
                Some("MaskedEmail/set") => {
                    if let Some(email) = text(&result[1]["created"]["new-masked-email"]["email"]) {
                        return Ok(Zeroizing::new(email));
                    }
                    &result[1]["notCreated"]["new-masked-email"]["description"]
                }
                Some("error") => &result[1]["description"],
                _ => &Value::Null,
            };
            return Err(call.failure(description.as_str()));
        }
    };
    address
        .map(Zeroizing::new)
        .ok_or_else(|| call.failure(None))
}

fn truncate(value: &str, limit: usize) -> String {
    value.chars().take(limit).collect()
}

/// Parses like the source client, assuming HTTP when a dotted address has no scheme.
fn web_url(website: &str) -> Option<Url> {
    let website = website.trim();
    let url = if website.contains("://") {
        Url::parse(website)
    } else if website.contains('.') {
        Url::parse(&format!("http://{website}"))
    } else {
        return None;
    };
    url.ok().filter(|url| url.host_str().is_some())
}

/// Host and any non-default port, or the input when it is not an address.
fn host(website: &str) -> String {
    match web_url(website) {
        Some(url) => {
            let host = url.host_str().unwrap_or_default();
            match url.port() {
                Some(port) => format!("{host}:{port}"),
                None => host.to_owned(),
            }
        }
        None => website.to_owned(),
    }
}

fn generated_by(website: &str, limit: usize) -> String {
    let text = if website.is_empty() {
        "Generated by Harbor Vault.".to_owned()
    } else {
        format!("Website: {website}. Generated by Harbor Vault.")
    };
    truncate(&text, limit)
}

/// The labels before the public suffix, joined with underscores.
fn website_prefix(website: &str) -> String {
    static SUFFIXES: LazyLock<HashSet<&'static str>> = LazyLock::new(|| {
        include_str!("../assets/uri-public-suffixes.txt")
            .lines()
            .collect()
    });
    let url = web_url(website);
    let hostname = match &url {
        Some(url) => url.host_str().unwrap_or_default().to_owned(),
        None => website.trim().to_ascii_lowercase(),
    };
    let hostname = hostname.trim_end_matches('.');
    if hostname.is_empty() || hostname.contains([' ', '/', ':']) {
        return String::new();
    }
    let labels: Vec<_> = hostname.split('.').collect();
    if hostname.parse::<IpAddr>().is_err() {
        let mut suffix = 1;
        for index in 0..labels.len() {
            let tail = labels[index..].join(".");
            if SUFFIXES.contains(format!("!{tail}").as_str()) {
                suffix = labels.len() - index - 1;
                break;
            }
            let wildcard = index + 1 < labels.len()
                && SUFFIXES.contains(format!("*.{}", labels[index + 1..].join(".")).as_str());
            if wildcard || SUFFIXES.contains(tail.as_str()) {
                suffix = suffix.max(labels.len() - index);
            }
        }
        if labels.len() > suffix {
            return labels[..labels.len() - suffix].join("_");
        }
    }
    match labels.len() {
        1 if url.is_some() => hostname.to_owned(),
        1 => String::new(),
        count => labels[..count - 1].join("_"),
    }
}

/// Fastmail rejects prefixes outside `a-z0-9_`, over 64 characters or reserved.
fn email_prefix(prefix: &str) -> String {
    let mut result = String::new();
    for c in prefix.to_lowercase().chars() {
        if c.is_ascii_lowercase() || c.is_ascii_digit() {
            result.push(c);
        } else if !result.is_empty() && !result.ends_with('_') {
            result.push('_');
        }
    }
    if let Some(rest) = result.strip_prefix("www")
        && let Some(rest) = rest
            .trim_start_matches(|c: char| c.is_ascii_digit())
            .strip_prefix('_')
    {
        result = rest.to_owned();
    }
    if result.starts_with(|c: char| c.is_ascii_digit()) {
        result.insert_str(0, "n_");
    }
    result.truncate(64);
    result.truncate(result.trim_end_matches('_').len());
    result
}
