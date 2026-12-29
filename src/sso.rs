//! Desktop SSO authorization, protected locked-account restart and account-key unlock.
mod callback;
mod connector;
mod device;
mod initial_password;
mod migration;
mod passkey;
mod refresh;
#[cfg(target_os = "windows")]
mod shared_unlock;
mod tde_registration;
pub use crate::trusted_device::Choice as DeviceTrustChoice;
use crate::{
    login_challenge::{
        self, LoginControl, LoginGrant, LoginMethod, LoginStep, LoginToken, RememberChoice,
    },
    password_prelogin::{self, property},
    remember_device::Store,
    server::{self, Endpoints, Session},
    vault_transfer::Json,
};
use anyhow::{Context, Result, ensure};
pub use connector::KeyConnectorConfirmation;
use device::trusted_option;
pub use initial_password::{InitialPasswordKind, InitialPasswordStep, InitialPasswordView};
pub use migration::ConnectorMigrationView;
pub(crate) use refresh::SessionExpired;
use reqwest::{StatusCode, blocking::Client};
use serde_json::{Value, json};
use std::{
    fmt,
    sync::Arc,
    time::{Duration, Instant},
};
pub use tde_registration::TdeRegistrationStep;
use zeroize::Zeroizing;

/// SSO authentication and decryption are distinct transitions.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Step {
    Browser,
    Verification(LoginStep),
    MasterPassword,
    DeviceApproval,
    WaitingForDevice,
    KeyConnector,
    ConnectorMigration,
    SetMasterPassword,
    TdeRegistration,
}
/// Source controller state without bearer, verifier, authorization code or user key.
#[derive(Clone, PartialEq, Eq)]
pub struct View {
    pub email: String,
    pub organization: String,
    pub step: Step,
    pub methods: Vec<LoginStep>,
    pub email_hint: Option<String>,
    /// Available only on the TDE approval route when the authenticated server advertises a password.
    pub can_use_master_password: bool,
    pub can_approve_from_device: bool,
    pub can_request_admin: bool,
    pub admin_request: bool,
    pub remember_device: DeviceTrustChoice,
    pub device_request: Option<crate::device_login::View>,
    pub can_retry_device_unlock: bool,
    pub device_notice: Option<String>,
    pub connector_confirmation: Option<KeyConnectorConfirmation>,
    pub connector_migration: Option<ConnectorMigrationView>,
    pub initial_password: Option<InitialPasswordView>,
    pub tde_registration: Option<TdeRegistrationStep>,
    browser_url: Option<String>,
}
impl fmt::Debug for View {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("SsoView")
            .field("email", &self.email)
            .field("step", &self.step)
            .finish_non_exhaustive()
    }
}
impl View {
    /// Returns only the browser handoff URL; the PKCE verifier never leaves native memory.
    pub fn browser_url(&self) -> Option<&str> {
        self.browser_url.as_deref()
    }
}
struct Challenge {
    step: LoginStep,
    methods: Vec<LoginStep>,
    providers: Value,
    hint: Option<String>,
    email: String,
    email_token: Zeroizing<String>,
    email_sent: bool,
}
struct Grant {
    token: Json,
    subject: String,
    email: String,
    step: Step,
    expires: Instant,
    has_master_password: bool,
    expires_at: i64,
    needs_profile_check: bool,
    approval: Option<crate::device_login::Approval>,
    approved_key: Option<Zeroizing<Vec<u8>>>,
    trust: Option<TrustState>,
    device_attempted: bool,
    admin_attempted: bool,
    admin_from_login: bool,
    trust_choice: Option<DeviceTrustChoice>,
    device_notice: Option<String>,
}
struct TrustState {
    store: crate::trusted_device::Store,
    enrollment: Option<crate::trusted_device::Enrollment>,
}
impl Grant {
    fn can_approve_from_device(&self) -> bool {
        self.step == Step::DeviceApproval
            && (self.has_master_password
                || trusted_option(&self.token.0, "HasAdminApproval").as_bool() == Some(true))
            && trusted_option(&self.token.0, "HasLoginApprovingDevice").as_bool() == Some(true)
    }
    fn reply_for_unlock(&self) -> Result<Json> {
        let remaining = self
            .expires
            .saturating_duration_since(Instant::now())
            .as_secs();
        ensure!(remaining > 0, "SSO grant expired. Sign in again");
        let mut token = Json(self.token.0.clone());
        token.0["expires_in"] = remaining.into();
        Ok(token)
    }
}
enum Phase {
    Browser(callback::Callback),
    Verification(callback::Proof, Challenge),
    Grant(Box<Grant>),
    Closed,
}
/// Owns the localhost listener and credentials until cancellation, expiry or cache commit.
pub struct Pending {
    client: Client,
    endpoints: Endpoints,
    email: String,
    organization: String,
    device: String,
    browser_url: String,
    feature_flags: Value,
    control: Arc<LoginControl>,
    store: Option<Store>,
    expires: Instant,
    phase: Phase,
    checkpoint_base: Option<std::path::PathBuf>,
    connector_confirmation: Option<KeyConnectorConfirmation>,
    migration: Option<migration::Migration>,
    initial_password: Option<initial_password::Setup>,
    tde_registration: Option<tde_registration::Registration>,
}
impl Drop for Pending {
    fn drop(&mut self) {
        // Explicit cancellation must also remove a checkpoint written by a late worker.
        if self.control.check().is_err()
            && let Some(base) = &self.checkpoint_base
            && let Err(error) = self.forget_checkpoint(base)
        {
            eprintln!("Cannot forget canceled authenticated account: {error:#}");
        }
    }
}
impl fmt::Debug for Pending {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("PendingSso").finish_non_exhaustive()
    }
}
enum Exchange {
    Challenge(Challenge),
    Grant(Box<Grant>),
}
impl Pending {
    pub(crate) fn checkpoint(
        &mut self,
        base: &std::path::Path,
    ) -> Result<Option<crate::server::SavedAccount>> {
        self.checkpoint_base = Some(base.to_path_buf());
        let Phase::Grant(grant) = &self.phase else {
            return Ok(None);
        };
        self.alive()?;
        let snapshot = self.snapshot(grant)?;
        let account = snapshot.account().clone();
        crate::authenticated_account::save(base, &snapshot)?;
        #[cfg(target_os = "windows")]
        self.remember_shared_identity(base, grant)?;
        if let Err(error) = self.alive() {
            self.forget_checkpoint(base)?;
            return Err(error);
        }
        Ok(Some(account))
    }
    fn snapshot(&self, grant: &Grant) -> Result<crate::authenticated_account::Snapshot> {
        let account = crate::server::SavedAccount::from_endpoints(&self.endpoints, &grant.email)?;
        let mut retained = serde_json::Map::new();
        for field in ["token_type", "access_token", "refresh_token", "expires_in"] {
            retained.insert(field.into(), grant.token.0[field].clone());
        }
        for field in [
            "Kdf",
            "KdfIterations",
            "KdfMemory",
            "KdfParallelism",
            "Key",
            "PrivateKey",
            "AccountKeys",
            "UserDecryptionOptions",
            "ApiUseKeyConnector",
        ] {
            retained.insert(field.into(), property(&grant.token.0, field).clone());
        }
        for field in [
            "ForcePasswordReset",
            "forcePasswordReset",
            "apiUseKeyConnector",
        ] {
            if let Some(value) = grant.token.0.get(field) {
                retained.insert(field.into(), value.clone());
            }
        }
        let token = Json(Value::Object(retained));
        Ok(crate::authenticated_account::Snapshot::new(
            account,
            &self.device,
            grant.subject.clone(),
            self.organization.clone(),
            grant.expires_at,
            Zeroizing::new(serde_json::to_string(&token.0)?),
            self.feature_flags.clone(),
        ))
    }
    pub(crate) fn forget_checkpoint(&self, base: &std::path::Path) -> Result<()> {
        if let Phase::Grant(grant) = &self.phase {
            crate::authenticated_account::forget(
                base,
                &crate::server::SavedAccount::from_endpoints(&self.endpoints, &grant.email)?,
            )?;
        }
        Ok(())
    }
    pub(crate) fn account(&self) -> Result<crate::server::SavedAccount> {
        let Phase::Grant(grant) = &self.phase else {
            anyhow::bail!("Complete SSO authentication first");
        };
        crate::server::SavedAccount::from_endpoints(&self.endpoints, &grant.email)
    }
    pub(crate) fn resume(
        base: &std::path::Path,
        address: &str,
        email: &str,
        device: &str,
        control: Arc<LoginControl>,
    ) -> Result<Option<Self>> {
        let endpoints = Endpoints::new(address)?;
        let account = crate::server::SavedAccount::from_endpoints(&endpoints, email)?;
        let Some(mut snapshot) = crate::authenticated_account::load(base, &account, device)? else {
            return Ok(None);
        };
        control.begin()?;
        server::validate_identifier(&snapshot.subject)?;
        ensure!(
            snapshot.organization.len() <= 512
                && !snapshot.organization.chars().any(char::is_control),
            "Invalid SSO organization"
        );
        ensure!(
            snapshot.features.is_null() || snapshot.features.is_object(),
            "Invalid SSO feature snapshot"
        );
        let mut token =
            Json(serde_json::from_str(&snapshot.token).context("Invalid stored SSO grant")?);
        ensure!(
            token.0["token_type"]
                .as_str()
                .is_some_and(|v| v.eq_ignore_ascii_case("Bearer")),
            "Invalid stored SSO token type"
        );
        ensure!(
            token.0["refresh_token"]
                .as_str()
                .is_some_and(|v| !v.is_empty()),
            "Missing stored SSO refresh token"
        );
        let client = Session::client()?;
        refresh::restore(
            &client,
            &endpoints,
            base,
            &mut snapshot,
            &mut token,
            &control,
        )?;
        let expires = Instant::now() + Duration::from_secs(snapshot.remaining()?);
        revalidate_profile(&client, &endpoints, &snapshot, &mut token, &control)?;
        let (step, has_master_password) = unlock_method(&token.0)?;
        ensure!(
            Instant::now() < expires,
            "SSO session expired. Sign in again"
        );
        snapshot.remaining()?;
        #[cfg(target_os = "windows")]
        crate::shared_unlock_account::save(
            base,
            &account,
            &snapshot.subject,
            device,
            &crate::shared_unlock_account::Draft::authenticated(&token.0, &snapshot.features)?,
        )?;
        control.token_received();
        Ok(Some(Self {
            client,
            endpoints: endpoints.clone(),
            email: account.email.clone(),
            organization: snapshot.organization,
            device: device.into(),
            browser_url: String::new(),
            feature_flags: snapshot.features,
            control,
            store: Some(Store::new(base, &endpoints, &account.email, device)?),
            expires,
            checkpoint_base: Some(base.to_path_buf()),
            connector_confirmation: None,
            migration: None,
            initial_password: None,
            tde_registration: None,
            phase: Phase::Grant(Box::new(Grant {
                token,
                subject: snapshot.subject,
                email: account.email,
                step,
                expires,
                has_master_password,
                expires_at: snapshot.expires_at,
                needs_profile_check: false,
                approval: None,
                approved_key: None,
                trust: None,
                device_attempted: false,
                admin_attempted: false,
                admin_from_login: false,
                trust_choice: None,
                device_notice: None,
            })),
        }))
    }
    pub(crate) fn start(
        address: &str,
        email: &str,
        organization: &str,
        device: &str,
        control: Arc<LoginControl>,
        store: Store,
    ) -> Result<Self> {
        crate::auth_help::validate_hint_email(email)?;
        ensure!(
            organization.len() <= 512 && !organization.chars().any(char::is_control),
            "Invalid organization identifier"
        );
        control.begin()?;
        let endpoints = Endpoints::new(address)?;
        let client = Session::client()?;
        let feature_flags = password_prelogin::configuration(&client, &endpoints)?;
        control.check()?;
        let callback = callback::Callback::bind()?;
        let browser_url = callback.url(address, email, organization)?;
        control.check()?;
        Ok(Self {
            client,
            endpoints,
            email: email.to_owned(),
            organization: organization.into(),
            device: device.into(),
            browser_url,
            feature_flags,
            control,
            store: Some(store),
            expires: Instant::now() + login_challenge::LOGIN_TIMEOUT,
            phase: Phase::Browser(callback),
            checkpoint_base: None,
            connector_confirmation: None,
            migration: None,
            initial_password: None,
            tde_registration: None,
        })
    }
    pub(crate) fn control(&self) -> Arc<LoginControl> {
        self.control.clone()
    }
    pub(crate) fn expired(&self) -> bool {
        match &self.phase {
            // Bearer expiry is refreshed at Unlock; it does not end the locked account.
            Phase::Grant(_) => false,
            _ => Instant::now() >= self.expires,
        }
    }
    pub(crate) fn can_continue(&self) -> bool {
        !matches!(self.phase, Phase::Closed) && !self.expired() && self.control.check().is_ok()
    }
    fn alive(&self) -> Result<()> {
        self.control.check()?;
        ensure!(!self.expired(), "SSO session expired. Sign in again");
        Ok(())
    }
    pub(crate) fn view(&self) -> View {
        let (step, email, methods, hint) = match &self.phase {
            Phase::Browser(_) => (Step::Browser, self.email.clone(), Vec::new(), None),
            Phase::Verification(_, c) => (
                Step::Verification(c.step),
                c.email.clone(),
                c.methods.clone(),
                c.hint.clone(),
            ),
            Phase::Grant(g) => (
                if g.approval.is_some() || g.approved_key.is_some() {
                    Step::WaitingForDevice
                } else {
                    g.step
                },
                g.email.clone(),
                Vec::new(),
                None,
            ),
            Phase::Closed => (Step::Browser, self.email.clone(), Vec::new(), None),
        };
        View {
            email,
            organization: self.organization.clone(),
            step: if self.migration.is_some() {
                Step::ConnectorMigration
            } else {
                step
            },
            methods,
            email_hint: hint,
            can_use_master_password: matches!(&self.phase, Phase::Grant(g) if g.step == Step::DeviceApproval && g.has_master_password),
            can_approve_from_device: matches!(&self.phase, Phase::Grant(g) if g.can_approve_from_device()),
            can_request_admin: matches!(&self.phase, Phase::Grant(g) if g.step==Step::DeviceApproval && trusted_option(&g.token.0,"HasAdminApproval").as_bool()==Some(true)),
            admin_request: matches!(&self.phase,Phase::Grant(g) if g.approval.as_ref().is_some_and(|a|a.is_admin())),
            remember_device: match &self.phase {
                Phase::Grant(g) => g.trust_choice.unwrap_or_default(),
                _ => DeviceTrustChoice::default(),
            },
            device_request: match &self.phase {
                Phase::Grant(g) => g.approval.as_ref().and_then(|approval| approval.view()),
                _ => None,
            },
            can_retry_device_unlock: matches!(&self.phase,Phase::Grant(g) if g.approved_key.is_some()),
            device_notice: match &self.phase {
                Phase::Grant(g) => g.device_notice.clone(),
                _ => None,
            },
            browser_url: (step == Step::Browser).then(|| self.browser_url.clone()),
            connector_confirmation: self.connector_confirmation.clone(),
            connector_migration: self.migration.as_ref().map(|migration| migration.view()),
            initial_password: self.initial_password_view(),
            tde_registration: self.tde_registration.as_ref().map(|state| state.step()),
        }
    }
    pub(crate) fn poll(&mut self) -> Result<()> {
        self.alive()?;
        let Phase::Browser(callback) = &self.phase else {
            return Ok(());
        };
        let proof = match callback.poll() {
            Ok(Some(proof)) => proof,
            Ok(None) => return Ok(()),
            Err(error) => {
                self.phase = Phase::Closed;
                return Err(error);
            }
        };
        // Closing the listener before token exchange makes callback delivery single-use.
        self.phase = Phase::Closed;
        self.organization = proof.organization.clone();
        let exchange = self.exchange(&proof, None, RememberChoice::No)?;
        if matches!(&exchange, Exchange::Challenge(_))
            && let Some(store) = self.store.as_mut()
        {
            store.clear()?;
        }
        self.phase = match exchange {
            Exchange::Challenge(c) => Phase::Verification(proof, c),
            Exchange::Grant(g) => Phase::Grant(g),
        };
        self.send_email_if_needed()?;
        Ok(())
    }
    pub(crate) fn complete(&mut self, code: &str, remember: RememberChoice) -> Result<()> {
        self.alive()?;
        let Phase::Verification(_, challenge) = &self.phase else {
            anyhow::bail!("No SSO verification is pending");
        };
        let step = challenge.step;
        if step.takes_code() {
            ensure!(
                !code.trim().is_empty()
                    && code.len() <= 4096
                    && !code.chars().any(char::is_control),
                "Enter a verification code"
            );
            return self.verify(Some((step, code.trim())), remember);
        }
        // A server challenge is single use, so request a fresh one before signing.
        self.verify(None, RememberChoice::No)?;
        let Phase::Verification(_, challenge) = &self.phase else {
            return Ok(());
        };
        ensure!(
            challenge.step == step,
            "This verification method is no longer offered. Sign in again"
        );
        let token = login_challenge::external_token(
            step,
            &challenge.providers,
            &self.endpoints,
            &self.control,
            self.expires,
        )?;
        self.verify(Some((step, &token)), remember)
    }
    fn verify(
        &mut self,
        factor: Option<(LoginStep, &str)>,
        remember: RememberChoice,
    ) -> Result<()> {
        let Phase::Verification(proof, _) = &self.phase else {
            anyhow::bail!("No SSO verification is pending");
        };
        let exchange = self.exchange(proof, factor, remember)?;
        if matches!(&exchange, Exchange::Challenge(_))
            && let Some(store) = self.store.as_mut()
        {
            store.clear()?;
        }
        match exchange {
            Exchange::Challenge(c) => {
                let Phase::Verification(_, current) = &mut self.phase else {
                    unreachable!()
                };
                *current = c;
            }
            Exchange::Grant(g) => self.phase = Phase::Grant(g),
        }
        self.send_email_if_needed()
    }
    pub(crate) fn select(&mut self, method: LoginStep) -> Result<()> {
        self.alive()?;
        let Phase::Verification(_, c) = &mut self.phase else {
            anyhow::bail!("No SSO verification is pending");
        };
        ensure!(
            c.methods.contains(&method),
            "This verification method is unavailable"
        );
        c.step = method;
        self.send_email_if_needed()
    }
    fn send_email_if_needed(&mut self) -> Result<()> {
        if matches!(&self.phase,Phase::Verification(_,c) if c.step==LoginStep::Email&&!c.email_sent)
        {
            self.resend()?;
        }
        Ok(())
    }
    pub(crate) fn resend(&mut self) -> Result<()> {
        self.alive()?;
        let Phase::Verification(_, c) = &self.phase else {
            anyhow::bail!("No SSO email verification is pending");
        };
        ensure!(
            c.step == LoginStep::Email && !c.email_token.is_empty(),
            "SSO email verification is unavailable"
        );
        let body = Json(
            json!({"email":c.email,"masterPasswordHash":"","deviceIdentifier":self.device,"ssoEmail2FaSessionToken":c.email_token.as_str(),"authRequestAccessCode":"","authRequestId":""}),
        );
        server::response(
            self.client
                .post(format!(
                    "{}/two-factor/send-email-login",
                    self.endpoints.api
                ))
                .json(&body.0)
                .send()
                .context("Cannot request an SSO verification email")?,
        )?;
        self.alive()?;
        if let Phase::Verification(_, c) = &mut self.phase {
            c.email_sent = true;
        }
        Ok(())
    }
    fn exchange(
        &self,
        proof: &callback::Proof,
        factor: Option<(LoginStep, &str)>,
        remember: RememberChoice,
    ) -> Result<Exchange> {
        self.alive()?;
        let mut form = vec![
            ("grant_type", "authorization_code"),
            ("code", proof.code.as_str()),
            ("code_verifier", proof.verifier.as_str()),
            ("redirect_uri", proof.redirect.as_str()),
            ("scope", "api offline_access"),
            ("client_id", "desktop"),
            ("deviceType", login_challenge::device_type()),
            ("deviceIdentifier", self.device.as_str()),
            ("deviceName", "Harbor Vault"),
        ];
        let remembered = self.store.as_ref().and_then(Store::token);
        let factor = factor
            .and_then(|(method, code)| method.provider().map(|provider| (provider, code)))
            .or_else(|| remembered.map(|token| ("5", token)));
        if let Some((provider, code)) = factor {
            form.extend([
                ("twoFactorProvider", provider),
                ("twoFactorToken", code),
                (
                    "twoFactorRemember",
                    if remember == RememberChoice::ThisDevice {
                        "1"
                    } else {
                        "0"
                    },
                ),
            ]);
        }
        let response = self
            .client
            .post(format!("{}/connect/token", self.endpoints.identity))
            .header("Device-Type", login_challenge::device_type())
            .form(&form)
            .send()
            .context("Cannot reach SSO login")?;
        let (status, token) = login_challenge::token_reply(response)?;
        self.alive()?;
        if status == StatusCode::BAD_REQUEST
            && token.0["TwoFactorProviders2"]
                .as_object()
                .is_some_and(|v| !v.is_empty())
        {
            let providers = &token.0["TwoFactorProviders2"];
            let (preferred, methods) = login_challenge::two_step(providers)?;
            let step = match &self.phase {
                Phase::Verification(_, current) if methods.contains(&current.step) => current.step,
                _ => preferred,
            };
            let email = property(&token.0, "Email")
                .as_str()
                .unwrap_or(&self.email)
                .to_owned();
            crate::auth_help::validate_hint_email(&email)?;
            let hint = match property(&providers["1"], "Email") {
                Value::Null => None,
                Value::String(hint) if hint.len() <= 320 && !hint.chars().any(char::is_control) => {
                    Some(hint.clone())
                }
                _ => anyhow::bail!("Invalid SSO verification email destination"),
            };
            let email_token = Zeroizing::new(
                property(&token.0, "SsoEmail2faSessionToken")
                    .as_str()
                    .unwrap_or_default()
                    .to_owned(),
            );
            ensure!(
                email_token.len() <= 32 * 1024,
                "SSO email session exceeds its size limit"
            );
            let email_sent = matches!(&self.phase,Phase::Verification(_,current) if current.step==LoginStep::Email&&current.email==email&&current.email_sent);
            return Ok(Exchange::Challenge(Challenge {
                step,
                methods,
                providers: providers.clone(),
                hint,
                email,
                email_token,
                email_sent,
            }));
        }
        ensure!(
            status == StatusCode::OK,
            "Server rejected SSO sign-in. Check your verification code or start sign-in again"
        );
        self.authenticated(token).map(Exchange::Grant)
    }
    /// Identifies the account of an accepted sign-in, which stays locked.
    fn authenticated(&self, token: Json) -> Result<Box<Grant>> {
        ensure!(
            token.0["token_type"]
                .as_str()
                .is_some_and(|s| s.eq_ignore_ascii_case("Bearer")),
            "Unsupported SSO token type"
        );
        let access = token.0["access_token"]
            .as_str()
            .filter(|s| !s.is_empty())
            .context("Missing SSO access token")?;
        ensure!(
            token.0["refresh_token"]
                .as_str()
                .is_some_and(|s| !s.is_empty()),
            "Missing SSO refresh token"
        );
        let expires = Instant::now()
            + Duration::from_secs(token.0["expires_in"].as_u64().unwrap_or(3600).min(86400));
        let expires_at = chrono::Utc::now().timestamp()
            + i64::try_from(token.0["expires_in"].as_u64().unwrap_or(3600).min(86400))?;
        ensure!(expires > Instant::now(), "SSO grant expired");
        let profile = Json(server::response(
            self.client
                .get(format!("{}/accounts/profile", self.endpoints.api))
                .bearer_auth(access)
                .send()
                .context("Cannot load authenticated SSO account")?,
        )?);
        self.alive()?;
        let subject = property(&profile.0, "Id")
            .as_str()
            .context("Missing SSO account ID")?
            .to_owned();
        server::validate_identifier(&subject)?;
        let profile_email = property(&profile.0, "Email")
            .as_str()
            .context("Missing authenticated SSO email")?;
        ensure!(
            !profile_email.chars().any(char::is_control),
            "Invalid authenticated SSO email"
        );
        let email = profile_email.trim().to_lowercase();
        crate::auth_help::validate_hint_email(&email)?;
        let (step, has_master_password) = unlock_method(&token.0)?;
        ensure!(expires > Instant::now(), "SSO grant expired");
        self.control.token_received();
        Ok(Box::new(Grant {
            token,
            subject,
            email,
            step,
            expires,
            has_master_password,
            expires_at,
            needs_profile_check: false,
            approval: None,
            approved_key: None,
            trust: None,
            device_attempted: false,
            admin_attempted: false,
            admin_from_login: false,
            trust_choice: None,
            device_notice: None,
        }))
    }
    pub(crate) fn use_master_password(&mut self, base: &std::path::Path) -> Result<()> {
        self.alive()?;
        let Phase::Grant(grant) = &self.phase else {
            anyhow::bail!("Complete SSO authentication first");
        };
        ensure!(
            grant.step == Step::DeviceApproval && grant.has_master_password,
            "Master-password approval is unavailable for this account"
        );
        self.persist_unlock_sharing_choice(base)?;
        let Phase::Grant(grant) = &mut self.phase else {
            unreachable!()
        };
        grant.approval = None;
        grant.approved_key = None;
        if let Some(trust) = &mut grant.trust {
            trust.enrollment = None;
        }
        grant.step = Step::MasterPassword;
        Ok(())
    }
    pub(crate) fn unlock(
        &mut self,
        password: &str,
        base: &std::path::Path,
        commit: &crate::vault_transfer::TransferControl,
    ) -> Result<LoginGrant> {
        self.alive()?;
        ensure!(
            !password.is_empty() && password.len() <= 4096,
            "Enter your master password"
        );
        ensure!(
            matches!(&self.phase, Phase::Grant(grant) if grant.step == Step::MasterPassword),
            "This account needs another unlock method"
        );
        self.refresh_for_unlock(base)?;
        let Phase::Grant(grant) = &self.phase else {
            anyhow::bail!("Complete SSO authentication first");
        };
        ensure!(
            grant.step == Step::MasterPassword,
            "This account needs another unlock method"
        );
        let nested = property(
            property(&grant.token.0, "UserDecryptionOptions"),
            "MasterPasswordUnlock",
        );
        let mut settings = if nested.is_null() {
            json!({"kdf":property(&grant.token.0,"Kdf"),"kdfIterations":property(&grant.token.0,"KdfIterations"),"kdfMemory":property(&grant.token.0,"KdfMemory"),"kdfParallelism":property(&grant.token.0,"KdfParallelism")})
        } else {
            password_prelogin::settings(property(nested, "Kdf"))?
        };
        if !nested.is_null() {
            settings["kdfSalt"] = property(nested, "Salt").clone();
        }
        let salt = password_prelogin::salt(&settings, &grant.email)?;
        let master = server::derive(password, salt, &settings)?;
        password_prelogin::account_key(&grant.token.0, password, &master)
            .map_err(|_| anyhow::anyhow!("Invalid master password"))?;
        let token = grant.reply_for_unlock()?;
        let result = Session::from_login(
            self.client.clone(),
            self.endpoints.clone(),
            &grant.email,
            &master,
            password,
            settings,
            LoginToken {
                method: LoginMethod::Sso,
                reply: token,
                required_policy: None,
                feature_flags: self.feature_flags.clone(),
            },
        )?;
        self.finish_unlocked(result, base, commit)
    }
    fn refresh_for_unlock(&mut self, base: &std::path::Path) -> Result<()> {
        let Phase::Grant(grant) = &self.phase else {
            anyhow::bail!("Complete SSO authentication first");
        };
        let mut snapshot = self.snapshot(grant)?;
        let mut token = Json(serde_json::from_str(&snapshot.token)?);
        let refreshed = refresh::restore(
            &self.client,
            &self.endpoints,
            base,
            &mut snapshot,
            &mut token,
            &self.control,
        );
        let Phase::Grant(grant) = &mut self.phase else {
            unreachable!()
        };
        if !matches!(&refreshed, Ok(false)) {
            // Retain rotated credentials even if saving or revalidating the profile fails.
            for field in ["token_type", "access_token", "refresh_token", "expires_in"] {
                grant.token.0[field] = token.0[field].clone();
            }
            if let Ok(remaining) = snapshot.remaining() {
                let deadline = Instant::now() + Duration::from_secs(remaining);
                grant.expires = if snapshot.expires_at == grant.expires_at {
                    grant.expires.min(deadline)
                } else {
                    deadline
                };
            }
            grant.expires_at = snapshot.expires_at;
            grant.needs_profile_check = true;
        }
        refreshed?;
        if grant.needs_profile_check {
            revalidate_profile(
                &self.client,
                &self.endpoints,
                &snapshot,
                &mut grant.token,
                &self.control,
            )?;
            ensure!(
                Instant::now() < grant.expires,
                "SSO token expired. Try again"
            );
            snapshot.remaining()?;
            grant.needs_profile_check = false;
        }
        Ok(())
    }
}

