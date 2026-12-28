//! Encrypted organization-key metadata; possession does not imply a usable SDK key context.
use crate::password_prelogin::property;
use anyhow::{Context, Result, ensure};
use bitwarden_core::{
    Client, OrganizationId,
    key_management::{
        PrivateKeySlotId, SymmetricKeySlotId,
        account_cryptographic_state::WrappedAccountCryptographicState,
    },
};
use bitwarden_crypto::{BitwardenLegacyKeyBytes, EncString, SymmetricCryptoKey, UnsignedSharedKey};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeMap;
use zeroize::Zeroizing;

const MAX_KEY: usize = 128 * 1024;
const MAX_METADATA: usize = 16 * 1024 * 1024;

struct ConvertedKeys {
    sdk: Client,
    keys: Vec<(OrganizationId, Option<String>)>,
}

pub(crate) enum KeyContext {
    Unavailable(Option<&'static str>),
    Ready(Client),
}

impl Default for KeyContext {
    fn default() -> Self {
        Self::Unavailable(None)
    }
}

impl KeyContext {
    pub(crate) fn prepare(metadata: Option<&EncryptedKeys>, encoded: &[u8]) -> Result<Self> {
        let Some(metadata) = metadata else {
            return Ok(Self::default());
        };
        let Some(profile) = &metadata.profile else {
            return Ok(Self::default());
        };
        if metadata.account_keys.is_none() && metadata.private_key.is_none() {
            return Ok(Self::default());
        }
        let ConvertedKeys {
            sdk,
            keys: converted,
        } = match metadata.convert(encoded, profile) {
            Ok(converted) => converted,
            Err(_) => {
                return Ok(Self::Unavailable(Some(
                    "Account/provider organization-key conversion failed",
                )));
            }
        };
        // Source passes direct wrappers through conversion; SDK parsing/installation can still fail.
        let keys = converted
            .into_iter()
            .map(|(id, key)| {
                Ok((
                    id,
                    key.context("Missing direct organization-key wrapper")?
                        .parse::<UnsignedSharedKey>()
                        .context("Invalid direct organization-key wrapper")?,
                ))
            })
            .collect::<Result<Vec<_>>>()?;
        sdk.internal.initialize_org_crypto(keys).map_err(|_| {
            anyhow::anyhow!("Organization-key initialization failed; previous context retained")
        })?;
        Ok(Self::Ready(sdk))
    }

    pub(crate) fn report_unavailable(&self) {
        if let Self::Unavailable(Some(reason)) = self {
            eprintln!("Organization keys unavailable: {reason}");
        }
    }

    pub(crate) fn contains(&self, id: &str) -> bool {
        let (Self::Ready(sdk), Ok(id)) = (self, id.parse::<OrganizationId>()) else {
            return false;
        };
        sdk.internal
            .get_key_store()
            .context()
            .has_symmetric_key(SymmetricKeySlotId::Organization(id))
    }

    pub(crate) fn excludes(&self, id: &str) -> bool {
        matches!(self, Self::Ready(_)) && !self.contains(id)
    }

    pub(crate) fn scope(&self, id: &str) -> Result<crate::v2_crypto::Scope<'_>> {
        let Self::Ready(sdk) = self else {
            anyhow::bail!("Organization keys are unavailable");
        };
        crate::v2_crypto::Scope::organization(sdk, id)
    }

    pub(crate) fn user_scope(&self) -> Result<crate::v2_crypto::Scope<'_>> {
        let Self::Ready(sdk) = self else {
            anyhow::bail!("Account keys are unavailable");
        };
        Ok(crate::v2_crypto::Scope::user(sdk))
    }

    pub(crate) fn item_key(&self, id: &str, wrapped: Option<&str>) -> Result<Zeroizing<Vec<u8>>> {
        self.scope(id)?.item_key(wrapped)
    }
}

#[derive(Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct EncryptedKeys {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    account_keys: Option<Value>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    private_key: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    profile: Option<Profile>,
}

#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Profile {
    subject: String,
    providers: BTreeMap<String, Option<String>>,
    organizations: BTreeMap<String, OrganizationKey>,
}

#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case", deny_unknown_fields)]
enum OrganizationKey {
    Organization {
        key: Option<String>,
    },
    Provider {
        provider_id: String,
        key: Option<String>,
    },
}

