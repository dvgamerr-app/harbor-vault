//! FIDO2 WebAuthn two-step sign-in (provider 7) through the Windows security key dialog.
use anyhow::{Context, Result, ensure};
use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use reqwest::Url;
use serde_json::{Value, json};

/// A server assertion challenge, already checked against the server the user signs in to.
pub(crate) struct Request {
    pub rp_id: String,
    pub app_id: Option<String>,
    pub client_data: Vec<u8>,
    pub allow: Vec<Vec<u8>>,
    pub user_verification: String,
    pub timeout_ms: u32,
}
/// What the authenticator returned for a [`Request`].
pub(crate) struct Assertion {
    pub credential_id: Vec<u8>,
    pub authenticator_data: Vec<u8>,
    pub signature: Vec<u8>,
    pub used_app_id: bool,
}

/// The web vault origin, which the server requires in `clientDataJSON`.
fn web_origin(identity: &str) -> Result<Url> {
    let origin = match identity {
        "https://identity.bitwarden.com" => "https://vault.bitwarden.com".into(),
        "https://identity.bitwarden.eu" => "https://vault.bitwarden.eu".into(),
        _ => Url::parse(identity)?.origin().ascii_serialization(),
    };
    Ok(Url::parse(&origin)?)
}

fn decode(value: &Value) -> Result<Vec<u8>> {
    let text = value.as_str().context("Invalid security key challenge")?;
    URL_SAFE_NO_PAD
        .decode(text.trim_end_matches('='))
        .context("Invalid security key challenge encoding")
}

impl Request {
    /// # Errors
    /// Rejects malformed options and relying parties that do not belong to the sign-in server,
    /// because Windows does not check them for native applications.
    pub(crate) fn new(options: &Value, identity: &str) -> Result<Self> {
        let origin = web_origin(identity)?;
        let host = origin.host_str().context("Missing server host")?;
        let origin = origin.origin().ascii_serialization();
        let rp_id = options["rpId"]
            .as_str()
            .context("Missing security key relying party")?;
        ensure!(
            host == rp_id || (rp_id.contains('.') && host.ends_with(&format!(".{rp_id}"))),
            "The security key challenge is for a different server"
        );
        let app_id = options["extensions"]["appid"].as_str().map(str::to_owned);
        ensure!(
            app_id
                .as_ref()
                .is_none_or(|id| id.starts_with(&format!("{origin}/"))),
            "The security key challenge is for a different server"
        );
        let challenge = URL_SAFE_NO_PAD.encode(decode(&options["challenge"])?);
        let allow = options["allowCredentials"]
            .as_array()
            .filter(|list| !list.is_empty())
            .context("No security key is registered for this account")?
            .iter()
            .map(|entry| decode(&entry["id"]))
            .collect::<Result<_>>()?;
        Ok(Self {
            rp_id: rp_id.to_owned(),
            app_id,
            client_data: serde_json::to_vec(&json!({
                "type": "webauthn.get",
                "challenge": challenge,
                "origin": origin,
                "crossOrigin": false,
            }))?,
            allow,
            user_verification: options["userVerification"]
                .as_str()
                .unwrap_or_default()
                .to_owned(),
            timeout_ms: options["timeout"]
                .as_u64()
                .and_then(|value| u32::try_from(value).ok())
                .unwrap_or(60_000),
        })
    }

    /// The `twoFactorToken` value, in the web connector's format.
    pub(crate) fn token(&self, assertion: &Assertion) -> String {
        let id = URL_SAFE_NO_PAD.encode(&assertion.credential_id);
        let extensions = if assertion.used_app_id {
            json!({"appid": true})
        } else {
            json!({})
        };
        json!({
            "id": id,
            "rawId": id,
            "type": "public-key",
            "extensions": extensions,
            "response": {
                "authenticatorData": URL_SAFE_NO_PAD.encode(&assertion.authenticator_data),
                "clientDataJson": URL_SAFE_NO_PAD.encode(&self.client_data),
                "signature": URL_SAFE_NO_PAD.encode(&assertion.signature),
            },
        })
        .to_string()
    }
}