fn unlock_method(token: &Value) -> Result<(Step, bool)> {
    let options = property(token, "UserDecryptionOptions");
    ensure!(
        options.is_null() || options.is_object(),
        "Invalid SSO decryption options"
    );
    let has_master_password = property(options, "HasMasterPassword");
    ensure!(
        has_master_password.is_null() || has_master_password.is_boolean(),
        "Invalid SSO unlock capability"
    );
    ensure!(
        property(token, "ApiUseKeyConnector").is_null()
            || property(token, "ApiUseKeyConnector").is_boolean(),
        "Invalid SSO Key Connector capability"
    );
    for name in ["TrustedDeviceOption", "KeyConnectorOption"] {
        ensure!(
            property(options, name).is_null() || property(options, name).is_object(),
            "Invalid SSO unlock option"
        );
    }
    for name in [
        "HasAdminApproval",
        "HasLoginApprovingDevice",
        "HasManageResetPasswordPermission",
        "IsTdeOffboarding",
    ] {
        let capability = trusted_option(token, name);
        ensure!(
            capability.is_null() || capability.is_boolean(),
            "Invalid trusted-device capability"
        );
    }
    let connector = has_master_password.as_bool() != Some(true)
        && (property(token, "ApiUseKeyConnector").as_bool() == Some(true)
            || (has_master_password.as_bool() == Some(false)
                && !property(options, "KeyConnectorOption").is_null()));
    let admin_reset = property(token, "ForcePasswordReset").as_bool() == Some(true);
    let requires_password_setup = trusted_option(token, "IsTdeOffboarding").as_bool() == Some(true)
        || (has_master_password.as_bool() != Some(true)
            && trusted_option(token, "HasManageResetPasswordPermission").as_bool() == Some(true));
    let step = if requires_password_setup && !admin_reset {
        Step::DeviceApproval
    } else if connector {
        Step::KeyConnector
    } else if !property(options, "TrustedDeviceOption").is_null() {
        Step::DeviceApproval
    } else if options.is_object() && has_master_password.as_bool() != Some(true) {
        Step::SetMasterPassword
    } else {
        Step::MasterPassword
    };
    Ok((step, has_master_password.as_bool() == Some(true)))
}

