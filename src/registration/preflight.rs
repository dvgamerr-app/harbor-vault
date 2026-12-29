//! Signup settings, password-form validation and environment-bound email verification.
use super::{MarketingConsent, Registration, validate_email, validate_token};
use crate::{
    password_prelogin::property,
    server::{Endpoints, Session},
};
use anyhow::{Context, Result, ensure};
use reqwest::{StatusCode, Url};
use serde_json::Value;
use std::{collections::HashMap, fmt, io::Read};
use zeroize::Zeroizing;

const MAX_CONFIG: u64 = 1024 * 1024;
const MAX_RANGE: u64 = 4 * 1024 * 1024;
const MAX_LINK: usize = 32 * 1024;
const BREACH_URL: &str = "https://api.pwnedpasswords.com/range/";

/// Source server gate and region defaults for the registration-start form.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Settings {
    pub disabled: bool,
    pub self_hosted: bool,
    pub marketing: MarketingConsent,
}
impl Settings {
    /// Loads signup settings from the selected server without credentials.
    ///
    /// # Errors
    /// Reports transport, HTTP, malformed settings and bounded-response failures.
    pub fn fetch(address: &str) -> Result<Self> {
        let endpoints = Endpoints::new(address)?;
        let response = Session::client()?
            .get(format!("{}/config", endpoints.api))
            .send()
            .context("Cannot load account registration settings")?;
        if matches!(
            response.status(),
            StatusCode::NOT_FOUND | StatusCode::METHOD_NOT_ALLOWED
        ) {
            return Self::decode(address, &Value::Null);
        }
        ensure!(
            response.status().is_success(),
            "Cannot load account registration settings (HTTP {})",
            response.status()
        );
        let mut bytes = Zeroizing::new(Vec::new());
        response.take(MAX_CONFIG + 1).read_to_end(&mut bytes)?;
        ensure!(
            bytes.len() as u64 <= MAX_CONFIG,
            "Registration settings exceed their size limit"
        );
        let value: Value = serde_json::from_slice(&bytes)
            .map_err(|_| anyhow::anyhow!("Invalid account registration settings"))?;
        Self::decode(address, &value)
    }

    pub(crate) fn decode(address: &str, response: &Value) -> Result<Self> {
        Endpoints::new(address)?;
        ensure!(
            response.is_null() || response.is_object(),
            "Invalid account registration configuration"
        );
        let settings = property(response, "Settings");
        ensure!(
            settings.is_null() || settings.is_object(),
            "Invalid account registration settings"
        );
        let disabled = property(settings, "DisableUserRegistration");
        let disabled = if disabled.is_null() {
            false
        } else {
            disabled
                .as_bool()
                .context("Invalid account registration gate")?
        };
        Ok(Self {
            disabled,
            self_hosted: !matches!(address, "Bitwarden US" | "Bitwarden EU"),
            marketing: if address == "Bitwarden US" {
                MarketingConsent::Granted
            } else {
                MarketingConsent::Declined
            },
        })
    }
}

/// Applies source password/confirmation/hint rules before assessment or key generation.
///
/// # Errors
/// Returns an error without echoing passwords or hints; password bytes are not normalized.
pub fn validate_password_form(
    password: &str,
    confirmation: &str,
    hint: Option<&str>,
) -> Result<()> {
    ensure!(
        password.encode_utf16().count() >= 12,
        "Master password must contain at least 12 characters"
    );
    ensure!(
        password.len() <= 4096,
        "Master password exceeds its size limit"
    );
    ensure!(password == confirmation, "Master passwords do not match");
    if let Some(hint) = hint {
        ensure!(
            hint.encode_utf16().count() <= 50,
            "Master password hint exceeds 50 characters"
        );
        ensure!(
            hint != password,
            "Master password hint cannot be the same as your master password"
        );
    }
    Ok(())
}

