//! Unauthenticated password-hint requests and the source two-step recovery handoff.
use crate::server::{Endpoints, Session};
use anyhow::{Context, Result, ensure};
use std::io::Read;

/// Validates the source hint form without changing the entered email's case or content.
pub fn validate_hint_email(email: &str) -> Result<()> {
    ensure!(!email.is_empty(), "Email address is required.");
    ensure!(
        email.contains('@') && email.len() <= 320 && !email.chars().any(char::is_control),
        "Invalid email address."
    );
    Ok(())
}

/// Requests a hint email; this operation never authenticates or changes a vault.
pub fn request_password_hint(address: &str, email: &str) -> Result<()> {
    validate_hint_email(email)?;
    let endpoints = Endpoints::new(address)?;
    let response = Session::client()?
        .post(format!("{}/accounts/password-hint", endpoints.api))
        .json(&serde_json::json!({"email":email}))
        .send()
        .context("Cannot reach server for password hint")?;
    let status = response.status();
    if status.is_success() {
        return Ok(());
    }
    // A server without email answers with the hint itself in this message.
    let mut bytes = zeroize::Zeroizing::new(Vec::new());
    response.take(64 * 1024).read_to_end(&mut bytes)?;
    let reply: serde_json::Value = serde_json::from_slice(&bytes).unwrap_or_default();
    let reason = crate::server::failure_reason(&reply);
    ensure!(
        !reason.is_empty(),
        "Password hint request failed (HTTP {status}). Try again."
    );
    anyhow::bail!("Server answered the hint request: {reason}")
}

/// Checks that a server answers its public config endpoint; sends no credentials.
pub fn probe_server(address: &str) -> Result<()> {
    let endpoints = Endpoints::new(address)?;
    let response = Session::client()?
        .get(format!("{}/config", endpoints.api))
        .send()
        .context("Cannot reach this server. Check the address and your connection")?;
    ensure!(
        response.status().is_success(),
        "This address is not a Bitwarden-compatible server (HTTP {})",
        response.status()
    );
    Ok(())
}

/// Builds the source recovery URL without sending credentials or tokens to a browser.
pub fn recovery_url(address: &str) -> Result<String> {
    let endpoints = Endpoints::new(address)?;
    let base = match address {
        "Bitwarden US" => "https://vault.bitwarden.com",
        "Bitwarden EU" => "https://vault.bitwarden.eu",
        _ => endpoints
            .api
            .strip_suffix("/api")
            .context("Invalid web vault environment")?,
    };
    Ok(format!("{base}/#/recover-2fa"))
}
