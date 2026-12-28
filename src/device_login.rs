//! Memory-only standard login-with-device requester, bound to one account and RSA key.
pub(crate) mod hub;
mod request;
use crate::{
    login_challenge::{
        self, LoginControl, LoginGrant, LoginMethod, LoginStep, LoginToken, RememberChoice,
    },
    password_prelogin,
    remember_device::Store,
    server::{self, Endpoints, Session},
    vault_transfer::Json,
};
use anyhow::{Context, Result, ensure};
use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
pub(crate) use request::{AdminRequestGone, Approval};
use reqwest::{StatusCode, blocking::Client};
use serde_json::{Value, json};
use std::{fmt, sync::Arc, time::Instant};
use zeroize::Zeroizing;

/// Public waiting state; request secrets remain exclusively in the controller.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct View {
    pub email: String,
    pub fingerprint: String,
    pub can_resend: bool,
    pub connection_error: Option<String>,
    pub device_management_url: String,
}
struct Verification {
    step: LoginStep,
    methods: Vec<LoginStep>,
    providers: Value,
    hint: Option<String>,
    email_sent: bool,
    expires: Instant,
    started: bool,
}
/// Owns the original request key until approval and a zeroizing user key during verification.
pub struct Pending {
    client: Client,
    endpoints: Endpoints,
    email: String,
    device: String,
    settings: Value,
    feature_flags: Value,
    approval: Approval,
    control: Arc<LoginControl>,
    key: Option<Zeroizing<Vec<u8>>>,
    verification: Option<Verification>,
    store: Option<Store>,
    two_factor: Zeroizing<String>,
    device_otp: Zeroizing<String>,
    remember: RememberChoice,
}
impl fmt::Debug for Pending {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("PendingDeviceLogin").finish_non_exhaustive()
    }
}