/// A retained email proof bound to the selected server; Debug never reveals its URL or token.
#[derive(PartialEq, Eq)]
pub struct VerificationLink {
    address: String,
    email: String,
    token: Zeroizing<String>,
}
impl fmt::Debug for VerificationLink {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("VerificationLink").finish_non_exhaustive()
    }
}
impl VerificationLink {
    /// Returns the explicitly selected environment bound to this proof.
    pub fn address(&self) -> &str {
        &self.address
    }
    /// Parses a personal signup email link from the selected vault origin and deployment path.
    ///
    /// # Errors
    /// Rejects foreign origins, credentials, duplicate/unsupported query parameters and invitations.
    pub fn parse(address: &str, text: &str) -> Result<Self> {
        Endpoints::new(address)?;
        ensure!(
            text.len() <= MAX_LINK,
            "Verification link exceeds its size limit"
        );
        let base = match address {
            "Bitwarden US" => "https://vault.bitwarden.com",
            "Bitwarden EU" => "https://vault.bitwarden.eu",
            other => other,
        };
        let base = Url::parse(base)?;
        let link =
            Url::parse(text).map_err(|_| anyhow::anyhow!("Invalid account verification link"))?;
        ensure!(
            link.scheme() == "https"
                && link.username().is_empty()
                && link.password().is_none()
                && link.origin() == base.origin(),
            "Verification link does not belong to the selected server"
        );
        let prefix = base.path().trim_end_matches('/');
        let query = if let Some(fragment) = link.fragment() {
            // Vaultwarden puts a slash before the query.
            ensure!(
                fragment.starts_with("/finish-signup?") || fragment.starts_with("/finish-signup/?"),
                "Invalid account verification route"
            );
            ensure!(
                link.query().is_none()
                    && (link.path() == prefix || link.path() == format!("{prefix}/")),
                "Invalid account verification route"
            );
            let route = Url::parse(&format!("https://verification.invalid{fragment}"))
                .map_err(|_| anyhow::anyhow!("Invalid account verification route"))?;
            ensure!(
                matches!(route.path(), "/finish-signup" | "/finish-signup/")
                    && route.fragment().is_none(),
                "Invalid account verification route"
            );
            route
                .query()
                .context("Missing email verification parameters")?
                .to_owned()
        } else {
            ensure!(
                link.path() == format!("{prefix}/finish-signup"),
                "Invalid account verification route"
            );
            link.query()
                .context("Missing email verification parameters")?
                .to_owned()
        };
        let mut parameters: HashMap<String, Zeroizing<String>> = HashMap::new();
        for (name, value) in
            reqwest::Url::parse(&format!("https://verification.invalid/?{query}"))?.query_pairs()
        {
            ensure!(
                matches!(name.as_ref(), "email" | "token" | "fromEmail"),
                "This verification handoff requires an unsupported invitation or registration flow"
            );
            ensure!(
                parameters
                    .insert(name.into_owned(), Zeroizing::new(value.into_owned()))
                    .is_none(),
                "Duplicate email verification parameter"
            );
        }
        ensure!(
            parameters
                .get("fromEmail")
                .is_some_and(|value| value.as_str() == "true"),
            "Expected an email verification link"
        );
        let email = parameters
            .remove("email")
            .context("Missing verification email")?;
        let token = parameters
            .remove("token")
            .context("Missing email verification token")?;
        validate_email(&email)?;
        validate_token(&token)?;
        Ok(Self {
            address: address.into(),
            email: email.to_string(),
            token,
        })
    }

    /// Returns the email to display before requesting verification.
    pub fn email(&self) -> &str {
        &self.email
    }

    /// Verifies the proof only against its bound identity endpoint, then consumes the link.
    ///
    /// # Errors
    /// Reports a rejected/expired proof or transport failure without logging the link.
    pub fn verify(self) -> Result<Registration> {
        Registration::verify_email(&self.address, &self.email, &self.token)
    }
}

/// Looks up exposure with the source padded SHA-1 range request; only five hash characters leave.
///
/// # Errors
/// Reports HTTP, transport, overlong or malformed replies; failure never means "not exposed".
pub fn password_breaches(password: &str) -> Result<u64> {
    password_breaches_with(&Session::client()?, password)
}

/// The client for [`password_breaches_with`].
///
/// # Errors
/// Fails when the system cannot provide TLS.
pub fn breach_client() -> Result<reqwest::blocking::Client> {
    Session::client()
}

/// [`password_breaches`] over one client, for checking many passwords.
///
/// # Errors
/// As [`password_breaches`].
pub fn password_breaches_with(client: &reqwest::blocking::Client, password: &str) -> Result<u64> {
    ensure!(
        !password.is_empty() && password.len() <= 4096,
        "Invalid password length for breach check"
    );
    let digest = ring::digest::digest(&ring::digest::SHA1_FOR_LEGACY_USE_ONLY, password.as_bytes());
    let hash = Zeroizing::new(
        digest
            .as_ref()
            .iter()
            .map(|byte| format!("{byte:02X}"))
            .collect::<String>(),
    );
    let response = client
        .get(format!("{BREACH_URL}{}", &hash[..5]))
        .header("Add-Padding", "true")
        .send()
        .context("Cannot check password exposure")?;
    ensure!(
        response.status().is_success(),
        "Password exposure check failed (HTTP {})",
        response.status()
    );
    let mut bytes = Zeroizing::new(Vec::new());
    response.take(MAX_RANGE + 1).read_to_end(&mut bytes)?;
    ensure!(
        bytes.len() as u64 <= MAX_RANGE,
        "Password exposure reply exceeds its size limit"
    );
    range_count(
        std::str::from_utf8(&bytes).context("Invalid password exposure reply")?,
        &hash[5..],
    )
}

pub(crate) fn range_count(reply: &str, suffix: &str) -> Result<u64> {
    let mut matched = None;
    for line in reply.lines().filter(|line| !line.is_empty()) {
        let (hash, count) = line
            .split_once(':')
            .context("Invalid password exposure reply")?;
        ensure!(
            hash.len() == 35
                && hash
                    .bytes()
                    .all(|byte| byte.is_ascii_hexdigit() && !byte.is_ascii_lowercase())
                && !count.is_empty()
                && count.bytes().all(|byte| byte.is_ascii_digit()),
            "Invalid password exposure reply"
        );
        let count = count
            .parse::<u64>()
            .context("Invalid password exposure count")?;
        if hash == suffix && matched.is_none() {
            matched = Some(count);
        }
    }
    Ok(matched.unwrap_or(0))
}
