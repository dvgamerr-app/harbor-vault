//! Source password prelogin and independent account-unlock derivation, scoped to one login attempt.
use crate::server::{self, Endpoints};
use anyhow::{Context, Result, ensure};
use bitwarden_api_identity::models::PasswordPreloginResponseModel;
use reqwest::{StatusCode, blocking::Client};
use serde_json::{Value, json};
use std::io::Read;
use zeroize::Zeroizing;

const FLAG: &str = "pm-27060-password-prelogin-from-sdk";
const MAX_REPLY: u64 = 1024 * 1024;
const MAX_SALT: usize = 1024;
const HOSTED: [&str; 2] = [
    "https://identity.bitwarden.com",
    "https://identity.bitwarden.eu",
];

/// Uses the source BaseResponse precedence, including a present null overriding other spellings.
pub(crate) fn property<'a>(value: &'a Value, name: &str) -> &'a Value {
    let alternative = format!("{}{}", name[..1].to_ascii_lowercase(), &name[1..]);
    for key in [
        name,
        &alternative,
        &name.to_ascii_lowercase(),
        &name.to_ascii_uppercase(),
    ] {
        if let Some(value) = value.get(key) {
            return value;
        }
    }
    &Value::Null
}

fn json_response(response: reqwest::blocking::Response) -> Result<Value> {
    ensure!(
        response.status().is_success(),
        "Password prelogin request failed (HTTP {})",
        response.status()
    );
    let mut bytes = Zeroizing::new(Vec::new());
    response.take(MAX_REPLY + 1).read_to_end(&mut bytes)?;
    ensure!(
        bytes.len() as u64 <= MAX_REPLY,
        "Password prelogin reply exceeds its size limit"
    );
    serde_json::from_slice(&bytes).context("Invalid password prelogin JSON")
}

pub(crate) fn configuration(client: &Client, endpoints: &Endpoints) -> Result<Value> {
    let config = (|| {
        let response = client.get(format!("{}/config", endpoints.api)).send()?;
        if matches!(
            response.status(),
            StatusCode::NOT_FOUND | StatusCode::METHOD_NOT_ALLOWED
        ) {
            return Ok(Value::Null);
        }
        json_response(response)
    })();
    let config = match config {
        Ok(config) => config,
        Err(error) => {
            eprintln!(
                "Cannot load password prelogin configuration; using default email salt: {error:#}"
            );
            return Ok(Value::Null);
        }
    };
    Ok(property(&config, "FeatureStates").clone())
}

pub(crate) struct Prelogin {
    pub settings: Value,
    pub feature_flags: Value,
}

fn parse_settings(response: &Value) -> Result<Value> {
    let mut settings = json!({
        "kdf":property(response, "KdfType"),
        "kdfIterations":property(response, "Iterations"),
    });
    match settings["kdf"].as_u64() {
        Some(0) => {}
        Some(1) => {
            settings["kdfMemory"] = property(response, "Memory").clone();
            settings["kdfParallelism"] = property(response, "Parallelism").clone();
        }
        _ => anyhow::bail!("Unsupported password prelogin KDF"),
    }
    Ok(settings)
}

fn legacy_settings(response: &Value) -> Value {
    json!({
        "kdf":property(response, "Kdf"),
        "kdfIterations":property(response, "KdfIterations"),
        "kdfMemory":property(response, "KdfMemory"),
        "kdfParallelism":property(response, "KdfParallelism"),
    })
}

pub(crate) fn settings(response: &Value) -> Result<Value> {
    let settings = parse_settings(response)?;
    ensure_safe(&settings)?;
    Ok(settings)
}

fn ensure_safe(settings: &Value) -> Result<()> {
    let safe = match settings["kdf"].as_u64() {
        Some(0) => settings["kdfIterations"]
            .as_u64()
            .is_some_and(|n| n >= 5000),
        Some(1) => {
            settings["kdfIterations"].as_u64().is_some_and(|n| n >= 2)
                && settings["kdfMemory"].as_u64().is_some_and(|n| n >= 16)
                && settings["kdfParallelism"].as_u64().is_some_and(|n| n >= 1)
        }
        _ => false,
    };
    ensure!(safe, "Unsafe password prelogin KDF cost");
    Ok(())
}

