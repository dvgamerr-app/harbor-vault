//! Restricted authenticated master-password updates without opening the vault.
use crate::{
    password_policy::Policy,
    password_prelogin::{self, property},
    registration,
    server::{self, Endpoints, SavedAccount},
    signup::Risk,
    vault_transfer::{Json, TransferControl},
};
use anyhow::{Context as _, Result, ensure};
use base64::{Engine, engine::general_purpose::STANDARD};
use bitwarden_api_identity::models::MasterPasswordUnlockDataRequestModel;
use bitwarden_core::key_management::MasterPasswordUnlockData;
use bitwarden_crypto::{BitwardenLegacyKeyBytes, Kdf, SymmetricCryptoKey};
use reqwest::{Method, blocking::Client};
use serde_json::{Value, json};
use std::{
    fmt,
    num::NonZeroU32,
    time::{Duration, Instant},
};
use zeroize::{Zeroize, Zeroizing};

/// Source reason for the mandatory update card.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reason {
    Policy,
    Administrator,
    /// The user asked for it from an open vault.
    Voluntary,
}
/// A completed update never repeats its HTTP request during sign-out cleanup.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Step {
    Form,
    Confirm(Risk),
    Updated,
}
/// Public form state contains no key, bearer or password.
#[derive(Clone, Debug)]
pub struct View {
    pub email: String,
    pub reason: Reason,
    pub policy: Policy,
    pub step: Step,
}
/// Owned form secrets; never serialized or exposed through Debug.
pub struct Form {
    pub current: Zeroizing<String>,
    pub new: crate::signup::PasswordForm,
}

