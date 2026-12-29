//! Memory-only password login continuations, separate from authenticated account snapshots.
use crate::{
    server::{self, Endpoints, Session},
    vault_transfer::Json,
};
use anyhow::{Context, Result, ensure};
use base64::{Engine, engine::general_purpose::STANDARD};
use reqwest::{
    StatusCode,
    blocking::{Client, Response},
};
use ring::pbkdf2;
use serde_json::{Value, json};
use std::{
    fmt,
    io::Read,
    num::NonZeroU32,
    sync::Arc,
    time::{Duration, Instant},
};
use zeroize::Zeroizing;

/// The source login strategy expires five minutes after its first challenge response.
pub const LOGIN_TIMEOUT: Duration = Duration::from_secs(5 * 60);
/// Requests a server-controlled remembered-device token after successful two-step verification.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum RememberChoice {
    #[default]
    No,
    ThisDevice,
}
/// Shares cancellation with the window and separates accepted-token time from final cache commit.
#[derive(Default)]
pub struct LoginControl {
    gate: crate::vault_transfer::TransferControl,
    started: std::sync::atomic::AtomicBool,
    token_received: std::sync::atomic::AtomicBool,
}
impl LoginControl {
    pub fn cancel(&self) -> bool {
        self.gate.cancel()
    }
    pub fn is_committed(&self) -> bool {
        self.gate.is_committed()
    }
    pub fn has_token_response(&self) -> bool {
        self.token_received
            .load(std::sync::atomic::Ordering::Acquire)
    }
    pub fn check(&self) -> Result<()> {
        self.gate.check()
    }
    pub(crate) fn begin_commit(&self) -> Result<()> {
        self.gate.begin_commit()
    }
    pub(crate) fn begin(&self) -> Result<()> {
        self.check()?;
        ensure!(
            !self.started.swap(true, std::sync::atomic::Ordering::AcqRel),
            "A login control can only start one attempt"
        );
        Ok(())
    }
    pub(crate) fn token_received(&self) {
        self.token_received
            .store(true, std::sync::atomic::Ordering::Release);
    }
}

/// Supported native password sign-in verification routes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LoginStep {
    NewDevice,
    Authenticator,
    Email,
    Yubikey,
    /// FIDO2 WebAuthn; `complete` shows the Windows security key dialog and ignores the code.
    WebAuthn,
    /// Duo in the browser; `complete` opens it and ignores the code.
    Duo,
    /// Duo that the user's organization requires.
    OrganizationDuo,
}
impl LoginStep {
    /// Whether the user types a code; the other methods have their own window.
    pub fn takes_code(self) -> bool {
        !matches!(self, Self::WebAuthn | Self::Duo | Self::OrganizationDuo)
    }
    pub(crate) fn provider(self) -> Option<&'static str> {
        match self {
            Self::NewDevice => None,
            Self::Authenticator => Some("0"),
            Self::Email => Some("1"),
            Self::Yubikey => Some("3"),
            Self::WebAuthn => Some("7"),
            Self::Duo => Some("2"),
            Self::OrganizationDuo => Some("6"),
        }
    }
}

/// A challenge carries no authenticated session and cannot expose vault data.
pub enum LoginAttempt {
    Authenticated(Box<Session>),
    Verification(Box<PendingLogin>),
    PasswordChange(Box<crate::password_change::Pending>),
}

pub(crate) enum LoginGrant {
    Vault(Box<Session>),
    PasswordChange(Box<crate::password_change::Pending>),
}
impl LoginGrant {
    fn into_attempt(self) -> LoginAttempt {
        match self {
            Self::Vault(session) => LoginAttempt::Authenticated(session),
            Self::PasswordChange(pending) => LoginAttempt::PasswordChange(pending),
        }
    }
}

#[derive(Debug)]
struct LoginRejected(String);
impl fmt::Display for LoginRejected {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.0)
    }
}
impl std::error::Error for LoginRejected {}

pub(crate) enum Reply {
    Token,
    Challenge(LoginStep),
}

