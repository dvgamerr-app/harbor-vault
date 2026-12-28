//! Sign-in with an account passkey, which can also hold the key that opens the vault.
use super::*;
use crate::webauthn_login::{Request, assert, login_salt};
use base64::{Engine, engine::general_purpose::STANDARD};

impl Pending {
    /// Asks Windows for an account passkey and signs in with it. The account stays locked until
    /// [`Self::unlock_with_passkey`] or another unlock method.
    pub(crate) fn sign_in_with_passkey(
        address: &str,
        device: &str,
        control: Arc<LoginControl>,
    ) -> Result<Self> {
        control.begin()?;
        let endpoints = Endpoints::new(address)?;
        let client = Session::client()?;
        let feature_flags = password_prelogin::configuration(&client, &endpoints)?;
        control.check()?;
        let response = client
            .get(format!(
                "{}/accounts/webauthn/assertion-options",
                endpoints.identity
            ))
            .send()
            .context("Cannot reach server login")?;
        ensure!(
            response.status() != StatusCode::NOT_FOUND,
            "This server does not support logging in with a passkey"
        );
        let options = Json(server::response(response)?);
        let proof = property(&options.0, "Token")
            .as_str()
            .context("Invalid passkey challenge")?;
        let request = Request::login(property(&options.0, "Options"), &endpoints.identity)?;
        let assertion = assert(&request, Some(&login_salt()))
            .context("Passkey authentication failed or was cancelled")?;
        control.check()?;
        let answer = Zeroizing::new(request.login_token(&assertion));
        let form = [
            ("grant_type", "webauthn"),
            ("token", proof),
            ("deviceResponse", answer.as_str()),
            ("scope", "api offline_access"),
            ("client_id", "desktop"),
            ("deviceType", login_challenge::device_type()),
            ("deviceIdentifier", device),
            ("deviceName", "Harbor Vault"),
        ];
        let response = client
            .post(format!("{}/connect/token", endpoints.identity))
            .header("Device-Type", login_challenge::device_type())
            .form(&form)
            .send()
            .context("Cannot reach server login")?;
        let (status, token) = login_challenge::token_reply(response)?;
        ensure!(
            token.0["TwoFactorProviders2"]
                .as_object()
                .is_none_or(serde_json::Map::is_empty),
            "Two-step login is not supported with a passkey. Log in with your master password"
        );
        if status != StatusCode::OK {
            // Explains outdated apps and required single sign-on; other refusals are the passkey.
            login_challenge::classify(status, &token.0)
                .context("The server did not accept this passkey")?;
        }
        let mut pending = Self {
            client,
            endpoints,
            email: String::new(),
            organization: String::new(),
            device: device.into(),
            browser_url: String::new(),
            feature_flags,
            control,
            store: None,
            expires: Instant::now() + login_challenge::LOGIN_TIMEOUT,
            phase: Phase::Closed,
            checkpoint_base: None,
            connector_confirmation: None,
            migration: None,
            initial_password: None,
            tde_registration: None,
        };
        let mut grant = pending.authenticated(token)?;
        if let Some(secret) = &assertion.secret {
            let option = property(
                property(&grant.token.0, "UserDecryptionOptions"),
                "WebAuthnPrfOption",
            );
            if !option.is_null() {
                grant.approved_key = Some(crate::trusted_device::decrypt_option(
                    &stretch(secret)?,
                    option,
                )?);
            }
        }
        pending.email.clone_from(&grant.email);
        pending.phase = Phase::Grant(grant);
        Ok(pending)
    }

    /// Opens the vault when the passkey holds its key.
    pub(crate) fn unlock_with_passkey(
        &mut self,
        base: &std::path::Path,
        commit: &crate::vault_transfer::TransferControl,
    ) -> Result<Option<LoginGrant>> {
        let Phase::Grant(grant) = &self.phase else {
            anyhow::bail!("Log in with a passkey first");
        };
        if grant.approved_key.is_none() {
            return Ok(None);
        }
        let result = self.unlock_device_key(base, commit);
        if let Phase::Grant(grant) = &mut self.phase {
            // After a failure the account's other unlock methods are offered.
            grant.approved_key = None;
        }
        result.map(Some)
    }
}

/// The encryption and authentication keys that belong to a passkey secret, in Base64.
fn stretch(secret: &[u8]) -> Result<Zeroizing<String>> {
    struct Length;
    impl ring::hkdf::KeyType for Length {
        fn len(&self) -> usize {
            32
        }
    }
    ensure!(secret.len() == 32, "Invalid passkey secret");
    let secret = ring::hkdf::Prk::new_less_safe(ring::hkdf::HKDF_SHA256, secret);
    let mut key = Zeroizing::new([0; 64]);
    for (half, info) in key.as_chunks_mut::<32>().0.iter_mut().zip([b"enc", b"mac"]) {
        secret
            .expand(&[info], Length)
            .and_then(|part| part.fill(half))
            .map_err(|_| anyhow::anyhow!("Cannot derive the passkey encryption key"))?;
    }
    Ok(Zeroizing::new(STANDARD.encode(*key)))
}
