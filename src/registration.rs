//! Native registration services; account creation does not authenticate or write a local vault.
mod preflight;
mod strength;
use crate::{
    server::{Endpoints, Session},
    vault_transfer::Json,
};
use anyhow::{Context, Result, ensure};
use bitwarden_api_identity::models::{
    MasterPasswordAuthenticationDataRequestModel, MasterPasswordUnlockDataRequestModel,
    RegisterFinishRequestModel, RegisterFinishResponseModel,
};
use bitwarden_core::key_management::{
    MasterPasswordAuthenticationData, MasterPasswordUnlockData,
    account_cryptographic_state::WrappedAccountCryptographicState,
};
use bitwarden_crypto::Kdf;
pub use preflight::{
    Settings, VerificationLink, breach_client, password_breaches, password_breaches_with,
    validate_password_form,
};
use reqwest::blocking::{Client, Response};
use serde_json::{Value, json};
use std::{fmt, io::Read, sync::OnceLock};
pub use strength::password_strength;
use zeroize::Zeroizing;

const MAX_REPLY_BYTES: u64 = 64 * 1024;
const MAX_TOKEN_BYTES: usize = 16 * 1024;

/// Explicit opt-in for the source registration marketing checkbox.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum MarketingConsent {
    #[default]
    Declined,
    Granted,
}

/// Source start-route result; a finish proof remains in memory, scoped to its server and email.
#[derive(Debug)]
pub enum StartResult {
    CheckEmail,
    Finish(Registration),
}

/// A verified or verification-disabled registration context, containing no generated account keys.
pub struct Registration {
    client: Client,
    endpoints: Endpoints,
    email: String,
    token: Zeroizing<String>,
}

impl fmt::Debug for Registration {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Registration").finish_non_exhaustive()
    }
}

/// Validates the source required/Angular-email form without trimming or changing its case.
///
/// # Errors
/// Returns an error for missing, malformed or overlong addresses.
pub fn validate_email(email: &str) -> Result<()> {
    static EMAIL: OnceLock<regex::Regex> = OnceLock::new();
    let pattern = EMAIL.get_or_init(|| {
        regex::Regex::new(
            r"^[a-zA-Z0-9!#$%&'*+/=?^_`{|}~-]+(?:\.[a-zA-Z0-9!#$%&'*+/=?^_`{|}~-]+)*@(?:[a-zA-Z0-9](?:[a-zA-Z0-9-]{0,61}[a-zA-Z0-9])?\.)*[a-zA-Z0-9](?:[a-zA-Z0-9-]{0,61}[a-zA-Z0-9])?$",
        )
        .expect("Registration email pattern is valid")
    });
    ensure!(!email.is_empty(), "Email address is required.");
    ensure!(
        email.len() <= 254
            && email
                .split('@')
                .next()
                .is_some_and(|local| local.len() <= 64)
            && pattern.is_match(email),
        "Invalid email address."
    );
    Ok(())
}

fn validate_token(token: &str) -> Result<()> {
    ensure!(
        !token.is_empty() && token.len() <= MAX_TOKEN_BYTES && !token.chars().any(char::is_control),
        "Invalid registration verification token"
    );
    Ok(())
}

pub(crate) fn registration_kdf(api: &str) -> Result<Kdf> {
    let url = reqwest::Url::parse(api)?;
    let host = url.host_str().context("Missing registration server host")?;
    // The source's pinned WASM SDK keeps PBKDF2 for self-hosted and government accounts.
    if ["bitwarden.com", "bitwarden.eu"]
        .iter()
        .any(|domain| host == *domain || host.ends_with(&format!(".{domain}")))
    {
        Ok(Kdf::default_argon2())
    } else {
        Ok(Kdf::default_pbkdf2())
    }
}

fn checked_response(response: Response) -> Result<Response> {
    if response.status() == reqwest::StatusCode::BAD_REQUEST {
        let bytes = reply_bytes(response)?;
        let value: Value = serde_json::from_slice(&bytes).unwrap_or(Value::Null);
        let nested = crate::password_prelogin::property(&value, "ErrorModel");
        let model = if nested.is_object() { nested } else { &value };
        if crate::password_prelogin::property(model, "Message")
            .as_str()
            .is_some_and(|message| message.contains("Expired link"))
        {
            return Err(LinkExpired.into());
        }
        let reason = crate::server::failure_reason(model);
        if !reason.is_empty() {
            anyhow::bail!("Server rejected registration: {reason}");
        }
        anyhow::bail!("Registration request failed (HTTP 400 Bad Request). Try again.");
    }
    ensure!(
        response.status().is_success(),
        "Registration request failed (HTTP {}). Try again.",
        response.status()
    );
    Ok(response)
}

/// A server-classified expired verification link; the response text is never exposed.
#[derive(Debug)]
pub struct LinkExpired;
impl fmt::Display for LinkExpired {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("This verification link has expired. Request a new email.")
    }
}
impl std::error::Error for LinkExpired {}

fn reply_bytes(response: Response) -> Result<Zeroizing<Vec<u8>>> {
    let mut bytes = Zeroizing::new(Vec::new());
    response.take(MAX_REPLY_BYTES + 1).read_to_end(&mut bytes)?;
    ensure!(
        bytes.len() as u64 <= MAX_REPLY_BYTES,
        "Registration reply exceeds its size limit"
    );
    Ok(bytes)
}