pub(crate) fn classify(status: StatusCode, value: &Value) -> Result<Reply> {
    if status == StatusCode::OK {
        return Ok(Reply::Token);
    }
    if status == StatusCode::BAD_REQUEST {
        ensure!(
            !matches!(
                value["error"].as_str(),
                Some("version_header_missing" | "invalid_client_version")
            ),
            "This server requires a newer app version. Update Harbor Vault and sign in again."
        );
        if value["TwoFactorProviders2"]
            .as_object()
            .is_some_and(|providers| !providers.is_empty())
        {
            let (step, _) = two_step(&value["TwoFactorProviders2"])?;
            return Ok(Reply::Challenge(step));
        }
        if value["ErrorModel"]["Message"].as_str() == Some("new device verification required") {
            return Ok(Reply::Challenge(LoginStep::NewDevice));
        }
        ensure!(
            value["SsoOrganizationIdentifier"]
                .as_str()
                .is_none_or(str::is_empty),
            "This account requires single sign-on."
        );
    }
    Err(LoginRejected(rejection(status, value)).into())
}

/// Tells what the server said, since a wrong password is only one of the possible reasons.
fn rejection(status: StatusCode, value: &Value) -> String {
    let description = value["error_description"].as_str().unwrap_or_default();
    if description.contains("Invalid New Device OTP") {
        return "Invalid verification code".into();
    }
    let reason = server::failure_reason(crate::password_prelogin::property(value, "ErrorModel"));
    if reason.is_empty() {
        return format!("Server rejected sign-in ({status})");
    }
    if description == "invalid_username_or_password" {
        // Bitwarden US and EU keep separate accounts and give this answer for an unknown one.
        return format!(
            "Server rejected sign-in: {reason} Also check that you chose the right server."
        );
    }
    format!("Server rejected sign-in: {reason}")
}

/// The method to show first, in Desktop's order, and every supported method the server offers.
///
/// # Errors
/// Names the provider when none of the offered ones is supported.
pub(crate) fn two_step(providers: &Value) -> Result<(LoginStep, Vec<LoginStep>)> {
    let methods: Vec<_> = [
        LoginStep::Email,
        LoginStep::Authenticator,
        LoginStep::Yubikey,
        LoginStep::WebAuthn,
        LoginStep::Duo,
        LoginStep::OrganizationDuo,
    ]
    .into_iter()
    .filter(|method| method.takes_code() || cfg!(target_os = "windows"))
    .filter(|method| {
        method
            .provider()
            .is_some_and(|id| providers.get(id).is_some())
    })
    .collect();
    let preferred = [
        LoginStep::OrganizationDuo,
        LoginStep::WebAuthn,
        LoginStep::Yubikey,
        LoginStep::Duo,
        LoginStep::Authenticator,
        LoginStep::Email,
    ]
    .into_iter()
    .find(|method| methods.contains(method))
    .with_context(|| unsupported_providers(providers))?;
    Ok((preferred, methods))
}

/// Gets the proof of a method without a code: from the Windows security key dialog or Duo.
///
/// # Errors
/// Rejects foreign challenges; cancellation and failed verification can be retried.
pub(crate) fn external_token(
    step: LoginStep,
    providers: &Value,
    endpoints: &Endpoints,
    control: &LoginControl,
    expires: Instant,
) -> Result<Zeroizing<String>> {
    let options = &providers[step.provider().context("This method needs a code")?];
    if step != LoginStep::WebAuthn {
        return crate::duo::token(options, endpoints, control, expires)
            .map_err(|error| LoginRejected(format!("{error:#}")).into());
    }
    let request = crate::webauthn_login::Request::new(options, &endpoints.identity)?;
    let assertion = crate::webauthn_login::assert(&request, None).context(LoginRejected(
        "Security key verification failed or was cancelled".into(),
    ))?;
    Ok(Zeroizing::new(request.token(&assertion)))
}

fn unsupported_providers(providers: &Value) -> &'static str {
    if providers.get("6").is_some() || providers.get("2").is_some() {
        "Duo two-step sign-in is supported only on Windows"
    } else if providers.get("7").is_some() {
        "Security key (FIDO2 WebAuthn) two-step sign-in is supported only on Windows"
    } else {
        "This sign-in requires a two-step provider that is not supported yet"
    }
}

pub(crate) fn retryable(error: &anyhow::Error) -> bool {
    error.is::<LoginRejected>()
}

