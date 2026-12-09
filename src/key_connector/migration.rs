//! Existing-account Key Connector metadata and wrapping; never rotates the user key.
use super::user_keys_at;
use crate::{password_prelogin::property, server, vault_transfer::Json};
use anyhow::{Context, Result, ensure};
use bitwarden_crypto::{BitwardenLegacyKeyBytes, KeyConnectorKey, SymmetricCryptoKey};
use reqwest::Url;
use serde_json::{Value, json};

#[derive(Clone, PartialEq, Eq)]
pub(crate) struct Organization {
    pub id: String,
    pub name: String,
    pub connector: String,
    pub upload: Url,
}

impl Organization {
    pub fn from_sync(sync: &Value) -> Result<Option<Self>> {
        let organizations = property(property(sync, "Profile"), "Organizations");
        if organizations.is_null() {
            return Ok(None);
        }
        for organization in organizations
            .as_array()
            .context("Invalid SSO organizations")?
        {
            if property(organization, "KeyConnectorEnabled").as_bool() != Some(true) {
                continue;
            }
            let role = property(organization, "Type")
                .as_u64()
                .context("Missing Key Connector organization role")?;
            let provider = property(organization, "IsProviderUser");
            ensure!(
                provider.is_null() || provider.is_boolean(),
                "Invalid organization provider status"
            );
            if role <= 1 || provider.as_bool() == Some(true) {
                continue;
            }
            ensure!(role <= 4, "Invalid Key Connector organization role");
            let id = property(organization, "Id")
                .as_str()
                .context("Missing Key Connector organization ID")?;
            server::validate_identifier(id)?;
            let name = property(organization, "Name")
                .as_str()
                .context("Missing Key Connector organization name")?;
            ensure!(
                !name.is_empty() && name.len() <= 4096 && !name.chars().any(char::is_control),
                "Invalid Key Connector organization name"
            );
            let connector = property(organization, "KeyConnectorUrl")
                .as_str()
                .context("Missing organization Key Connector URL")?;
            return Ok(Some(Self {
                id: id.into(),
                name: name.into(),
                connector: connector.into(),
                upload: user_keys_at(connector)?,
            }));
        }
        Ok(None)
    }
}

pub(crate) fn wrap(user: &[u8]) -> Result<(Json, String)> {
    let user = SymmetricCryptoKey::try_from(&BitwardenLegacyKeyBytes::from(user))
        .context("Invalid existing account key")?;
    let connector = KeyConnectorKey::make();
    let wrapped = connector.encrypt_user_key(&user)?.to_string();
    let encoded: bitwarden_encoding::B64 = connector.into();
    Ok((Json(json!({"key":encoded.to_string()})), wrapped))
}
