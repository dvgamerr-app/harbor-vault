//! Source V1/V2 new-account cryptography; plaintext connector material stays in memory.
use crate::{password_prelogin::property, server, vault_transfer::Json};
use anyhow::{Context, Result, ensure};
use base64::{Engine, engine::general_purpose::STANDARD};
use bitwarden_crypto::MasterKey;
use rand::RngCore;
use serde_json::{Value, json};
use zeroize::Zeroizing;

pub(crate) struct Keys {
    pub connector: Json,
    pub request: Json,
    pub user: Zeroizing<Vec<u8>>,
    pub wrapped: String,
    pub private: Option<String>,
    pub account_keys: Option<Value>,
}

pub(crate) fn is_new(token: &Value) -> bool {
    let options = property(token, "UserDecryptionOptions");
    property(options, "HasMasterPassword").as_bool() == Some(false)
        && property(options, "KeyConnectorOption").is_object()
        && property(token, "Key").is_null()
}

pub(crate) fn generate(
    token: &Value,
    settings: &Value,
    email: &str,
    organization: &str,
    v2: bool,
) -> Result<Keys> {
    ensure!(
        is_new(token),
        "Key Connector enrollment requires a new account"
    );
    for field in ["PrivateKey", "AccountKeys"] {
        ensure!(
            property(token, field).is_null(),
            "This account already has encryption keys"
        );
    }
    if v2 {
        let generated = bitwarden_core::Client::new(None)
            .crypto()
            .make_user_key_connector_registration()
            .context("Cannot generate Key Connector account keys")?;
        let connector: bitwarden_encoding::B64 = generated.key_connector_key.into();
        let wrapped = generated.key_connector_key_wrapped_user_key.to_string();
        let account_keys = serde_json::to_value(generated.account_keys_request)?;
        Ok(Keys {
            connector: Json(json!({"key":connector.to_string()})),
            request: Json(
                json!({"keyConnectorKeyWrappedUserKey":wrapped,"accountKeys":account_keys,"orgIdentifier":organization}),
            ),
            user: Zeroizing::new(generated.user_key.to_encoded().as_ref().to_vec()),
            wrapped,
            private: None,
            account_keys: Some(account_keys),
        })
    } else {
        let mut random = Zeroizing::new([0u8; 64]);
        rand::thread_rng().fill_bytes(random.as_mut());
        let password = Zeroizing::new(STANDARD.encode(random.as_ref()));
        let material = server::derive_unlock(&password, email, settings)?;
        let master = MasterKey::try_from(material.to_vec())?;
        let (user, wrapped) = master.make_user_key()?;
        let pair = user.make_key_pair()?;
        let wrapped = wrapped.to_string();
        let private = pair.private.to_string();
        let mut body = json!({"key":wrapped,"keys":{"publicKey":pair.public.to_string(),"encryptedPrivateKey":private},"orgIdentifier":organization,"kdf":settings["kdf"],"kdfIterations":settings["kdfIterations"]});
        if settings["kdf"].as_u64() == Some(1) {
            body["kdfMemory"] = settings["kdfMemory"].clone();
            body["kdfParallelism"] = settings["kdfParallelism"].clone();
        }
        Ok(Keys {
            connector: Json(json!({"key":master.to_base64().to_string()})),
            request: Json(body),
            user: Zeroizing::new(user.0.to_encoded().as_ref().to_vec()),
            wrapped,
            private: Some(private),
            account_keys: None,
        })
    }
}