pub(crate) fn token_reply(response: Response) -> Result<(StatusCode, Json)> {
    let status = response.status();
    let mut bytes = Zeroizing::new(Vec::new());
    response
        .take(32 * 1024 * 1024 + 1)
        .read_to_end(&mut bytes)?;
    ensure!(
        bytes.len() <= 32 * 1024 * 1024,
        "Login response exceeds 32 MiB"
    );
    let value = Json(if bytes.is_empty() {
        Value::Null
    } else {
        serde_json::from_slice(&bytes).context("Invalid server login JSON")?
    });
    Ok((status, value))
}

pub(crate) fn device_type() -> &'static str {
    if cfg!(target_os = "macos") {
        "7"
    } else if cfg!(target_os = "windows") {
        "6"
    } else {
        "8"
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum LoginMethod {
    Password,
    Sso,
    Device,
}
pub(crate) struct LoginToken {
    pub method: LoginMethod,
    pub reply: Json,
    pub required_policy: Option<crate::password_policy::Policy>,
    pub feature_flags: Value,
}

/// Owns zeroizing password/proof for authentication and an independently derived unlock key.
pub struct PendingLogin {
    client: Client,
    endpoints: Endpoints,
    email: String,
    settings: Value,
    feature_flags: Value,
    master: Zeroizing<[u8; 32]>,
    password: Zeroizing<String>,
    hash: Zeroizing<String>,
    two_factor: Zeroizing<String>,
    device_otp: Zeroizing<String>,
    device: String,
    step: LoginStep,
    methods: Vec<LoginStep>,
    providers: Value,
    email_hint: Option<String>,
    email_sent: bool,
    required_policy: Option<crate::password_policy::Policy>,
    remember_choice: RememberChoice,
    remembered_device: Option<crate::remember_device::Store>,
    expires: Instant,
    control: Arc<LoginControl>,
}
impl fmt::Debug for PendingLogin {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("PendingLogin { secrets: <redacted> }")
    }
}
impl PendingLogin {
    /// Starts a password login without persisting a challenge or the plaintext password.
    pub fn begin(
        address: &str,
        email: &str,
        password: &str,
        otp: &str,
        device: &str,
    ) -> Result<LoginAttempt> {
        Self::begin_controlled(address, email, password, otp, device, Arc::default())
    }
    pub(crate) fn begin_to(
        endpoints: Endpoints,
        email: &str,
        password: &str,
        otp: &str,
        device: &str,
    ) -> Result<LoginAttempt> {
        Self::begin_with(
            endpoints,
            email,
            password,
            otp,
            device,
            Arc::default(),
            None,
        )
    }
    /// Starts a cancellable sign-in without allowing cancellation to race its final cache commit.
    pub fn begin_controlled(
        address: &str,
        email: &str,
        password: &str,
        otp: &str,
        device: &str,
        control: Arc<LoginControl>,
    ) -> Result<LoginAttempt> {
        Self::begin_with(
            Endpoints::new(address)?,
            email,
            password,
            otp,
            device,
            control,
            None,
        )
    }
    pub(crate) fn begin_stored(
        endpoints: Endpoints,
        email: &str,
        password: &str,
        otp: &str,
        device: &str,
        control: Arc<LoginControl>,
        store: crate::remember_device::Store,
    ) -> Result<LoginAttempt> {
        Self::begin_with(
            endpoints,
            email,
            password,
            otp,
            device,
            control,
            Some(store),
        )
    }
    fn begin_with(
        endpoints: Endpoints,
        email: &str,
        password: &str,
        otp: &str,
        device: &str,
        control: Arc<LoginControl>,
        remembered_device: Option<crate::remember_device::Store>,
    ) -> Result<LoginAttempt> {
        control.begin()?;
        let email = email.trim().to_lowercase();
        ensure!(
            email.contains('@')
                && email.len() <= 320
                && !email.chars().any(char::is_control)
                && !password.is_empty(),
            "Enter your account email and master password"
        );
        let client = Session::client()?;
        let prelogin = crate::password_prelogin::fetch(&client, &endpoints, &email, &control)?;
        let settings = prelogin.settings;
        let salt = crate::password_prelogin::salt(&settings, &email)?;
        let master = server::derive(password, salt, &settings)?;
        let mut hash = Zeroizing::new([0; 32]);
        pbkdf2::derive(
            pbkdf2::PBKDF2_HMAC_SHA256,
            NonZeroU32::new(1).expect("One hash iteration"),
            password.as_bytes(),
            &*master,
            &mut *hash,
        );
        let mut pending = Box::new(Self {
            client,
            endpoints,
            email,
            settings,
            feature_flags: prelogin.feature_flags,
            master,
            password: Zeroizing::new(password.into()),
            hash: Zeroizing::new(STANDARD.encode(*hash)),
            two_factor: Zeroizing::new(otp.trim().to_owned()),
            device_otp: Zeroizing::new(String::new()),
            device: device.to_owned(),
            step: LoginStep::NewDevice,
            methods: Vec::new(),
            providers: Value::Null,
            email_hint: None,
            email_sent: false,
            required_policy: None,
            remember_choice: RememberChoice::No,
            remembered_device,
            expires: Instant::now() + LOGIN_TIMEOUT,
            control,
        });
        if let Some(grant) = pending.exchange()? {
            return Ok(grant.into_attempt());
        }
        pending.expires = Instant::now() + LOGIN_TIMEOUT;
        Ok(LoginAttempt::Verification(pending))
    }
    /// Returns the public verification route without exposing request secrets.
    pub fn step(&self) -> LoginStep {
        self.step
    }
    /// Returns only supported methods advertised for this pending login.
    pub fn methods(&self) -> &[LoginStep] {
        &self.methods
    }
    /// Returns the server's optional masked email hint, never a login proof.
    pub fn email_hint(&self) -> Option<&str> {
        self.email_hint.as_deref()
    }
    pub(crate) fn select_method(&mut self, method: LoginStep) -> Result<()> {
        self.ensure_alive()?;
        ensure!(
            self.step != LoginStep::NewDevice && self.methods.contains(&method),
            "This verification method is not available for this sign-in"
        );
        self.step = method;
        self.remember_choice = RememberChoice::No;
        self.two_factor = Zeroizing::new(String::new());
        self.activate()
    }
    pub(crate) fn activate(&mut self) -> Result<()> {
        if self.step == LoginStep::Email && !self.email_sent {
            self.resend()?;
        }
        Ok(())
    }
    /// Checks the fixed challenge lifetime without extending it on retries or resend.
    pub fn expired(&self) -> bool {
        !self.control.has_token_response() && self.expires < Instant::now()
    }
    pub(crate) fn deadline(&self) -> Instant {
        self.expires
    }
    pub(crate) fn control(&self) -> Arc<LoginControl> {
        self.control.clone()
    }
    fn ensure_alive(&self) -> Result<()> {
        self.control.check()?;
        ensure!(!self.expired(), "Login session expired. Sign in again");
        Ok(())
    }
    /// Submits a new-device code or an authenticator code to the same login attempt.
    pub(crate) fn complete(
        &mut self,
        code: &str,
        remember: RememberChoice,
    ) -> Result<Option<LoginGrant>> {
        self.ensure_alive()?;
        if code.is_empty() && self.step.takes_code() {
            return Err(LoginRejected("Enter a verification code".into()).into());
        }
        self.remember_choice = if self.step == LoginStep::NewDevice {
            RememberChoice::No
        } else {
            remember
        };
        match self.step {
            LoginStep::NewDevice => self.device_otp = Zeroizing::new(code.to_owned()),
            LoginStep::Authenticator | LoginStep::Email | LoginStep::Yubikey => {
                self.two_factor = Zeroizing::new(code.trim().to_owned());
            }
            step @ (LoginStep::WebAuthn | LoginStep::Duo | LoginStep::OrganizationDuo) => {
                // A server challenge is single use, so request a fresh one before signing.
                self.two_factor = Zeroizing::new(String::new());
                if let Some(grant) = self.exchange()? {
                    return Ok(Some(grant));
                }
                ensure!(
                    self.step == step,
                    "This verification method is no longer offered. Sign in again"
                );
                self.two_factor = external_token(
                    step,
                    &self.providers,
                    &self.endpoints,
                    &self.control,
                    self.expires,
                )?;
            }
        }
        self.exchange()
    }
    fn exchange(&mut self) -> Result<Option<LoginGrant>> {
        self.ensure_alive()?;
        let mut form = vec![
            ("grant_type", "password"),
            ("username", self.email.as_str()),
            ("password", self.hash.as_str()),
            ("scope", "api offline_access"),
            ("client_id", "desktop"),
            ("deviceType", device_type()),
            ("deviceIdentifier", self.device.as_str()),
            ("deviceName", "Harbor Vault"),
        ];
        let factor = if !self.two_factor.is_empty() {
            Some((
                self.step.provider().unwrap_or("0"),
                self.two_factor.as_str(),
                self.remember_choice,
            ))
        } else {
            self.remembered_device
                .as_ref()
                .and_then(|store| store.token())
                .map(|token| ("5", token, RememberChoice::No))
        };
        if let Some((provider, token, remember)) = factor {
            form.extend([
                ("twoFactorProvider", provider),
                ("twoFactorToken", token),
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
        if !self.device_otp.is_empty() {
            form.push(("newDeviceOtp", self.device_otp.as_str()));
        }
        let response = self
            .client
            .post(format!("{}/connect/token", self.endpoints.identity))
            .header("Device-Type", device_type())
            .form(&form)
            .send()
            .context("Cannot reach server login")?;
        let (status, token) = token_reply(response)?;
        self.ensure_alive()?;
        if status == StatusCode::BAD_REQUEST
            && token.0["TwoFactorProviders2"]
                .as_object()
                .is_some_and(|providers| !providers.is_empty())
            && let Some(store) = self.remembered_device.as_mut()
        {
            store.clear()?;
        }
        let reply = classify(status, &token.0)?;
        match reply {
            Reply::Challenge(step) => {
                if step == LoginStep::NewDevice {
                    self.step = step;
                    self.methods.clear();
                    self.email_hint = None;
                } else {
                    if let Some(policy) = crate::password_policy::Policy::required_change(
                        &token.0,
                        &self.password,
                        &self.email,
                    )? {
                        self.required_policy = Some(policy);
                    }
                    let providers = &token.0["TwoFactorProviders2"];
                    self.methods = two_step(providers)?.1;
                    self.email_hint = match &providers["1"]["Email"] {
                        Value::Null => None,
                        Value::String(hint)
                            if hint.len() <= 320 && !hint.chars().any(char::is_control) =>
                        {
                            Some(hint.clone())
                        }
                        _ => anyhow::bail!("Invalid two-step email destination"),
                    };
                    self.providers = providers.clone();
                    if !self.methods.contains(&self.step) {
                        self.step = step;
                        self.two_factor = Zeroizing::new(String::new());
                    }
                }
                Ok(None)
            }
            Reply::Token => {
                self.control.token_received();
                if let Some(store) = self.remembered_device.as_mut() {
                    store.accept_reply(&token.0)?;
                }
                let mut grant = Session::from_login(
                    self.client.clone(),
                    self.endpoints.clone(),
                    &self.email,
                    &self.master,
                    &self.password,
                    self.settings.clone(),
                    LoginToken {
                        method: LoginMethod::Password,
                        reply: token,
                        required_policy: self.required_policy,
                        feature_flags: self.feature_flags.clone(),
                    },
                )?;
                self.ensure_alive()?;
                if let LoginGrant::Vault(session) = &mut grant {
                    session.set_remembered_device(self.remembered_device.take());
                }
                Ok(Some(grant))
            }
        }
    }
    /// Sends a verification email without extending the existing login deadline.
    pub(crate) fn resend(&mut self) -> Result<()> {
        self.ensure_alive()?;
        ensure!(
            matches!(self.step, LoginStep::NewDevice | LoginStep::Email),
            "This verification method cannot resend an email code"
        );
        let (path, body) = if self.step == LoginStep::Email {
            (
                "/two-factor/send-email-login",
                Json(json!({
                    "email":self.email,
                    "masterPasswordHash":self.hash.as_str(),
                    "deviceIdentifier":self.device,
                    "ssoEmail2FaSessionToken":"",
                    "authRequestAccessCode":"",
                    "authRequestId":""
                })),
            )
        } else {
            (
                "/accounts/resend-new-device-otp",
                Json(json!({"email":self.email,"masterPasswordHash":self.hash.as_str()})),
            )
        };
        server::response(
            self.client
                .post(format!("{}{path}", self.endpoints.api))
                .json(&body.0)
                .send()
                .context("Cannot request a new verification code")?,
        )?;
        self.ensure_alive()?;
        if self.step == LoginStep::Email {
            self.email_sent = true;
        }
        Ok(())
    }
}
