//! Immutable review of a server login request before sharing an existing vault key.
use crate::{password_prelogin::property, server};
use anyhow::{Context, Result, ensure};
use base64::{Engine, engine::general_purpose::STANDARD};
use bitwarden_core::key_management::{KeySlotIds, SymmetricKeySlotId};
use bitwarden_crypto::{
    BitwardenLegacyKeyBytes, KeyStore, PublicKey, SpkiPublicKeyBytes, SymmetricCryptoKey,
    UnsignedSharedKey,
};
use chrono::{DateTime, Utc};
use serde_json::Value;
use sha2::{Digest, Sha256};

/// A display snapshot bound to one authenticated account and the request's original public key.
#[derive(Clone, Debug)]
pub struct Review {
    id: String,
    email: String,
    environment: String,
    public_key: PublicKey,
    fingerprint: String,
    device: String,
    location: String,
    created: DateTime<Utc>,
}
impl Review {
    pub fn email(&self) -> &str {
        &self.email
    }
    pub fn fingerprint(&self) -> &str {
        &self.fingerprint
    }
    pub fn device(&self) -> &str {
        &self.device
    }
    pub fn location(&self) -> &str {
        &self.location
    }
    pub fn created(&self) -> String {
        self.created.to_rfc3339()
    }
    pub(crate) fn id(&self) -> &str {
        &self.id
    }
    pub(crate) fn from_response(value: &Value, email: &str, environment: &str) -> Result<Self> {
        pending(value)?;
        let id = text(value, "Id", 64)?;
        server::validate_identifier(&id)?;
        let encoded = text(value, "PublicKey", 4096)?;
        let bytes = SpkiPublicKeyBytes::from(STANDARD.decode(encoded)?);
        let public_key = PublicKey::from_der(&bytes).context("Invalid login request public key")?;
        // Desktop hashes SPKI before the legacy fingerprint expansion.
        let fingerprint_key = SpkiPublicKeyBytes::from(Sha256::digest(bytes.as_ref()).to_vec());
        let fingerprint = bitwarden_crypto::fingerprint(&email.to_lowercase(), &fingerprint_key)?;
        let device = display_text(value, "RequestDeviceType")?;
        let country = display_text(value, "RequestCountryName")?;
        let ip = display_text(value, "RequestIpAddress")?;
        Ok(Self {
            id,
            email: email.to_owned(),
            environment: environment.into(),
            public_key,
            fingerprint,
            device,
            location: format!("{country} ({ip})"),
            created: created(value)?,
        })
    }
    pub(crate) fn check_current(
        &self,
        value: &Value,
        email: &str,
        environment: &str,
    ) -> Result<()> {
        ensure!(
            self.email == email && self.environment == environment,
            "Login request belongs to another account or environment"
        );
        let current = Self::from_response(value, email, environment)?;
        ensure!(
            self.id == current.id
                && self.public_key == current.public_key
                && self.created == current.created,
            "Login request changed. Review the request again"
        );
        Ok(())
    }
    pub(crate) fn wrap_key(&self, key: &[u8]) -> Result<String> {
        let key = SymmetricCryptoKey::try_from(&BitwardenLegacyKeyBytes::from(key))?;
        let store: KeyStore<KeySlotIds> = KeyStore::default();
        let mut context = store.context_mut();
        #[expect(
            deprecated,
            reason = "Import the existing native session key into the SDK encapsulation context"
        )]
        context.set_symmetric_key(SymmetricKeySlotId::User, key)?;
        Ok(
            UnsignedSharedKey::encapsulate(SymmetricKeySlotId::User, &self.public_key, &context)?
                .to_string(),
        )
    }
}
fn text(value: &Value, name: &str, limit: usize) -> Result<String> {
    let text = property(value, name)
        .as_str()
        .context("Missing login request details")?;
    ensure!(
        !text.is_empty() && text.len() <= limit && !text.chars().any(char::is_control),
        "Invalid login request details"
    );
    Ok(text.to_owned())
}
fn created(value: &Value) -> Result<DateTime<Utc>> {
    Ok(DateTime::parse_from_rfc3339(&text(value, "CreationDate", 64)?)?.with_timezone(&Utc))
}
fn display_text(value: &Value, name: &str) -> Result<String> {
    if property(value, name).is_null() || property(value, name).as_str() == Some("") {
        Ok("Unknown".into())
    } else {
        text(value, name, 128)
    }
}
pub(crate) fn pending(value: &Value) -> Result<()> {
    unanswered(value)?;
    ensure!(
        Utc::now()
            .signed_duration_since(created(value)?)
            .num_seconds()
            < 15 * 60,
        "Login request expired"
    );
    Ok(())
}
pub(crate) fn unanswered(value: &Value) -> Result<()> {
    let approved = property(value, "RequestApproved");
    ensure!(
        approved.is_null() || approved.is_boolean(),
        "Invalid login request approval status"
    );
    ensure!(
        approved.as_bool() != Some(true) && property(value, "ResponseDate").is_null(),
        "This login request is no longer valid"
    );
    Ok(())
}

pub(crate) fn latest(value: &Value, email: &str, environment: &str) -> Result<Option<Review>> {
    let rows = property(value, "Data")
        .as_array()
        .context("Missing pending login requests")?;
    ensure!(rows.len() <= 1024, "Too many pending login requests");
    let mut latest = None;
    for row in rows {
        // Answered and expired rows may remain in an eventually consistent pending list.
        let approved = property(row, "RequestApproved");
        ensure!(
            approved.is_null() || approved.is_boolean(),
            "Invalid login request approval status"
        );
        if approved.as_bool() == Some(true)
            || !property(row, "ResponseDate").is_null()
            || Utc::now()
                .signed_duration_since(created(row)?)
                .num_seconds()
                >= 15 * 60
        {
            continue;
        }
        let review = Review::from_response(row, email, environment)?;
        if latest
            .as_ref()
            .is_none_or(|previous: &Review| review.created > previous.created)
        {
            latest = Some(review);
        }
    }
    Ok(latest)
}
