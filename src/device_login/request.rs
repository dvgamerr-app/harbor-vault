//! Shared standard request key, immutable binding and push-triggered approval fetch.
use super::{View, hub};
use crate::{
    login_challenge::LoginControl,
    password_prelogin::property,
    server::{self, Endpoints},
    vault_transfer::Json,
};
use anyhow::{Context, Result, ensure};
use base64::{Engine, engine::general_purpose::STANDARD};
use bitwarden_core::key_management::KeySlotIds;
use bitwarden_crypto::{
    KeyStore, Pkcs8PrivateKeyBytes, PrivateKey, PublicKeyEncryptionAlgorithm, SpkiPublicKeyBytes,
    UnsignedSharedKey,
};
use chrono::{DateTime, Utc};
use rand::{Rng, distributions::Alphanumeric, rngs::OsRng};
use reqwest::{StatusCode, Url, blocking::Client};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{
    sync::Arc,
    time::{Duration, Instant},
};
use zeroize::Zeroizing;
const REQUEST_LIFETIME: Duration = Duration::from_secs(15 * 60);
const RESEND_DELAY: Duration = Duration::from_secs(12);

struct Request {
    id: String,
    public_key: String,
    private_key: Option<PrivateKey>,
    code: Zeroizing<String>,
    created: DateTime<Utc>,
    expires: Instant,
    resend_at: Instant,
    fingerprint: String,
}
fn notification_url(endpoints: &Endpoints, id: &str) -> Result<Url> {
    let mut url = hub::url(endpoints, "anonymous-hub")?;
    url.query_pairs_mut().append_pair("Token", id);
    Ok(url)
}
fn text<'a>(value: &'a Value, name: &str, limit: usize) -> Result<&'a str> {
    let text = property(value, name)
        .as_str()
        .context("Missing login request details")?;
    ensure!(
        !text.is_empty() && text.len() <= limit && !text.chars().any(char::is_control),
        "Invalid login request details"
    );
    Ok(text)
}
fn created(value: &Value) -> Result<DateTime<Utc>> {
    Ok(DateTime::parse_from_rfc3339(text(value, "CreationDate", 64)?)?.with_timezone(&Utc))
}
pub(crate) struct Approval {
    client: Client,
    endpoints: Endpoints,
    email: String,
    device: String,
    control: Arc<LoginControl>,
    request: Request,
    hub: Option<hub::Hub>,
    notification: bool,
    connection_error: Option<String>,
    admin: Option<crate::admin_request::Store>,
}
#[derive(Debug)]
pub(crate) enum AdminRequestGone {
    Missing,
    Denied,
}
impl std::fmt::Display for AdminRequestGone {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Admin approval request is no longer pending")
    }
}
impl std::error::Error for AdminRequestGone {}
impl Approval {
    pub(crate) fn start(
        client: Client,
        endpoints: Endpoints,
        email: &str,
        device: &str,
        control: Arc<LoginControl>,
    ) -> Result<Self> {
        control.check()?;
        let request = Self::create(&client, &endpoints, email, device, &control, None)?;
        let hub = hub::Hub::start(
            notification_url(&endpoints, &request.id)?,
            request.id.clone(),
            control.clone(),
            Some(request.expires),
        );
        Ok(Self {
            client,
            endpoints,
            email: email.into(),
            device: device.into(),
            control,
            request,
            hub: Some(hub),
            notification: false,
            connection_error: None,
            admin: None,
        })
    }
    pub(crate) fn load_admin(
        client: Client,
        endpoints: Endpoints,
        email: &str,
        device: &str,
        store: crate::admin_request::Store,
        control: Arc<LoginControl>,
    ) -> Result<Option<Self>> {
        control.check()?;
        let snapshot = match store.load() {
            Ok(Some(snapshot)) => snapshot,
            Ok(None) => return Ok(None),
            Err(error) if error.is::<std::io::Error>() => return Err(error),
            // A damaged record can never open again, and keeping it would block every sign-in.
            Err(error) => {
                eprintln!("Discarding an unusable admin approval request: {error:#}");
                store.clear()?;
                return Ok(None);
            }
        };
        let der = Zeroizing::new(
            STANDARD
                .decode(snapshot.private_key.as_str())
                .context("Invalid protected admin private key")?,
        );
        let private = PrivateKey::from_der(&Pkcs8PrivateKeyBytes::from(der.as_slice()))?;
        let public = private.to_public_key().to_der()?;
        let fingerprint = bitwarden_crypto::fingerprint(
            email,
            &SpkiPublicKeyBytes::from(Sha256::digest(public.as_ref()).to_vec()),
        )?;
        let request = Request {
            id: snapshot.id,
            public_key: STANDARD.encode(public.as_ref()),
            private_key: Some(private),
            code: Zeroizing::new(String::new()),
            created: snapshot.created,
            expires: Instant::now(),
            resend_at: Instant::now(),
            fingerprint,
        };
        Ok(Some(Self {
            client,
            endpoints,
            email: email.into(),
            device: device.into(),
            control,
            request,
            hub: None,
            notification: false,
            connection_error: None,
            admin: Some(store),
        }))
    }
    pub(crate) fn start_admin(
        client: Client,
        endpoints: Endpoints,
        email: &str,
        device: &str,
        store: crate::admin_request::Store,
        bearer: &str,
        control: Arc<LoginControl>,
    ) -> Result<Self> {
        control.check()?;
        ensure!(
            store.load()?.is_none(),
            "An admin approval request is already stored"
        );
        let request = Self::create(&client, &endpoints, email, device, &control, Some(bearer))?;
        let der = request
            .private_key
            .as_ref()
            .context("Missing admin request private key")?
            .to_der()?;
        let der = Zeroizing::new(der.as_ref().to_vec());
        store.save(&crate::admin_request::Snapshot {
            id: request.id.clone(),
            created: request.created,
            private_key: Zeroizing::new(STANDARD.encode(der.as_slice())),
        }).context("Admin request was sent, but its private key could not be protected on this computer")?;
        control.check()?;
        let mut approval = Self {
            client,
            endpoints,
            email: email.into(),
            device: device.into(),
            control,
            request,
            hub: None,
            notification: false,
            connection_error: None,
            admin: Some(store),
        };
        approval.connect()?;
        Ok(approval)
    }
    pub(crate) fn is_admin(&self) -> bool {
        self.admin.is_some()
    }
    pub(crate) fn forget_admin(&self) -> Result<()> {
        if let Some(store) = &self.admin {
            store.clear()?;
        }
        Ok(())
    }
    pub(crate) fn deadline(&self) -> Instant {
        self.request.expires
    }
    pub(crate) fn id(&self) -> &str {
        &self.request.id
    }
    pub(crate) fn code(&self) -> &str {
        &self.request.code
    }
    pub(crate) fn expired(&self) -> bool {
        self.admin.is_none() && Instant::now() >= self.request.expires
    }
    fn alive(&self) -> Result<()> {
        self.control.check()?;
        ensure!(
            !self.expired(),
            "Login request expired. Request approval again"
        );
        Ok(())
    }
    fn create(
        client: &Client,
        endpoints: &Endpoints,
        email: &str,
        device: &str,
        control: &LoginControl,
        bearer: Option<&str>,
    ) -> Result<Request> {
        let private_key = PrivateKey::make(PublicKeyEncryptionAlgorithm::RsaOaepSha1);
        control.check()?;
        let public = private_key.to_public_key().to_der()?;
        let fingerprint_key = SpkiPublicKeyBytes::from(Sha256::digest(public.as_ref()).to_vec());
        let fingerprint = bitwarden_crypto::fingerprint(email, &fingerprint_key)?;
        let public_key = STANDARD.encode(public.as_ref());
        let code = Zeroizing::new(
            OsRng
                .sample_iter(Alphanumeric)
                .take(25)
                .map(char::from)
                .collect::<String>(),
        );
        let body = Json(
            json!({"email":email, "deviceIdentifier":device, "publicKey":public_key,"type":if bearer.is_some(){2}else{0},"accessCode":code.as_str()}),
        );
        let started = Instant::now();
        let post = if let Some(bearer) = bearer {
            client
                .post(format!("{}/auth-requests/admin-request", endpoints.api))
                .bearer_auth(bearer)
        } else {
            client
                .post(format!("{}/auth-requests/", endpoints.api))
                .header("Device-Identifier", device)
        };
        let response = post
            .header("Device-Type", crate::login_challenge::device_type())
            .json(&body.0)
            .send()
            .context("Cannot send login request")?;
        if bearer.is_some()
            && matches!(
                response.status(),
                StatusCode::UNAUTHORIZED | StatusCode::FORBIDDEN
            )
        {
            return Err(crate::sso::SessionExpired.into());
        }
        let value = Json(server::response(response)?);
        control.check()?;
        let id = text(&value.0, "Id", 64)?.to_owned();
        server::validate_identifier(&id)?;
        ensure!(
            text(&value.0, "PublicKey", 4096)? == public_key
                && text(&value.0, "RequestDeviceIdentifier", 320)? == device,
            "Server changed the login request identity"
        );
        let created = created(&value.0)?;
        let age = Utc::now().signed_duration_since(created).num_seconds();
        ensure!(
            age >= -60 && (bearer.is_some() || age < 900),
            "Invalid login request creation time"
        );
        if bearer.is_some() {
            crate::auth_requests::unanswered(&value.0)?;
        } else {
            crate::auth_requests::pending(&value.0)?;
        }
        let remaining = REQUEST_LIFETIME.saturating_sub(Duration::from_secs(age.max(0) as u64));
        Ok(Request {
            id,
            public_key,
            private_key: Some(private_key),
            code,
            created,
            expires: (Instant::now() + remaining).min(started + REQUEST_LIFETIME),
            resend_at: started + RESEND_DELAY,
            fingerprint,
        })
    }
    pub(crate) fn view(&self) -> Option<View> {
        if self.expired() {
            return None;
        }
        let base = self
            .endpoints
            .api
            .strip_suffix("/api")
            .unwrap_or(&self.endpoints.api);
        let web = match self.endpoints.api.as_str() {
            "https://api.bitwarden.com" => "https://vault.bitwarden.com",
            "https://api.bitwarden.eu" => "https://vault.bitwarden.eu",
            _ => base,
        };
        Some(View {
            email: self.email.clone(),
            fingerprint: self.request.fingerprint.clone(),
            can_resend: self.admin.is_none() && Instant::now() >= self.request.resend_at,
            connection_error: self.connection_error.clone(),
            device_management_url: format!("{web}/#/settings/security/device-management"),
        })
    }
    pub(crate) fn ready(&mut self) -> bool {
        if let Some(event) = self.hub.as_ref().and_then(hub::Hub::event) {
            self.hub = None;
            match event {
                hub::Event::Approved => self.notification = true,
                hub::Event::Failed(error) => self.connection_error = Some(error),
            }
        }
        self.notification || self.expired()
    }
    fn connect(&mut self) -> Result<()> {
        self.connection_error = None;
        self.hub = Some(hub::Hub::start(
            notification_url(&self.endpoints, &self.request.id)?,
            self.request.id.clone(),
            self.control.clone(),
            self.admin.is_none().then_some(self.request.expires),
        ));
        Ok(())
    }
    pub(crate) fn resend_notification(&mut self) -> Result<()> {
        self.alive()?;
        ensure!(
            self.admin.is_none(),
            "Admin approval requests cannot be resent"
        );
        ensure!(
            Instant::now() >= self.request.resend_at,
            "Wait twelve seconds before resending the notification"
        );
        self.hub = None;
        let request = Self::create(
            &self.client,
            &self.endpoints,
            &self.email,
            &self.device,
            &self.control,
            None,
        )?;
        self.request = request;
        self.notification = false;
        self.connect()
    }
    pub(crate) fn poll(&mut self, bearer: Option<&str>) -> Result<Option<Zeroizing<Vec<u8>>>> {
        self.alive()?;
        self.notification = false;
        let request = if let Some(bearer) = bearer {
            self.client
                .get(format!(
                    "{}/auth-requests/{}",
                    self.endpoints.api, self.request.id
                ))
                .bearer_auth(bearer)
        } else {
            self.client
                .get(format!(
                    "{}/auth-requests/{}/response",
                    self.endpoints.api, self.request.id
                ))
                .query(&[("code", self.request.code.as_str())])
        };
        let response = request
            .header("Device-Type", crate::login_challenge::device_type())
            .send()
            .map_err(reqwest::Error::without_url)
            .context("Cannot fetch login approval")?;
        if bearer.is_some()
            && matches!(
                response.status(),
                StatusCode::UNAUTHORIZED | StatusCode::FORBIDDEN
            )
        {
            return Err(crate::sso::SessionExpired.into());
        }
        if response.status() == StatusCode::NOT_FOUND {
            if self.is_admin() {
                return Err(AdminRequestGone::Missing.into());
            }
            self.request.resend_at = Instant::now();
            return self.resend_notification().map(|()| None);
        }
        let value = Json(server::response(response)?);
        self.alive()?;
        ensure!(
            text(&value.0, "Id", 64)? == self.request.id
                && created(&value.0)? == self.request.created,
            "Login approval belongs to another request"
        );
        for (name, expected) in [
            ("PublicKey", self.request.public_key.as_str()),
            ("RequestDeviceIdentifier", self.device.as_str()),
        ] {
            if !property(&value.0, name).is_null() {
                ensure!(
                    text(&value.0, name, 4096)? == expected,
                    "Login approval identity changed"
                );
            }
        }
        let approved = property(&value.0, "RequestApproved");
        ensure!(
            approved.is_null() || approved.is_boolean(),
            "Invalid login approval status"
        );
        if property(&value.0, "ResponseDate").is_null() {
            return self.connect().map(|()| None);
        }
        let response_date =
            DateTime::parse_from_rfc3339(text(&value.0, "ResponseDate", 64)?)?.with_timezone(&Utc);
        ensure!(
            response_date >= self.request.created
                && response_date <= Utc::now() + chrono::Duration::seconds(60),
            "Invalid approval response time"
        );
        if approved.as_bool() == Some(false) {
            if self.is_admin() {
                return Err(AdminRequestGone::Denied.into());
            }
            self.request.resend_at = Instant::now();
            return self.resend_notification().map(|()| None);
        }
        ensure!(
            approved.as_bool() == Some(true),
            "Missing login approval status"
        );
        let wrapped: UnsignedSharedKey = text(&value.0, "Key", 8192)?
            .parse()
            .context("Invalid approved account key")?;
        self.hub = None;
        let store: KeyStore<KeySlotIds> = KeyStore::default();
        let mut context = store.context_mut();
        let slot = context.add_local_private_key(
            self.request
                .private_key
                .take()
                .context("Login request key was already consumed")?,
        );
        let user = wrapped
            .decapsulate(slot, &mut context)
            .context("Cannot decrypt approved account key")?;
        #[expect(
            deprecated,
            reason = "Bridge the SDK-decapsulated key to the existing native Session representation"
        )]
        let key = Zeroizing::new(
            context
                .dangerous_get_symmetric_key(user)?
                .to_encoded()
                .as_ref()
                .to_vec(),
        );
        Ok(Some(key))
    }
}