fn revalidate_profile(
    client: &Client,
    endpoints: &Endpoints,
    snapshot: &crate::authenticated_account::Snapshot,
    token: &mut Json,
    control: &LoginControl,
) -> Result<()> {
    let access = token.0["access_token"]
        .as_str()
        .filter(|s| !s.is_empty())
        .context("Missing stored SSO access token")?;
    let response = client
        .get(format!("{}/accounts/profile", endpoints.api))
        .bearer_auth(access)
        .send()
        .context("Cannot revalidate authenticated SSO account")?;
    // An expired session removes local data, and a proxy can answer 403 on its own.
    if response.status() == StatusCode::UNAUTHORIZED {
        return Err(SessionExpired.into());
    }
    let profile = Json(server::response(response)?);
    control.check()?;
    ensure!(
        property(&profile.0, "Id").as_str() == Some(snapshot.subject.as_str()),
        "Authenticated SSO account changed. Sign in again"
    );
    let actual = property(&profile.0, "Email")
        .as_str()
        .context("Missing authenticated SSO email")?;
    ensure!(
        !actual.chars().any(char::is_control)
            && actual.trim().to_lowercase() == snapshot.account().email,
        "Authenticated SSO email changed. Sign in again"
    );
    let private = property(&profile.0, "PrivateKey");
    if property(&token.0, "PrivateKey").is_null() && !private.is_null() {
        ensure!(
            private
                .as_str()
                .is_some_and(|value| value.len() <= 128 * 1024),
            "Invalid authenticated private-key metadata"
        );
        token.0["PrivateKey"] = private.clone();
    }
    for field in ["Key", "PrivateKey", "AccountKeys"] {
        let mut lower = field.to_owned();
        lower
            .get_mut(..1)
            .context("Invalid profile field")?
            .make_ascii_lowercase();
        if let Some(current) = profile.0.get(field).or_else(|| profile.0.get(&lower)) {
            ensure!(
                current == property(&token.0, field),
                "Account keys changed. Sign in again"
            );
        }
    }
    let connector = property(&profile.0, "UsesKeyConnector");
    ensure!(
        connector.is_null() || connector.is_boolean(),
        "Invalid current Key Connector status"
    );
    if crate::key_connector::enrollment::is_new(&token.0) {
        ensure!(
            connector.as_bool() != Some(true)
                && property(&profile.0, "HasMasterPassword").as_bool() != Some(true),
            "Account unlock method changed. Sign in again"
        );
    }
    if connector.as_bool() == Some(true) {
        ensure!(
            unlock_method(&token.0)?.0 == Step::KeyConnector,
            "Account unlock method changed. Sign in again"
        );
    }
    ensure!(
        connector.as_bool() != Some(false) || !crate::key_connector::eligible(&token.0),
        "Account unlock method changed. Sign in again"
    );
    for field in ["ForcePasswordReset", "forcePasswordReset"] {
        let reset = &profile.0[field];
        ensure!(
            reset.is_null() || reset.is_boolean(),
            "Invalid current password-reset status"
        );
        if reset.as_bool() == Some(true) {
            token.0["ForcePasswordReset"] = true.into();
        }
    }
    control.check()?;
    Ok(())
}
