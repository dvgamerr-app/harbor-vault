//! Refreshes only the bearer credentials of a protected locked-account record.
use crate::{
    authenticated_account::{self, Snapshot},
    login_challenge::{self, LoginControl},
    password_prelogin::property,
    server::Endpoints,
    vault_transfer::Json,
};
use anyhow::{Context, Result, ensure};
use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use reqwest::{StatusCode, blocking::Client};
use serde_json::Value;
use std::{path::Path, time::Instant};
use zeroize::Zeroizing;

/// Source TokenService refreshes when fewer than five minutes remain.
const REFRESH_WINDOW: i64 = 5 * 60;
const MAX_TOKEN: usize = 32 * 1024;

#[derive(Debug)]
pub(crate) struct SessionExpired;
impl std::fmt::Display for SessionExpired {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("SSO session expired. Sign in again")
    }
}
impl std::error::Error for SessionExpired {}

fn credential<'a>(value: &'a Value, name: &str) -> Result<&'a str> {
    let value = property(value, name)
        .as_str()
        .filter(|v| !v.is_empty() && v.len() <= MAX_TOKEN && !v.chars().any(char::is_control))
        .context("Invalid SSO refresh credential")?;
    Ok(value)
}

fn lifetime(reply: &Value, received: i64) -> Result<u64> {
    let seconds = property(reply, "Expires_in");
    let seconds = if seconds.is_null() {
        let access = credential(reply, "Access_token")?;
        let mut parts = access.split('.');
        let _ = parts.next();
        let payload = parts.next().context("Missing refreshed token expiry")?;
        ensure!(
            parts.next().is_some() && parts.next().is_none(),
            "Invalid refreshed token structure"
        );
        let payload = Zeroizing::new(URL_SAFE_NO_PAD.decode(payload)?);
        let claims = Json(serde_json::from_slice(&payload)?);
        let expires = claims.0["exp"]
            .as_i64()
            .context("Missing refreshed token expiry")?;
        u64::try_from(
            expires
                .checked_sub(received)
                .context("Invalid token expiry")?,
        )?
    } else {
        seconds
            .as_u64()
            .context("Invalid refreshed token lifetime")?
    };
    ensure!(
        seconds > 0 && seconds <= 86400,
        "Invalid refreshed token lifetime"
    );
    Ok(seconds)
}

pub(super) fn restore(
    client: &Client,
    endpoints: &Endpoints,
    base: &Path,
    snapshot: &mut Snapshot,
    token: &mut Json,
    control: &LoginControl,
) -> Result<bool> {
    if snapshot.seconds_remaining()? >= REFRESH_WINDOW {
        return Ok(false);
    }
    control.check()?;
    let response = client
        .post(format!("{}/connect/token", endpoints.identity))
        .header("Device-Type", login_challenge::device_type())
        .header(reqwest::header::ACCEPT, "application/json")
        .form(&[
            ("grant_type", "refresh_token"),
            ("client_id", "desktop"),
            ("refresh_token", credential(&token.0, "Refresh_token")?),
        ])
        .send()
        .context("Cannot refresh locked SSO account")?;
    let received = chrono::Utc::now().timestamp();
    let received_at = Instant::now();
    let (status, reply) = login_challenge::token_reply(response)?;
    // After success the old refresh token may be spent: save the new one before honoring Cancel.
    if status != StatusCode::OK {
        control.check()?;
    }
    if status == StatusCode::BAD_REQUEST && reply.0["error"].as_str() == Some("invalid_grant") {
        return Err(SessionExpired.into());
    }
    ensure!(
        status == StatusCode::OK,
        "Server rejected SSO token refresh"
    );
    ensure!(
        credential(&reply.0, "Token_type")?.eq_ignore_ascii_case("Bearer"),
        "Unsupported refreshed SSO token type"
    );
    let access = credential(&reply.0, "Access_token")?;
    let seconds = lifetime(&reply.0, received)?;
    ensure!(
        received_at.elapsed().as_secs() < seconds,
        "Refreshed SSO token already expired"
    );
    let mut updated = Json(token.0.clone());
    updated.0["access_token"] = access.into();
    updated.0["token_type"] = "Bearer".into();
    updated.0["expires_in"] = seconds.into();
    if let Some(refresh) = property(&reply.0, "Refresh_token")
        .as_str()
        .filter(|value| !value.is_empty())
    {
        ensure!(
            refresh.len() <= MAX_TOKEN && !refresh.chars().any(char::is_control),
            "Invalid rotated SSO refresh token"
        );
        updated.0["refresh_token"] = refresh.into();
    }
    snapshot.expires_at = received
        .checked_add(i64::try_from(seconds)?)
        .context("Invalid refreshed SSO expiry")?;
    snapshot.token = Zeroizing::new(serde_json::to_string(&updated.0)?);
    *token = updated;
    // A rotated refresh token must survive a later profile/network failure.
    authenticated_account::save(base, snapshot)
        .context("Authenticated again, but cannot remember the refreshed SSO account")?;
    control.check()?;
    Ok(true)
}