/// Starts account registration against the selected identity service, without a bearer token.
///
/// # Errors
/// Returns validation, transport or server errors; it never changes local account data.
pub fn start(
    address: &str,
    email: &str,
    name: &str,
    marketing: MarketingConsent,
) -> Result<StartResult> {
    validate_email(email)?;
    ensure!(name.len() <= 1024, "Name exceeds its size limit");
    let endpoints = Endpoints::new(address)?;
    let client = Session::client()?;
    let body = Json(json!({
        "email":email,
        "name":if name.is_empty() { Value::Null } else { Value::String(name.into()) },
        "receiveMarketingEmails":marketing == MarketingConsent::Granted,
    }));
    let response = checked_response(
        client
            .post(format!(
                "{}/accounts/register/send-verification-email",
                endpoints.identity
            ))
            .json(&body.0)
            .send()
            .context("Cannot reach registration service")?,
    )?;
    if response.status() == reqwest::StatusCode::NO_CONTENT {
        return Ok(StartResult::CheckEmail);
    }
    // Servers send the bare token as text/plain; JSON replies carry it quoted, or null.
    let plain_text = response
        .headers()
        .get(reqwest::header::CONTENT_TYPE)
        .and_then(|value| value.to_str().ok())
        .is_some_and(|value| value.starts_with("text/plain"));
    let bytes = reply_bytes(response)?;
    let reply = Json(if plain_text {
        Value::String(
            std::str::from_utf8(&bytes)
                .context("Invalid registration reply")?
                .to_owned(),
        )
    } else {
        serde_json::from_slice(&bytes).context("Invalid registration reply")?
    });
    match &reply.0 {
        Value::Null => Ok(StartResult::CheckEmail),
        Value::String(token) => {
            validate_token(token)?;
            Ok(StartResult::Finish(Registration {
                client,
                endpoints,
                email: email.into(),
                token: Zeroizing::new(token.clone()),
            }))
        }
        _ => anyhow::bail!("Invalid registration reply"),
    }
}

impl Registration {
    /// Marks the source email verification link as clicked before showing the password form.
    ///
    /// # Errors
    /// Returns validation or server errors, including expired or rejected verification links.
    pub fn verify_email(address: &str, email: &str, token: &str) -> Result<Self> {
        validate_email(email)?;
        validate_token(token)?;
        let endpoints = Endpoints::new(address)?;
        let client = Session::client()?;
        let body = Json(json!({"email":email,"emailVerificationToken":token}));
        checked_response(
            client
                .post(format!(
                    "{}/accounts/register/verification-email-clicked",
                    endpoints.identity
                ))
                .json(&body.0)
                .send()
                .context("Cannot verify registration email")?,
        )?;
        Ok(Self {
            client,
            endpoints,
            email: email.into(),
            token: Zeroizing::new(token.into()),
        })
    }

    /// Returns the email bound to this registration without exposing its verification token.
    pub fn email(&self) -> &str {
        &self.email
    }

    /// Creates source V2 account keys and posts the source SDK registration-finish model.
    /// The caller must separately sign in after success; this never opens or caches a vault.
    ///
    /// # Errors
    /// Returns validation, cryptographic generation or identity-service errors.
    pub fn finish(&self, password: &str, hint: Option<&str>) -> Result<()> {
        validate_password_form(password, password, hint)?;
        let body = self.finish_body(password, hint)?;
        let response = checked_response(
            self.client
                .post(format!(
                    "{}/accounts/register/finish",
                    self.endpoints.identity
                ))
                .json(&body.0)
                .send()
                .context("Cannot finish account registration")?,
        )?;
        let bytes = reply_bytes(response)?;
        serde_json::from_slice::<RegisterFinishResponseModel>(&bytes)
            .context("Invalid registration finish reply")?;
        Ok(())
    }

    fn finish_body(&self, password: &str, hint: Option<&str>) -> Result<Json> {
        let settings = bitwarden_core::ClientSettings {
            api_url: self.endpoints.api.clone(),
            identity_url: self.endpoints.identity.clone(),
            ..Default::default()
        };
        let sdk = bitwarden_core::Client::new(Some(settings));
        let mut context = sdk.internal.get_key_store().context_mut();
        let (user_key, state) = WrappedAccountCryptographicState::make(&mut context)
            .map_err(|_| anyhow::anyhow!("Cannot create registration cryptographic keys"))?;
        let kdf = registration_kdf(&self.endpoints.api)?;
        let salt = self.email.trim().to_lowercase();
        let unlock_data =
            MasterPasswordUnlockData::derive(password, &kdf, &salt, user_key, &context)
                .map_err(|_| anyhow::anyhow!("Cannot create registration unlock data"))?;
        let authentication_data =
            MasterPasswordAuthenticationData::derive(password, &kdf, &salt)
                .map_err(|_| anyhow::anyhow!("Cannot create registration authentication data"))?;
        let account_keys = state
            .to_request_model(&user_key, &mut context)
            .map_err(|_| anyhow::anyhow!("Cannot create registration account key model"))?;
        let unlock = MasterPasswordUnlockDataRequestModel::from(&unlock_data);
        let authentication =
            MasterPasswordAuthenticationDataRequestModel::from(&authentication_data);
        let account_keys = serde_json::from_value(serde_json::to_value(&account_keys)?)
            .context("Cannot convert registration account keys")?;
        let request = RegisterFinishRequestModel {
            email: Some(self.email.clone()),
            master_password_hint: hint.map(str::to_owned),
            email_verification_token: Some(self.token.to_string()),
            master_password_unlock: Some(Box::new(unlock)),
            master_password_authentication: Some(Box::new(authentication)),
            account_keys: Some(Box::new(account_keys)),
            ..Default::default()
        };
        Ok(Json(serde_json::to_value(request)?))
    }
}