fn key(value: &Value) -> Result<Option<String>> {
    match value {
        Value::Null => Ok(None),
        Value::String(value) if value.len() <= MAX_KEY => Ok(Some(value.clone())),
        _ => anyhow::bail!("Invalid encrypted organization account key metadata"),
    }
}

fn id(value: &Value) -> Result<String> {
    let id = property(value, "Id")
        .as_str()
        .context("Missing key owner UUID")?;
    let _: bitwarden_core::OrganizationId = id.parse().context("Invalid key owner UUID")?;
    Ok(id.into())
}

fn rows<'a>(profile: &'a Value, name: &str) -> Result<&'a [Value]> {
    match property(profile, name) {
        Value::Null => Ok(&[]),
        Value::Array(rows) => Ok(rows),
        _ => anyhow::bail!("Invalid Sync key metadata list"),
    }
}

impl EncryptedKeys {
    pub(crate) fn forget_organization(&mut self, id: &str) {
        if let Some(profile) = self.profile.as_mut() {
            profile.organizations.remove(id);
        }
    }
    pub(crate) fn subject(&self) -> Option<&str> {
        self.profile
            .as_ref()
            .map(|profile| profile.subject.as_str())
    }
    /// The account's public key, derived from the private key that `encoded` unlocks.
    pub(crate) fn public_key(&self, encoded: &[u8]) -> Result<bitwarden_crypto::PublicKey> {
        let sdk = self.unlocked(encoded)?;
        let context = sdk.internal.get_key_store().context();
        Ok(context.get_public_key(PrivateKeySlotId::UserPrivateKey)?)
    }

    fn unlocked(&self, encoded: &[u8]) -> Result<Client> {
        ensure!(
            encoded.len() <= MAX_KEY,
            "Account key exceeds its size limit"
        );
        let state = match &self.account_keys {
            Some(keys) => crate::v2_crypto::account_state(keys)?,
            None => WrappedAccountCryptographicState::V1 {
                private_key: EncString::parse_strict(
                    self.private_key
                        .as_deref()
                        .context("Missing account private-key metadata")?,
                )?,
            },
        };
        let key = SymmetricCryptoKey::try_from(&BitwardenLegacyKeyBytes::from(encoded))?;
        let sdk = Client::new(None);
        sdk.internal
            .initialize_user_crypto_decrypted_key(key, state, &None)?;
        Ok(sdk)
    }

    fn convert(&self, encoded: &[u8], profile: &Profile) -> Result<ConvertedKeys> {
        let sdk = self.unlocked(encoded)?;
        let mut converted = Vec::with_capacity(profile.organizations.len());
        {
            let mut context = sdk.internal.get_key_store().context_mut();
            let public = context.get_public_key(PrivateKeySlotId::UserPrivateKey)?;
            let mut providers = BTreeMap::new();
            for (id, wrapped) in &profile.providers {
                let wrapped = wrapped
                    .as_deref()
                    .context("Missing provider-key wrapper")?
                    .parse::<UnsignedSharedKey>()?;
                providers.insert(
                    id,
                    wrapped.decapsulate(PrivateKeySlotId::UserPrivateKey, &mut context)?,
                );
            }
            for (id, organization) in &profile.organizations {
                let wrapped = match organization {
                    OrganizationKey::Organization { key } => key.clone(),
                    OrganizationKey::Provider { provider_id, key } => {
                        let provider = providers
                            .get(provider_id)
                            .context("Missing provider key for organization")?;
                        let wrapped = EncString::parse_strict(
                            key.as_deref()
                                .context("Missing provider organization-key wrapper")?,
                        )?;
                        let organization = context.unwrap_symmetric_key(*provider, &wrapped)?;
                        Some(
                            UnsignedSharedKey::encapsulate(organization, &public, &context)?
                                .to_string(),
                        )
                    }
                };
                converted.push((id.parse::<OrganizationId>()?, wrapped));
            }
        }
        Ok(ConvertedKeys {
            sdk,
            keys: converted,
        })
    }

    pub(crate) fn from_token(token: &Value) -> Result<Option<Self>> {
        Self::default().update_account(token)?.into_optional()
    }

    fn update_account(mut self, value: &Value) -> Result<Self> {
        let account = property(value, "AccountKeys");
        if !account.is_null() {
            ensure!(
                account.is_object(),
                "Invalid encrypted account key metadata"
            );
            ensure!(
                serde_json::to_vec(account)?.len() <= MAX_KEY * 4,
                "Encrypted account key metadata exceeds its size limit"
            );
            self.account_keys = Some(account.clone());
        }
        if let Some(private_key) = key(property(value, "PrivateKey"))? {
            self.private_key = Some(private_key);
        }
        Ok(self)
    }