/// Shows the Windows security key dialog over the foreground window and blocks until it closes.
///
/// # Errors
/// Returns cancellation, timeout and authenticator failures.
#[cfg(target_os = "windows")]
pub(crate) fn assert(request: &Request) -> Result<Assertion> {
    use std::ptr::{null, null_mut};
    use windows_sys::Win32::{
        Networking::WindowsWebServices::*, UI::WindowsAndMessaging::GetForegroundWindow,
    };

    let wide = |text: &str| text.encode_utf16().chain([0]).collect::<Vec<u16>>();
    let rp_id = wide(&request.rp_id);
    let app_id = request.app_id.as_deref().map(wide);
    let mut client_data = request.client_data.clone();
    let mut ids = request.allow.clone();
    let mut credentials: Vec<_> = ids
        .iter_mut()
        .map(|id| WEBAUTHN_CREDENTIAL {
            dwVersion: WEBAUTHN_CREDENTIAL_CURRENT_VERSION,
            cbId: id.len() as u32,
            pbId: id.as_mut_ptr(),
            pwszCredentialType: WEBAUTHN_CREDENTIAL_TYPE_PUBLIC_KEY,
        })
        .collect();
    let client = WEBAUTHN_CLIENT_DATA {
        dwVersion: WEBAUTHN_CLIENT_DATA_CURRENT_VERSION,
        cbClientDataJSON: client_data.len() as u32,
        pbClientDataJSON: client_data.as_mut_ptr(),
        pwszHashAlgId: WEBAUTHN_HASH_ALGORITHM_SHA_256,
    };
    let mut used_app_id = 0;
    let options = WEBAUTHN_AUTHENTICATOR_GET_ASSERTION_OPTIONS {
        // Version 2 is the first with the legacy U2F application identifier.
        dwVersion: WEBAUTHN_AUTHENTICATOR_GET_ASSERTION_OPTIONS_VERSION_2,
        dwTimeoutMilliseconds: request.timeout_ms,
        CredentialList: WEBAUTHN_CREDENTIALS {
            cCredentials: credentials.len() as u32,
            pCredentials: credentials.as_mut_ptr(),
        },
        dwUserVerificationRequirement: match request.user_verification.as_str() {
            "required" => WEBAUTHN_USER_VERIFICATION_REQUIREMENT_REQUIRED,
            "preferred" => WEBAUTHN_USER_VERIFICATION_REQUIREMENT_PREFERRED,
            "discouraged" => WEBAUTHN_USER_VERIFICATION_REQUIREMENT_DISCOURAGED,
            _ => WEBAUTHN_USER_VERIFICATION_REQUIREMENT_ANY,
        },
        pwszU2fAppId: app_id.as_ref().map_or(null(), |id| id.as_ptr()),
        pbU2fAppId: if app_id.is_some() {
            &mut used_app_id
        } else {
            null_mut()
        },
        ..Default::default()
    };
    let mut result = null_mut();
    // SAFETY: every pointer refers to a local that outlives this blocking call.
    let status = unsafe {
        WebAuthNAuthenticatorGetAssertion(
            GetForegroundWindow(),
            rp_id.as_ptr(),
            &client,
            &options,
            &mut result,
        )
    };
    ensure!(
        status >= 0 && !result.is_null(),
        "Windows security key error 0x{status:08X}"
    );
    let copy = |pointer: *const u8, length: u32| {
        if pointer.is_null() {
            Vec::new()
        } else {
            // SAFETY: Windows returns `length` readable bytes until the assertion is freed.
            unsafe { std::slice::from_raw_parts(pointer, length as usize) }.to_vec()
        }
    };
    // SAFETY: a successful call returned a valid assertion, freed exactly once below.
    let found = unsafe { &*result };
    let assertion = Assertion {
        credential_id: copy(found.Credential.pbId, found.Credential.cbId),
        authenticator_data: copy(found.pbAuthenticatorData, found.cbAuthenticatorData),
        signature: copy(found.pbSignature, found.cbSignature),
        used_app_id: used_app_id != 0,
    };
    // SAFETY: `result` came from the call above and is not used afterwards.
    unsafe { WebAuthNFreeAssertion(result) };
    Ok(assertion)
}

/// # Errors
/// Always: only the Windows security key dialog is supported.
#[cfg(not(target_os = "windows"))]
pub(crate) fn assert(_request: &Request) -> Result<Assertion> {
    anyhow::bail!("Security key (FIDO2 WebAuthn) sign-in is supported only on Windows")
}
