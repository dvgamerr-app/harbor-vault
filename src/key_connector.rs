//! Bounded source Key Connector retrieval and SDK user-key unwrap; never persists keys.
use crate::{login_challenge::LoginControl, password_prelogin::property};
use anyhow::{Context, Result, ensure};
use bitwarden_api_key_connector::models::user_key_response_model::UserKeyResponseModel;
use bitwarden_crypto::{EncString, KeyConnectorKey};
use reqwest::{Url, blocking::Client};
use serde_json::Value;
use std::io::Read;
use zeroize::Zeroizing;

pub(crate) mod enrollment;
pub(crate) mod migration;

pub(crate) fn eligible(token: &Value) -> bool {
    let options = property(token, "UserDecryptionOptions");
    property(options, "KeyConnectorOption").is_object()
        && property(options, "HasMasterPassword").as_bool() == Some(false)
        && property(token, "Key")
            .as_str()
            .is_some_and(|key| !key.is_empty())
}
pub(crate) fn unlock(
    client: &Client,
    token: &Value,
    control: &LoginControl,
) -> Result<Zeroizing<Vec<u8>>> {
    control.check()?;
    ensure!(
        eligible(token),
        "This account requires Key Connector enrollment or migration before it can unlock"
    );
    let url = user_keys_url(token)?;
    let wrapped = property(token, "Key")
        .as_str()
        .context("Missing Key Connector wrapped user key")?;
    ensure!(
        wrapped.len() <= 8192,
        "Key Connector wrapping exceeds its size limit"
    );
    let wrapped =
        EncString::parse_strict(wrapped).context("Invalid Key Connector wrapped user key")?;
    let bearer = token["access_token"]
        .as_str()
        .filter(|v| !v.is_empty())
        .context("Missing authenticated SSO bearer")?;
    let response = client
        .get(url)
        .bearer_auth(bearer)
        .header(reqwest::header::ACCEPT, "application/json")
        .header(reqwest::header::CONTENT_TYPE, "application/json")
        .send()
        .map_err(reqwest::Error::without_url)
        .context("Cannot retrieve the Key Connector key")?;
    control.check()?;
    ensure!(
        response.status().is_success(),
        "Key Connector returned {}; the authenticated SSO account is still locked",
        response.status()
    );
    let mut bytes = Zeroizing::new(Vec::new());
    response
        .take(16 * 1024 + 1)
        .read_to_end(&mut bytes)
        .context("Cannot read the Key Connector response")?;
    ensure!(
        bytes.len() <= 16 * 1024,
        "Key Connector response exceeds its size limit"
    );
    let value: UserKeyResponseModel =
        serde_json::from_slice(&bytes).context("Invalid Key Connector response")?;
    ensure!(value.key.len() <= 128, "Invalid Key Connector key length");
    let key = KeyConnectorKey::try_from(value).context("Invalid Key Connector key")?;
    let user = key
        .decrypt_user_key(wrapped)
        .context("Key Connector proof cannot decrypt this account")?;
    control.check()?;
    Ok(Zeroizing::new(user.to_encoded().as_ref().to_vec()))
}

pub(crate) fn user_keys_url(token: &Value) -> Result<Url> {
    let option = property(
        property(token, "UserDecryptionOptions"),
        "KeyConnectorOption",
    );
    let url = property(option, "KeyConnectorUrl")
        .as_str()
        .context("Missing authenticated Key Connector URL")?;
    user_keys_at(url)
}

pub(crate) fn user_keys_at(url: &str) -> Result<Url> {
    ensure!(
        url.len() <= 4096 && !url.chars().any(char::is_control),
        "Invalid Key Connector URL"
    );
    let mut url = Url::parse(url).context("Invalid Key Connector URL")?;
    ensure!(
        url.scheme() == "https"
            && url.host_str().is_some()
            && url.username().is_empty()
            && url.password().is_none()
            && url.query().is_none()
            && url.fragment().is_none(),
        "Key Connector URL must be an absolute HTTPS address without credentials, query or fragment"
    );
    let path = format!("{}/user-keys", url.path().trim_end_matches('/'));
    url.set_path(&path);
    Ok(url)
}