    pub(crate) fn sync(previous: Option<&Self>, profile: &Value) -> Result<Option<Self>> {
        let mut next = previous
            .cloned()
            .unwrap_or_default()
            .update_account(profile)?;
        let providers = rows(profile, "Providers")?;
        let organizations = rows(profile, "Organizations")?;
        let provider_organizations = rows(profile, "ProviderOrganizations")?;
        let Some(subject) = property(profile, "Id").as_str() else {
            ensure!(
                next.profile.is_none()
                    && providers.is_empty()
                    && organizations.is_empty()
                    && provider_organizations.is_empty(),
                "Sync key metadata is missing its account identity"
            );
            return next.into_optional();
        };
        let _: bitwarden_core::UserId = subject
            .parse()
            .context("Invalid key metadata account UUID")?;
        ensure!(
            next.profile
                .as_ref()
                .is_none_or(|old| old.subject == subject),
            "Sync key metadata account changed"
        );
        let mut state = Profile {
            subject: subject.into(),
            providers: BTreeMap::new(),
            organizations: BTreeMap::new(),
        };
        for provider in providers {
            state
                .providers
                .insert(id(provider)?, key(property(provider, "Key"))?);
        }
        for organization in organizations {
            state.organizations.insert(
                id(organization)?,
                OrganizationKey::Organization {
                    key: key(property(organization, "Key"))?,
                },
            );
        }
        // Source provider membership replaces direct membership for the same organization.
        for organization in provider_organizations {
            let provider_id = property(organization, "ProviderId")
                .as_str()
                .context("Missing organization provider UUID")?;
            let _: bitwarden_core::OrganizationId = provider_id
                .parse()
                .context("Invalid organization provider UUID")?;
            state.organizations.insert(
                id(organization)?,
                OrganizationKey::Provider {
                    provider_id: provider_id.into(),
                    key: key(property(organization, "Key"))?,
                },
            );
        }
        next.profile = Some(state);
        next.into_optional()
    }

    fn into_optional(self) -> Result<Option<Self>> {
        self.validate(None)?;
        Ok(
            (self.account_keys.is_some() || self.private_key.is_some() || self.profile.is_some())
                .then_some(self),
        )
    }

    pub(crate) fn validate(&self, subject: Option<&str>) -> Result<()> {
        ensure!(
            serde_json::to_vec(self)?.len() <= MAX_METADATA,
            "Encrypted organization metadata exceeds its size limit"
        );
        if let Some(account) = &self.account_keys {
            ensure!(
                account.is_object() && serde_json::to_vec(account)?.len() <= MAX_KEY * 4,
                "Invalid encrypted account key metadata"
            );
        }
        ensure!(
            self.private_key
                .as_ref()
                .is_none_or(|key| key.len() <= MAX_KEY),
            "Encrypted account private key exceeds its size limit"
        );
        if let Some(profile) = &self.profile {
            let _: bitwarden_core::UserId = profile
                .subject
                .parse()
                .context("Invalid cached key metadata account UUID")?;
            ensure!(
                subject.is_none_or(|subject| subject == profile.subject),
                "Cached organization metadata account changed"
            );
            for (id, key) in &profile.providers {
                let _: bitwarden_core::OrganizationId =
                    id.parse().context("Invalid cached provider UUID")?;
                ensure!(
                    key.as_ref().is_none_or(|key| key.len() <= MAX_KEY),
                    "Encrypted provider key exceeds its size limit"
                );
            }
            for (id, organization) in &profile.organizations {
                let _: bitwarden_core::OrganizationId =
                    id.parse().context("Invalid cached organization UUID")?;
                let key = match organization {
                    OrganizationKey::Organization { key } => key,
                    OrganizationKey::Provider { provider_id, key } => {
                        let _: bitwarden_core::OrganizationId = provider_id
                            .parse()
                            .context("Invalid cached organization provider UUID")?;
                        key
                    }
                };
                ensure!(
                    key.as_ref().is_none_or(|key| key.len() <= MAX_KEY),
                    "Encrypted organization key exceeds its size limit"
                );
            }
        }
        Ok(())
    }
}