/// Queries the source known-device gate without authenticating or creating a request.
///
/// # Errors
/// Rejects invalid identity, cancellation, network failure and non-boolean replies.
pub fn known_device(
    address: &str,
    email: &str,
    device: &str,
    control: &LoginControl,
) -> Result<bool> {
    let endpoints = Endpoints::new(address)?;
    let account = server::SavedAccount::from_endpoints(&endpoints, email)?;
    known(
        &Session::client()?,
        &endpoints,
        &account.email,
        device,
        control,
    )
}
fn known(
    client: &Client,
    endpoints: &Endpoints,
    email: &str,
    device: &str,
    control: &LoginControl,
) -> Result<bool> {
    control.check()?;
    server::validate_identifier(device)?;
    let value = server::response(
        client
            .get(format!("{}/devices/knowndevice", endpoints.api))
            .header("X-Device-Identifier", device)
            .header("X-Request-Email", URL_SAFE_NO_PAD.encode(email))
            .send()
            .context("Cannot check whether this device is known")?,
    )?;
    control.check()?;
    value.as_bool().context("Invalid known-device response")
}
impl Pending {
    pub(crate) fn begin(
        endpoints: Endpoints,
        email: &str,
        device: &str,
        control: Arc<LoginControl>,
        store: Store,
    ) -> Result<Self> {
        control.begin()?;
        let account = server::SavedAccount::from_endpoints(&endpoints, email)?;
        let client = Session::client()?;
        ensure!(
            known(&client, &endpoints, &account.email, device, &control)?,
            "Login with device is available only on a known device"
        );
        let prelogin = password_prelogin::fetch(&client, &endpoints, &account.email, &control)?;
        let approval = Approval::start(
            client.clone(),
            endpoints.clone(),
            &account.email,
            device,
            control.clone(),
        )?;
        Ok(Self {
            client,
            endpoints,
            email: account.email,
            device: device.into(),
            settings: prelogin.settings,
            feature_flags: prelogin.feature_flags,
            approval,
            control,
            key: None,
            verification: None,
            store: Some(store),
            two_factor: Zeroizing::new(String::new()),
            device_otp: Zeroizing::new(String::new()),
            remember: RememberChoice::No,
        })
    }
    pub(crate) fn control(&self) -> Arc<LoginControl> {
        self.control.clone()
    }
    pub(crate) fn expired(&self) -> bool {
        if self.control.has_token_response() {
            return false;
        }
        let deadline = self
            .verification
            .as_ref()
            .map_or(self.approval.deadline(), |v| v.expires);
        Instant::now() >= deadline
    }
    fn alive(&self) -> Result<()> {
        self.control.check()?;
        ensure!(!self.expired(), "Login request expired. Sign in again");
        Ok(())
    }
    pub(crate) fn view(&self) -> Option<View> {
        if self.verification.is_some() || self.expired() {
            None
        } else {
            self.approval.view()
        }
    }
    pub(crate) fn ready(&mut self) -> bool {
        self.verification.is_none() && self.approval.ready()
    }
    pub(crate) fn resend_notification(&mut self) -> Result<()> {
        self.alive()?;
        ensure!(
            self.verification.is_none(),
            "Login request is not waiting for approval"
        );
        self.approval.resend_notification()
    }
    pub(crate) fn check_approval(&mut self) -> Result<Option<LoginGrant>> {
        self.alive()?;
        ensure!(
            self.verification.is_none(),
            "Login request is not waiting for approval"
        );
        let Some(key) = self.approval.poll(None)? else {
            return Ok(None);
        };
        self.key = Some(key);
        self.verification = Some(Verification {
            step: LoginStep::NewDevice,
            methods: Vec::new(),
            providers: Value::Null,
            hint: None,
            email_sent: false,
            expires: Instant::now() + login_challenge::LOGIN_TIMEOUT,
            started: false,
        });
        // The approval is used up, so a refusal here must not leave a code prompt open.
        self.exchange().map_err(|error| {
            if login_challenge::retryable(&error) {
                anyhow::anyhow!("{error:#}")
            } else {
                error
            }
        })
    }
    pub(crate) fn step(&self) -> Option<LoginStep> {
        self.verification.as_ref().map(|v| v.step)
    }
    pub(crate) fn methods(&self) -> &[LoginStep] {
        self.verification
            .as_ref()
            .map_or(&[], |v| v.methods.as_slice())
    }
    pub(crate) fn email_hint(&self) -> Option<&str> {
        self.verification.as_ref().and_then(|v| v.hint.as_deref())
    }
    pub(crate) fn deadline(&self) -> Instant {
        self.verification
            .as_ref()
            .map_or(self.approval.deadline(), |v| v.expires)
    }
    pub(crate) fn activate(&mut self) -> Result<()> {
        if self
            .verification
            .as_ref()
            .is_some_and(|v| v.step == LoginStep::Email && !v.email_sent)
        {
            self.resend_code()?;
        }
        Ok(())
    }
    pub(crate) fn select(&mut self, method: LoginStep) -> Result<()> {
        self.alive()?;
        let verification = self
            .verification
            .as_mut()
            .context("No verification is pending")?;
        ensure!(
            verification.step != LoginStep::NewDevice && verification.methods.contains(&method),
            "Verification method unavailable"
        );
        verification.step = method;
        self.two_factor = Zeroizing::new(String::new());
        self.remember = RememberChoice::No;
        self.activate()
    }
    pub(crate) fn complete(
        &mut self,
        code: &str,
        remember: RememberChoice,
    ) -> Result<Option<LoginGrant>> {
        self.alive()?;
        let step = self.step().context("No verification is pending")?;
        if !step.takes_code() {
            // A server challenge is single use, so request a fresh one before signing.
            self.two_factor = Zeroizing::new(String::new());
            if let Some(grant) = self.exchange()? {
                return Ok(Some(grant));
            }
            let verification = self
                .verification
                .as_ref()
                .context("No verification is pending")?;
            ensure!(
                verification.step == step,
                "This verification method is no longer offered. Sign in again"
            );
            self.two_factor = login_challenge::external_token(
                step,
                &verification.providers,
                &self.endpoints,
                &self.control,
                verification.expires,
            )?;
            self.remember = remember;
            return self.exchange();
        }
        ensure!(
            !code.trim().is_empty() && code.len() <= 2048 && !code.chars().any(char::is_control),
            "Enter a valid verification code"
        );
        if step == LoginStep::NewDevice {
            self.device_otp = Zeroizing::new(code.into());
        } else {
            self.two_factor = Zeroizing::new(code.trim().into());
            self.remember = remember;
        }
        self.exchange()
    }
    fn exchange(&mut self) -> Result<Option<LoginGrant>> {
        self.alive()?;
        let verification = self
            .verification
            .as_ref()
            .context("Login approval is required")?;
        let mut form = vec![
            ("grant_type", "password"),
            ("username", self.email.as_str()),
            ("password", self.approval.code()),
            ("authRequest", self.approval.id()),
            ("scope", "api offline_access"),
            ("client_id", "desktop"),
            ("deviceType", login_challenge::device_type()),
            ("deviceIdentifier", self.device.as_str()),
            ("deviceName", "Harbor Vault"),
        ];
        let factor = if !self.two_factor.is_empty() {
            Some((
                verification.step.provider().unwrap_or("0"),
                self.two_factor.as_str(),
                self.remember,
            ))
        } else {
            self.store
                .as_ref()
                .and_then(Store::token)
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
            .header("Device-Type", login_challenge::device_type())
            .form(&form)
            .send()
            .context("Cannot exchange approved login")?;
        let (status, token) = login_challenge::token_reply(response)?;
        self.alive()?;
        if status == StatusCode::BAD_REQUEST
            && token.0["TwoFactorProviders2"]
                .as_object()
                .is_some_and(|p| !p.is_empty())
            && let Some(store) = self.store.as_mut()
        {
            store.clear()?;
        }
        match login_challenge::classify(status, &token.0)? {
            login_challenge::Reply::Challenge(step) => {
                let verification = self
                    .verification
                    .as_mut()
                    .expect("Verification established before exchange");
                if !verification.started {
                    verification.expires = Instant::now() + login_challenge::LOGIN_TIMEOUT;
                    verification.started = true;
                }
                if step == LoginStep::NewDevice {
                    verification.step = step;
                    verification.methods.clear();
                    verification.hint = None;
                } else {
                    let providers = &token.0["TwoFactorProviders2"];
                    verification.methods = login_challenge::two_step(providers)?.1;
                    verification.providers = providers.clone();
                    verification.hint = match &providers["1"]["Email"] {
                        Value::Null => None,
                        Value::String(hint)
                            if hint.len() <= 320 && !hint.chars().any(char::is_control) =>
                        {
                            Some(hint.clone())
                        }
                        _ => anyhow::bail!("Invalid two-step email destination"),
                    };
                    if !verification.methods.contains(&verification.step) {
                        verification.step = step;
                        self.two_factor = Zeroizing::new(String::new());
                    }
                }
                Ok(None)
            }
            login_challenge::Reply::Token => {
                let bearer = token.0["access_token"]
                    .as_str()
                    .context("Missing approved-login bearer")?;
                ensure!(
                    !bearer.is_empty()
                        && bearer.len() <= 32 * 1024
                        && !bearer.chars().any(char::is_whitespace),
                    "Invalid approved-login bearer"
                );
                ensure!(
                    token.0["expires_in"]
                        .as_u64()
                        .is_some_and(|seconds| (1..=86400).contains(&seconds)),
                    "Invalid approved-login lifetime"
                );
                self.control.token_received();
                if let Some(store) = self.store.as_mut() {
                    store.accept_reply(&token.0)?;
                }
                let mut grant = Session::from_approved_key(
                    self.client.clone(),
                    self.endpoints.clone(),
                    &self.email,
                    self.settings.clone(),
                    LoginToken {
                        method: LoginMethod::Device,
                        reply: token,
                        required_policy: None,
                        feature_flags: self.feature_flags.clone(),
                    },
                    self.key.take().context("Missing approved account key")?,
                    None,
                )?;
                self.alive()?;
                if let LoginGrant::Vault(session) = &mut grant {
                    session.set_remembered_device(self.store.take());
                }
                Ok(Some(grant))
            }
        }
    }
    pub(crate) fn resend_code(&mut self) -> Result<()> {
        self.alive()?;
        let step = self
            .verification
            .as_ref()
            .context("No verification is pending")?
            .step;
        ensure!(
            matches!(step, LoginStep::Email | LoginStep::NewDevice),
            "This verification method cannot resend email"
        );
        let (path, body) = if step == LoginStep::Email {
            (
                "/two-factor/send-email-login",
                Json(
                    json!({"email":self.email,"masterPasswordHash":"","deviceIdentifier":self.device,
                "ssoEmail2FaSessionToken":"","authRequestAccessCode":self.approval.code(),"authRequestId":self.approval.id()}),
                ),
            )
        } else {
            (
                "/accounts/resend-new-device-otp",
                Json(json!({"email":self.email,"masterPasswordHash":""})),
            )
        };
        server::response(
            self.client
                .post(format!("{}{path}", self.endpoints.api))
                // The server matches the approval request against the device type.
                .header("Device-Type", login_challenge::device_type())
                .json(&body.0)
                .send()
                .context("Cannot send device-login verification email")?,
        )?;
        self.alive()?;
        if step == LoginStep::Email {
            self.verification
                .as_mut()
                .expect("Verification was checked")
                .email_sent = true;
        }
        Ok(())
    }
}