fn with_salt(mut settings: Value, salt: &str, email: &str) -> Result<Value> {
    ensure!(
        salt.len() <= MAX_SALT,
        "Password derivation salt exceeds its size limit"
    );
    if salt != email {
        settings["kdfSalt"] = salt.into();
    }
    Ok(settings)
}

/// Returns canonical derivation settings; configuration and server salt are resolved only once.
pub(crate) fn fetch(
    client: &Client,
    endpoints: &Endpoints,
    email: &str,
    control: &crate::login_challenge::LoginControl,
) -> Result<Prelogin> {
    control.check()?;
    let feature_flags = configuration(client, endpoints)?;
    let use_sdk_salt = match feature_flags.get(FLAG) {
        None | Some(Value::Null) => false,
        Some(Value::Bool(enabled)) => *enabled,
        Some(_) => anyhow::bail!("Invalid password prelogin feature flag"),
    };
    control.check()?;
    let response = client
        .post(format!("{}/accounts/prelogin/password", endpoints.identity))
        // The US cloud gives an unofficial "desktop" the same made-up settings for every account.
        .header("Bitwarden-Client-Name", "cli")
        .json(&json!({"email":email}))
        .send()
        .context("Cannot reach this server. Check the address and your connection")?;
    control.check()?;
    if matches!(
        response.status(),
        StatusCode::NOT_FOUND | StatusCode::METHOD_NOT_ALLOWED
    ) {
        let response = client
            .post(format!("{}/accounts/prelogin", endpoints.api))
            .json(&json!({"email":email}))
            .send()
            .context("Cannot reach legacy password prelogin")?;
        let response = json_response(response)?;
        return Ok(Prelogin {
            feature_flags,
            settings: legacy_settings(&response),
        });
    }
    let response = json_response(response)?;
    let settings = if property(&response, "KdfSettings").is_null() {
        // Older self-hosted servers answer in this shape. The cloud uses it only for made-up
        // settings, for example after too many requests, and they make the right password fail.
        ensure!(
            !HOSTED.contains(&endpoints.identity.as_str()),
            "Bitwarden did not return the encryption settings of this account. Wait a few minutes, then sign in again"
        );
        let settings = legacy_settings(&response);
        ensure_safe(&settings)?;
        settings
    } else if use_sdk_salt {
        let response: PasswordPreloginResponseModel = serde_json::from_value(response)
            .map_err(|_| anyhow::anyhow!("Invalid SDK password prelogin response"))?;
        let kdf = response
            .kdf_settings
            .context("Missing password prelogin KDF settings")?;
        let kdf = settings(&serde_json::to_value(kdf)?)?;
        with_salt(kdf, response.salt.as_deref().unwrap_or(email), email)?
    } else {
        settings(property(&response, "KdfSettings"))?
    };
    Ok(Prelogin {
        settings,
        feature_flags,
    })
}

/// Reads the same optional derivation salt from login settings or authenticated cache metadata.
pub(crate) fn salt<'a>(settings: &'a Value, email: &'a str) -> Result<&'a str> {
    match settings.get("kdfSalt") {
        None => Ok(email),
        Some(Value::String(salt)) if salt.len() <= MAX_SALT => Ok(salt),
        _ => anyhow::bail!("Invalid password derivation salt"),
    }
}

/// Unwraps the account key using authoritative nested unlock data when supplied.
pub(crate) fn account_key(
    token: &Value,
    password: &str,
    authentication_master: &[u8; 32],
) -> Result<Zeroizing<Vec<u8>>> {
    let options = property(token, "UserDecryptionOptions");
    ensure!(
        options.is_null() || options.is_object(),
        "Invalid account decryption options"
    );
    let unlock = property(options, "MasterPasswordUnlock");
    if unlock.is_null() {
        return server::decrypt(
            property(token, "Key")
                .as_str()
                .context("Missing encrypted account key")?,
            &server::stretch(authentication_master),
        );
    }
    let salt = property(unlock, "Salt")
        .as_str()
        .context("Missing master password unlock salt")?;
    ensure!(salt.len() <= MAX_SALT, "Unlock salt exceeds its size limit");
    let settings = settings(property(unlock, "Kdf"))?;
    let master = server::derive_unlock(password, salt, &settings)?;
    let encrypted = property(unlock, "MasterKeyEncryptedUserKey")
        .as_str()
        .context("Missing master password encrypted account key")?;
    server::decrypt(encrypted, &server::stretch(&*master))
}