pub(crate) struct LoginContext {
    pub client: Client,
    pub endpoints: Endpoints,
    pub email: String,
    pub settings: Value,
    pub key: Zeroizing<Vec<u8>>,
    pub token: Json,
    pub feature_flags: Value,
    pub reason: Reason,
}
pub(crate) struct VoluntaryContext {
    pub client: Client,
    pub endpoints: Endpoints,
    pub email: String,
    pub sync: Json,
    pub key: Zeroizing<Vec<u8>>,
    pub access: Zeroizing<String>,
    pub expires: Instant,
    pub proof: crate::server_cache::Cache,
}
enum Phase {
    Form,
    Ready(Form, Risk),
    Updated,
}
/// Owns only a restricted grant; it cannot read or mutate vault items.
pub struct Pending {
    client: Client,
    endpoints: Endpoints,
    account: SavedAccount,
    email: String,
    settings: Value,
    change_settings: Value,
    change_salt: String,
    original_unlock: Json,
    /// Checks the current password of a vault that was open.
    proof: Option<crate::server_cache::Cache>,
    key: Zeroizing<Vec<u8>>,
    access: Zeroizing<String>,
    expires: Instant,
    reason: Reason,
    policy: Policy,
    phase: Phase,
}
impl fmt::Debug for Pending {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("PendingPasswordChange")
            .finish_non_exhaustive()
    }
}
impl Pending {
    pub(crate) fn new(context: LoginContext) -> Result<Self> {
        let LoginContext {
            client,
            endpoints,
            email,
            settings,
            key,
            token,
            feature_flags,
            reason,
        } = context;
        let access = Zeroizing::new(
            token.0["access_token"]
                .as_str()
                .context("Missing password-change grant")?
                .to_owned(),
        );
        let change_settings = json!({"kdf":property(&token.0,"Kdf"),"kdfIterations":property(&token.0,"KdfIterations"),"kdfMemory":property(&token.0,"KdfMemory"),"kdfParallelism":property(&token.0,"KdfParallelism")});
        server::validate_kdf(&change_settings)?;
        let expires = Instant::now()
            + Duration::from_secs(token.0["expires_in"].as_u64().unwrap_or(3600).min(86400));
        ensure!(
            Instant::now() < expires,
            "Password-change session expired. Sign in again"
        );
        let sync = Json(server::response(
            client
                .get(format!("{}/sync?excludeDomains=true", endpoints.api))
                .bearer_auth(access.as_str())
                .send()
                .context("Cannot load password requirements")?,
        )?);
        let profile = &sync.0["profile"];
        let id = property(profile, "Id")
            .as_str()
            .context("Missing password-change account")?;
        server::validate_identifier(id)?;
        let profile_email = property(profile, "Email")
            .as_str()
            .context("Missing password-change email")?;
        ensure!(
            profile_email.contains('@')
                && profile_email.len() <= 320
                && !profile_email.chars().any(char::is_control),
            "Invalid password-change email"
        );
        let keys = property(profile, "AccountKeys");
        if !keys.is_null() {
            crate::v2_crypto::login_account(&key, &json!({"AccountKeys":keys}))?;
        }
        let policy = Policy::from_sync(&sync.0)?;
        let use_unlock_salt = match feature_flags.get("pm-31088-master-password-service-emit-salt")
        {
            None | Some(Value::Null) => false,
            Some(Value::Bool(value)) => *value,
            _ => anyhow::bail!("Invalid password-change salt feature flag"),
        };
        let nested = property(
            property(&token.0, "UserDecryptionOptions"),
            "MasterPasswordUnlock",
        );
        let change_salt = if use_unlock_salt && !nested.is_null() {
            property(nested, "Salt")
                .as_str()
                .context("Missing stored password unlock salt")?
                .to_owned()
        } else {
            profile_email.to_owned()
        };
        let change_salt = change_salt
            .to_lowercase()
            .trim_matches(crate::search::whitespace)
            .to_owned();
        ensure!(
            change_salt.len() <= 1024,
            "Password-change salt exceeds its size limit"
        );
        let original_unlock = Json(
            json!({"Key":property(&token.0,"Key"),"UserDecryptionOptions":property(&token.0,"UserDecryptionOptions")}),
        );
        let account = SavedAccount::from_endpoints(&endpoints, &email)?;
        Ok(Self {
            client,
            endpoints,
            account,
            email: profile_email.into(),
            settings,
            change_settings,
            change_salt,
            original_unlock,
            proof: None,
            key,
            access,
            expires,
            reason,
            policy,
            phase: Phase::Form,
        })
    }
    /// Continues from an open vault, whose cache checks the current password.
    pub(crate) fn voluntary(context: VoluntaryContext) -> Result<Self> {
        let VoluntaryContext {
            client,
            endpoints,
            email,
            sync,
            key,
            access,
            expires,
            proof,
        } = context;
        let settings = proof.export_kdf().clone();
        server::validate_kdf(&settings)?;
        let salt = proof.stated_salt().unwrap_or(&email);
        let change_salt = salt
            .to_lowercase()
            .trim_matches(crate::search::whitespace)
            .to_owned();
        Ok(Self {
            client,
            account: SavedAccount::from_endpoints(&endpoints, &email)?,
            endpoints,
            email,
            change_settings: settings.clone(),
            settings,
            change_salt,
            original_unlock: Json(Value::Null),
            proof: Some(proof),
            key,
            access,
            expires,
            reason: Reason::Voluntary,
            policy: Policy::from_sync(&sync.0)?,
            phase: Phase::Form,
        })
    }
    /// Returns only non-secret source form state.
    pub fn view(&self) -> View {
        View {
            email: self.email.clone(),
            reason: self.reason,
            policy: self.policy,
            step: match self.phase {
                Phase::Form => Step::Form,
                Phase::Ready(_, risk) => Step::Confirm(risk),
                Phase::Updated => Step::Updated,
            },
        }
    }
    pub(crate) fn account(&self) -> &SavedAccount {
        &self.account
    }
    pub(crate) fn endpoints(&self) -> &Endpoints {
        &self.endpoints
    }
    pub(crate) fn expired(&self) -> bool {
        !matches!(self.phase, Phase::Updated) && Instant::now() >= self.expires
    }
    pub(crate) fn prepare(&mut self, form: Form, control: &TransferControl) -> Result<bool> {
        ensure!(
            matches!(self.phase, Phase::Form),
            "Return to the password form first"
        );
        ensure!(
            !self.expired(),
            "Password-change session expired. Sign in again"
        );
        validate_form(&form)?;
        control.check()?;
        let score = registration::password_strength(&form.new.password, &self.email)?
            .context("Password strength is unavailable")?;
        let exposed =
            form.new.check_breaches && registration::password_breaches(&form.new.password)? > 0;
        control.check()?;
        let risk = match (score < 3, exposed) {
            (false, false) => Risk::None,
            (true, false) => Risk::Weak,
            (false, true) => Risk::Exposed,
            (true, true) => Risk::WeakAndExposed,
        };
        self.phase = Phase::Ready(form, risk);
        Ok(risk != Risk::None)
    }
    pub(crate) fn back(&mut self) -> Result<()> {
        ensure!(
            !matches!(self.phase, Phase::Updated),
            "Password already updated. Finish signing out"
        );
        self.phase = Phase::Form;
        Ok(())
    }
    pub(crate) fn finish(&mut self, control: &TransferControl) -> Result<()> {
        if matches!(self.phase, Phase::Updated) {
            return Ok(());
        }
        ensure!(
            !self.expired(),
            "Password-change session expired. Sign in again"
        );
        let Phase::Ready(form, _) = &self.phase else {
            anyhow::bail!("Review your password form first");
        };
        let result = (|| {
            control.check()?;
            let score = registration::password_strength(&form.new.password, &self.email)?;
            ensure!(
                self.policy.accepts(score, &form.new.password),
                "Master password does not meet your organization's requirements"
            );
            if let Some(proof) = &self.proof {
                proof
                    .verify_password(&form.current)
                    .map_err(|_| anyhow::anyhow!("Invalid current master password"))?;
            } else {
                let original_salt = password_prelogin::salt(&self.settings, &self.account.email)?;
                let current_master = server::derive(&form.current, original_salt, &self.settings)?;
                password_prelogin::account_key(
                    &self.original_unlock.0,
                    &form.current,
                    &current_master,
                )
                .map_err(|_| anyhow::anyhow!("Invalid current master password"))?;
            }
            let body = self.body(form)?;
            control.begin_commit()?;
            let (method, route) = match self.reason {
                Reason::Policy | Reason::Voluntary => (Method::POST, "/accounts/password"),
                Reason::Administrator => (Method::PUT, "/accounts/update-temp-password"),
            };
            let response = self.client.request(method, format!("{}{route}",self.endpoints.api)).bearer_auth(self.access.as_str()).json(&body.0).send().context("Cannot confirm password update. Sign in with your new password before retrying")?;
            ensure!(
                response.status() != reqwest::StatusCode::UNAUTHORIZED,
                "Password update failed (HTTP 401). If an earlier attempt lost its connection, sign in with your new password"
            );
            ensure!(
                response.status().is_success(),
                "Password update failed (HTTP {})",
                response.status()
            );
            Ok(())
        })();
        match result {
            Ok(()) => {
                self.phase = Phase::Updated;
                self.key.zeroize();
                self.access.zeroize();
                self.original_unlock = Json(Value::Null);
                Ok(())
            }
            Err(error) => {
                self.phase = Phase::Form;
                Err(error)
            }
        }
    }
    fn body(&self, form: &Form) -> Result<Json> {
        let number = |name| -> Result<NonZeroU32> {
            self.change_settings[name]
                .as_u64()
                .and_then(|n| u32::try_from(n).ok())
                .and_then(NonZeroU32::new)
                .context("Invalid password-change KDF")
        };
        let kdf = match self.change_settings["kdf"].as_u64() {
            Some(0) => Kdf::PBKDF2 {
                iterations: number("kdfIterations")?,
            },
            Some(1) => Kdf::Argon2id {
                iterations: number("kdfIterations")?,
                memory: number("kdfMemory")?,
                parallelism: number("kdfParallelism")?,
            },
            _ => anyhow::bail!("Unsupported password-change KDF"),
        };
        let sdk = bitwarden_core::Client::new(None);
        let mut ctx = sdk.internal.get_key_store().context_mut();
        let key =
            SymmetricCryptoKey::try_from(&BitwardenLegacyKeyBytes::from(self.key.as_slice()))?;
        let slot = ctx.add_local_symmetric_key(key);
        let mut authentication = self.authentication_data(&form.new.password)?;
        let unlock = MasterPasswordUnlockData::derive(
            &form.new.password,
            &kdf,
            &self.change_salt,
            slot,
            &ctx,
        )
        .map_err(|_| anyhow::anyhow!("Cannot wrap the existing account key"))?;
        let mut unlock = serde_json::to_value(MasterPasswordUnlockDataRequestModel::from(&unlock))?;
        // The source MasterPasswordUnlockData.toJSON omits the SDK-only key identifier.
        unlock
            .as_object_mut()
            .context("Invalid password unlock model")?
            .remove("containedKeyId");
        let mut body = Json(
            json!({"authenticationData":std::mem::take(&mut authentication.0),"unlockData":unlock,"masterPasswordHint":form.new.hint.as_str()}),
        );
        if self.reason != Reason::Administrator {
            let mut current = self.authentication_data(&form.current)?;
            body.0["masterPasswordHash"] = current.0["masterPasswordAuthenticationHash"].take();
        }
        Ok(body)
    }

