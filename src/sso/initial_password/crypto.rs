//! Source setup request cryptography; generation is exclusive to empty JIT accounts.
use crate::{registration, vault_transfer::Json};
use anyhow::{Context, Result, ensure};
use bitwarden_api_identity::models::{
    MasterPasswordAuthenticationDataRequestModel, MasterPasswordUnlockDataRequestModel,
};
use bitwarden_core::key_management::{
    MasterPasswordAuthenticationData, MasterPasswordUnlockData,
    account_cryptographic_state::WrappedAccountCryptographicState,
};
use bitwarden_crypto::{
    BitwardenLegacyKeyBytes, Kdf, MasterKey, PublicKey, SpkiPublicKeyBytes, SymmetricCryptoKey,
    UnsignedSharedKey,
};
use serde_json::{Value, json};
use std::num::NonZeroU32;
use zeroize::Zeroizing;

pub(super) struct Keys {
    pub body: Json,
    pub recovery: Option<Json>,
    pub user: Zeroizing<Vec<u8>>,
    pub unlock: Json,
    pub new_private: Option<String>,
}

pub(super) fn recovery_request(user: &[u8], public: &str, hash: &Value) -> Result<Json> {
    let sdk = bitwarden_core::Client::new(None);
    let mut context = sdk.internal.get_key_store().context_mut();
    let key = SymmetricCryptoKey::try_from(&BitwardenLegacyKeyBytes::from(user))?;
    let slot = context.add_local_symmetric_key(key);
    let public = bitwarden_encoding::B64::try_from(public.to_owned())?;
    let public = PublicKey::from_der(&SpkiPublicKeyBytes::from(&public))?;
    let reset = UnsignedSharedKey::encapsulate(slot, &public, &context)?;
    Ok(Json(
        json!({"resetPasswordKey":reset.to_string(),"masterPasswordHash":hash}),
    ))
}
pub(super) struct Request<'a> {
    pub api: &'a str,
    pub password: &'a str,
    pub salt: &'a str,
    pub hint: &'a str,
    pub identifier: &'a str,
    pub kind: super::InitialPasswordKind,
    pub existing: Option<&'a [u8]>,
    pub settings: &'a Value,
    pub org_public: Option<&'a str>,
    pub recovery: bool,
}
pub(super) fn make(request: Request<'_>) -> Result<Keys> {
    let Request {
        api,
        password,
        salt,
        hint,
        identifier,
        kind,
        existing,
        settings,
        org_public,
        recovery,
    } = request;
    ensure!(
        kind != super::InitialPasswordKind::Untrusted,
        "An untrusted account cannot create replacement keys"
    );
    let sdk = bitwarden_core::Client::new(Some(bitwarden_core::ClientSettings {
        api_url: api.into(),
        ..Default::default()
    }));
    let mut context = sdk.internal.get_key_store().context_mut();
    let (slot, account, kdf) = if kind == super::InitialPasswordKind::Jit {
        ensure!(
            existing.is_none(),
            "A new JIT account cannot replace an existing user key"
        );
        let (slot, state) = WrappedAccountCryptographicState::make(&mut context)
            .map_err(|_| anyhow::anyhow!("Cannot generate JIT account keys"))?;
        (slot, Some(state), registration::registration_kdf(api)?)
    } else {
        let key = SymmetricCryptoKey::try_from(&BitwardenLegacyKeyBytes::from(
            existing.context("Unlock the existing account on a trusted device first")?,
        ))?;
        let number = |name| -> Result<NonZeroU32> {
            settings[name]
                .as_u64()
                .and_then(|value| u32::try_from(value).ok())
                .and_then(NonZeroU32::new)
                .context("Invalid existing account KDF")
        };
        crate::server::validate_kdf(settings)?;
        let kdf = match settings["kdf"].as_u64() {
            Some(0) => Kdf::PBKDF2 {
                iterations: number("kdfIterations")?,
            },
            Some(1) => Kdf::Argon2id {
                iterations: number("kdfIterations")?,
                memory: number("kdfMemory")?,
                parallelism: number("kdfParallelism")?,
            },
            _ => anyhow::bail!("Unsupported account KDF"),
        };
        (context.add_local_symmetric_key(key), None, kdf)
    };
    let authentication = MasterPasswordAuthenticationData::derive(password, &kdf, salt)?;
    let unlock_data = MasterPasswordUnlockData::derive(password, &kdf, salt, slot, &context)?;
    let authentication = Json(serde_json::to_value(
        MasterPasswordAuthenticationDataRequestModel::from(&authentication),
    )?);
    let mut unlock =
        serde_json::to_value(MasterPasswordUnlockDataRequestModel::from(&unlock_data))?;
    let auth_hash = Json(authentication.0["masterPasswordAuthenticationHash"].clone());
    let wrapped = unlock["masterKeyWrappedUserKey"].clone();
    let recovery_request = if recovery || kind == super::InitialPasswordKind::Jit {
        let public = bitwarden_encoding::B64::try_from(
            org_public
                .context("Missing authenticated organization public key")?
                .to_owned(),
        )?;
        let public = PublicKey::from_der(&SpkiPublicKeyBytes::from(&public))?;
        let key = UnsignedSharedKey::encapsulate(slot, &public, &context)?;
        recovery.then(|| {
            Json(json!({"resetPasswordKey":key.to_string(),"masterPasswordHash":auth_hash.0}))
        })
    } else {
        None
    };
    let mut new_private = None;
    let body = match account {
        Some(state) => {
            if let WrappedAccountCryptographicState::V2 { private_key, .. } = &state {
                new_private = Some(private_key.to_string());
            }
            let keys = state
                .to_request_model(&slot, &mut context)
                .map_err(|_| anyhow::anyhow!("Cannot create JIT account key request"))?;
            Json(
                json!({"masterPasswordAuthentication":authentication.0,"masterPasswordUnlock":unlock,"accountKeys":keys,"masterPasswordHint":hint,"orgIdentifier":identifier}),
            )
        }
        None if kind == super::InitialPasswordKind::Offboarding => {
            unlock
                .as_object_mut()
                .context("Invalid unlock data")?
                .remove("containedKeyId");
            Json(
                json!({"authenticationData":authentication.0,"unlockData":unlock,"masterPasswordHint":hint}),
            )
        }
        None => {
            let mut body = json!({"masterPasswordHash":auth_hash.0,"key":wrapped,"masterPasswordHint":hint,"orgIdentifier":identifier,"keys":null,"kdf":settings["kdf"],"kdfIterations":settings["kdfIterations"]});
            if settings["kdf"].as_u64() == Some(1) {
                body["kdfMemory"] = settings["kdfMemory"].clone();
                body["kdfParallelism"] = settings["kdfParallelism"].clone();
            }
            Json(body)
        }
    };
    let user = MasterKey::derive(password, salt, &kdf)?
        .decrypt_user_key(unlock_data.master_key_wrapped_user_key)?;
    Ok(Keys {
        body,
        recovery: recovery_request,
        user: Zeroizing::new(user.to_encoded().as_ref().to_vec()),
        unlock: Json(unlock),
        new_private,
    })
}