    fn authentication_data(&self, password: &str) -> Result<Json> {
        let material = server::derive_material(password, &self.change_salt, &self.change_settings)?;
        let mut hash = Zeroizing::new([0u8; 32]);
        ring::pbkdf2::derive(
            ring::pbkdf2::PBKDF2_HMAC_SHA256,
            NonZeroU32::new(1).expect("One authentication hash iteration"),
            password.as_bytes(),
            &*material,
            &mut *hash,
        );
        let mut kdf = json!({"kdfType":self.change_settings["kdf"],"iterations":self.change_settings["kdfIterations"]});
        if self.change_settings["kdf"].as_u64() == Some(1) {
            kdf["memory"] = self.change_settings["kdfMemory"].clone();
            kdf["parallelism"] = self.change_settings["kdfParallelism"].clone();
        }
        Ok(Json(
            json!({"salt":self.change_salt,"kdf":kdf,"masterPasswordAuthenticationHash":STANDARD.encode(*hash)}),
        ))
    }
}

/// Validates the source password-change fields without altering any credential.
///
/// # Errors
/// Returns required/current/new mismatch, password length, confirmation or hint errors.
pub fn validate_form(form: &Form) -> Result<()> {
    ensure!(
        !form.current.is_empty() && form.current.len() <= 4096,
        "Enter your current master password"
    );
    ensure!(
        form.current.as_str() != form.new.password.as_str(),
        "Your new password cannot be the same as your current password"
    );
    registration::validate_password_form(
        &form.new.password,
        &form.new.confirmation,
        Some(&form.new.hint),
    )
}
