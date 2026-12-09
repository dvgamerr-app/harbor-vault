//! Verified V2 account cryptography and the source versioned vault-item blob codec.
mod schema;

use crate::{vault::Kind, vault_transfer::Json};
use anyhow::{Context, Result, ensure};
use base64::{Engine, engine::general_purpose::STANDARD};
use bitwarden_core::{
    Client,
    key_management::{
        BLOB_SECURITY_VERSION, SymmetricKeySlotId,
        account_cryptographic_state::WrappedAccountCryptographicState,
    },
};
use bitwarden_crypto::{
    BitwardenLegacyKeyBytes, EncString, SymmetricCryptoKey, SymmetricKeyAlgorithm,
    generate_versioned_sealable,
    safe::{DataEnvelope, DataEnvelopeNamespace, SealableData, SealableVersionedData},
};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::{fmt, mem};
use zeroize::Zeroizing;

const MAX_KEY_FIELD: usize = 128 * 1024;
const MAX_BLOB: usize = 32 * 1024 * 1024;

fn text<'a>(value: &'a Value, name: &str) -> Result<&'a str> {
    let text = value[name]
        .as_str()
        .context("Invalid V2 account key metadata")?;
    ensure!(
        text.len() <= MAX_KEY_FIELD,
        "V2 key metadata exceeds its size limit"
    );
    Ok(text)
}

pub(crate) fn account_state(value: &Value) -> Result<WrappedAccountCryptographicState> {
    ensure!(value.is_object(), "Invalid account key metadata");
    let pair = &value["publicKeyEncryptionKeyPair"];
    STANDARD
        .decode(text(pair, "publicKey")?)
        .map_err(|_| anyhow::anyhow!("Invalid account public key encoding"))?;
    let private_key = EncString::parse_strict(text(pair, "wrappedPrivateKey")?)
        .map_err(|_| anyhow::anyhow!("Invalid wrapped account private key"))?;
    let signing = value
        .get("signatureKeyPair")
        .filter(|value| value.is_object());
    let state = value.get("securityState").filter(|value| value.is_object());
    match (signing, state) {
        (None, None) => {
            ensure!(
                !matches!(private_key, EncString::Cose_Encrypt0_B64 { .. }),
                "V2 private key requires signing and security metadata"
            );
            Ok(WrappedAccountCryptographicState::V1 { private_key })
        }
        (Some(signing), Some(state)) => {
            text(signing, "verifyingKey")?;
            let signing_key = EncString::parse_strict(text(signing, "wrappedSigningKey")?)
                .map_err(|_| anyhow::anyhow!("Invalid wrapped account signing key"))?;
            let signed_public_key = pair
                .get("signedPublicKey")
                .filter(|value| value.is_string())
                .map(|_| {
                    text(pair, "signedPublicKey")?
                        .parse()
                        .map_err(|_| anyhow::anyhow!("Invalid signed account public key"))
                })
                .transpose()?;
            let security_state = text(state, "securityState")?
                .parse()
                .map_err(|_| anyhow::anyhow!("Invalid signed account security state"))?;
            Ok(WrappedAccountCryptographicState::V2 {
                private_key,
                signed_public_key,
                signing_key,
                security_state,
            })
        }
        _ => anyhow::bail!("Account signing key and security state must be supplied together"),
    }
}

/// Owns only a verified V2 SDK key store; it never reads or writes application state.
pub struct Account {
    sdk: Client,
}

impl fmt::Debug for Account {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("V2Account")
            .field("security_version", &self.security_version())
            .finish_non_exhaustive()
    }
}

impl Account {
    pub(crate) fn scope(&self) -> Scope<'_> {
        Scope {
            sdk: &self.sdk,
            parent: SymmetricKeySlotId::User,
        }
    }

    pub(crate) fn item_key(&self, wrapped: Option<&str>) -> Result<Zeroizing<Vec<u8>>> {
        self.scope().item_key(wrapped)
    }
    pub(crate) fn wrap_item_key(&self, encoded: &[u8]) -> Result<String> {
        self.scope().wrap_item_key(encoded)
    }

    /// Verifies the source AccountKeys model and initializes cryptographic state in memory.
    ///
    /// # Errors
    /// Rejects invalid keys, inconsistent V2 metadata, invalid signatures or old security state.
    pub fn from_response(encoded_key: &[u8], response: &Value) -> Result<Self> {
        Self::from_state(encoded_key, account_state(response)?)
    }

    fn from_state(encoded_key: &[u8], state: WrappedAccountCryptographicState) -> Result<Self> {
        ensure!(
            encoded_key.len() <= MAX_KEY_FIELD,
            "Account key exceeds its size limit"
        );
        let key = SymmetricCryptoKey::try_from(&BitwardenLegacyKeyBytes::from(encoded_key))
            .map_err(|_| anyhow::anyhow!("Invalid V2 account key"))?;
        ensure!(
            matches!(key, SymmetricCryptoKey::XAes256GcmKey(_)),
            "V2 account requires an XAES key"
        );
        ensure!(
            matches!(state, WrappedAccountCryptographicState::V2 { .. }),
            "V2 account requires signed key metadata"
        );
        let sdk = Client::new(None);
        sdk.internal
            .initialize_user_crypto_decrypted_key(key, state, &None)
            .map_err(|_| {
                anyhow::anyhow!("Account key or signed cryptographic state could not be verified")
            })?;
        ensure!(
            sdk.internal.get_security_version() >= BLOB_SECURITY_VERSION,
            "Account security state does not enable vault blobs"
        );
        Ok(Self { sdk })
    }

    /// Returns the verified signed version, never the unsigned response's claimed version.
    pub fn security_version(&self) -> u64 {
        self.sdk.internal.get_security_version()
    }

    /// Opens an authenticated vault blob under this verified user's wrapping key.
    ///
    /// # Errors
    /// Rejects malformed keys, namespaces, versions, ciphertext and content.
    pub fn open_blob(&self, wrapped_item_key: Option<&str>, data: &str) -> Result<Blob> {
        self.scope().open_blob(wrapped_item_key, data)
    }

    /// Seals content under this verified user's wrapping key with a fresh CEK.
    ///
    /// # Errors
    /// Returns an error for malformed keys, content or cryptographic failures.
    pub fn seal_blob(&self, blob: &Blob, wrapped_item_key: Option<&str>) -> Result<SealedBlob> {
        self.scope().seal_blob(blob, wrapped_item_key)
    }
}

pub(crate) struct Scope<'a> {
    sdk: &'a Client,
    parent: SymmetricKeySlotId,
}

impl<'a> Scope<'a> {
    pub(crate) fn user(sdk: &'a Client) -> Self {
        Self {
            sdk,
            parent: SymmetricKeySlotId::User,
        }
    }

    pub(crate) fn organization(sdk: &'a Client, id: &str) -> Result<Self> {
        let id = id
            .parse::<bitwarden_core::OrganizationId>()
            .context("Invalid item organization UUID")?;
        let parent = SymmetricKeySlotId::Organization(id);
        ensure!(
            sdk.internal
                .get_key_store()
                .context()
                .has_symmetric_key(parent),
            "No key for this item organization"
        );
        Ok(Self { sdk, parent })
    }

    pub(crate) fn validate_owner(&self, organization: &Value) -> Result<()> {
        let matches = match (self.parent, organization) {
            (SymmetricKeySlotId::User, Value::Null) => true,
            (SymmetricKeySlotId::Organization(expected), Value::String(actual)) => {
                actual.parse::<bitwarden_core::OrganizationId>().ok() == Some(expected)
            }
            _ => false,
        };
        ensure!(
            matches,
            "Cipher ownership does not match its wrapping-key scope"
        );
        Ok(())
    }

    pub(crate) fn key_id(&self) -> Result<String> {
        self.sdk
            .internal
            .get_key_store()
            .context()
            .get_symmetric_key_id(self.parent)
            .map(|id| id.to_string())
            .context("Wrapping key has no identifier")
    }

    #[expect(
        deprecated,
        reason = "The installed SDK exposes encoded item keys only through this export API; the existing field projection requires encoded keys"
    )]
    pub(crate) fn item_key(&self, wrapped: Option<&str>) -> Result<Zeroizing<Vec<u8>>> {
        let mut context = self.sdk.internal.get_key_store().context_mut();
        let slot = match wrapped {
            Some(value) => context.unwrap_symmetric_key(self.parent, &parse_item_key(value)?)?,
            None => self.parent,
        };
        Ok(Zeroizing::new(
            context
                .dangerous_get_symmetric_key(slot)?
                .to_encoded()
                .as_ref()
                .to_vec(),
        ))
    }

    pub(crate) fn wrap_item_key(&self, encoded: &[u8]) -> Result<String> {
        let key = SymmetricCryptoKey::try_from(&BitwardenLegacyKeyBytes::from(encoded))?;
        let mut context = self.sdk.internal.get_key_store().context_mut();
        let slot = context.add_local_symmetric_key(key);
        Ok(context.wrap_symmetric_key(self.parent, slot)?.to_string())
    }

    /// Opens a source vault blob under this parent and optional per-item wrapping key.
    /// View/reprompt/organization authorization and attachment projection belong to the caller.
    ///
    /// # Errors
    /// Rejects invalid keys, namespaces, versions, ciphertext or content without a legacy fallback.
    pub(crate) fn open_blob(&self, wrapped_item_key: Option<&str>, data: &str) -> Result<Blob> {
        ensure!(data.len() <= MAX_BLOB, "Vault blob exceeds its size limit");
        let sealed: Container =
            serde_json::from_str(data).map_err(|_| anyhow::anyhow!("Invalid sealed vault blob"))?;
        ensure!(
            sealed.format_version == 1,
            "Unsupported sealed vault blob format"
        );
        let mut context = self.sdk.internal.get_key_store().context_mut();
        let item_key = match wrapped_item_key {
            Some(key) => context
                .unwrap_symmetric_key(self.parent, &parse_item_key(key)?)
                .map_err(|_| anyhow::anyhow!("Cannot unwrap vault item key"))?,
            None => self.parent,
        };
        let Payload::Content(mut content) = sealed
            .envelope
            .unseal_with_wrapping_key(&item_key, &sealed.wrapped_cek, &mut context)
            .map_err(|_| anyhow::anyhow!("Cannot authenticate or decode vault blob"))?;
        Blob::from_content(mem::take(&mut content.0))
    }

    /// Seals content with a fresh CEK, reusing an existing item key only when supplied.
    /// Metadata, attachments and restricted-view checks belong to the caller's cipher layer.
    ///
    /// # Errors
    /// Returns an error for malformed keys, content or cryptographic failures.
    pub(crate) fn seal_blob(
        &self,
        blob: &Blob,
        wrapped_item_key: Option<&str>,
    ) -> Result<SealedBlob> {
        let mut context = self.sdk.internal.get_key_store().context_mut();
        let item_key = match wrapped_item_key {
            Some(key) => context
                .unwrap_symmetric_key(self.parent, &parse_item_key(key)?)
                .map_err(|_| anyhow::anyhow!("Cannot unwrap vault item key"))?,
            None => context.make_symmetric_key(SymmetricKeyAlgorithm::Aes256CbcHmac),
        };
        let (envelope, wrapped_cek) = DataEnvelope::seal_with_wrapping_key(
            Payload::from(Content(blob.content().clone())),
            &item_key,
            &mut context,
        )
        .map_err(|_| anyhow::anyhow!("Cannot seal vault blob"))?;
        let data = serde_json::to_string(&Container {
            format_version: 1,
            wrapped_cek,
            envelope,
        })
        .context("Cannot encode sealed vault blob")?;
        ensure!(
            data.len() <= MAX_BLOB,
            "Sealed vault blob exceeds its size limit"
        );
        let key = context
            .wrap_symmetric_key(self.parent, item_key)
            .map_err(|_| anyhow::anyhow!("Cannot wrap vault item key"))?
            .to_string();
        Ok(SealedBlob { key, data })
    }
}

fn parse_item_key(key: &str) -> Result<EncString> {
    ensure!(
        key.len() <= MAX_KEY_FIELD,
        "Vault item key exceeds its size limit"
    );
    EncString::parse_strict(key).map_err(|_| anyhow::anyhow!("Invalid wrapped vault item key"))
}

/// Validated CipherBlobV1 content, retaining authenticated unknown fields for edit/reseal.
pub struct Blob {
    content: Json,
    kind: Kind,
}

impl fmt::Debug for Blob {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("VaultBlob")
            .field("kind", &self.kind)
            .finish_non_exhaustive()
    }
}

impl Blob {
    pub(crate) fn seal_for_send(&self, secret: &[u8]) -> Result<String> {
        let content = schema::shared_content(&self.content.0)?;
        let store =
            bitwarden_crypto::KeyStore::<bitwarden_core::key_management::KeySlotIds>::default();
        let mut context = store.context_mut();
        let key = context.derive_shareable_key(
            Zeroizing::new(
                secret
                    .try_into()
                    .context("Send key must contain 16 bytes")?,
            ),
            "send",
            Some("send"),
        )?;
        let (envelope, wrapped_cek) = DataEnvelope::seal_with_wrapping_key(
            Payload::from(Content(content)),
            &key,
            &mut context,
        )
        .context("Cannot seal shared vault content")?;
        let data = serde_json::to_string(&Container {
            format_version: 1,
            wrapped_cek,
            envelope,
        })?;
        ensure!(
            data.len() <= MAX_BLOB,
            "Shared vault blob exceeds its size limit"
        );
        Ok(data)
    }

    pub(crate) fn open_for_send(data: &str, secret: &[u8]) -> Result<Self> {
        ensure!(
            data.len() <= MAX_BLOB,
            "Shared vault blob exceeds its size limit"
        );
        let sealed: Container = serde_json::from_str(data).context("Invalid shared vault blob")?;
        ensure!(
            sealed.format_version == 1,
            "Unsupported shared vault blob format"
        );
        let store =
            bitwarden_crypto::KeyStore::<bitwarden_core::key_management::KeySlotIds>::default();
        let mut context = store.context_mut();
        let key = context.derive_shareable_key(
            Zeroizing::new(
                secret
                    .try_into()
                    .context("Send key must contain 16 bytes")?,
            ),
            "send",
            Some("send"),
        )?;
        let Payload::Content(mut content) = sealed
            .envelope
            .unseal_with_wrapping_key(&key, &sealed.wrapped_cek, &mut context)
            .context("Cannot authenticate shared vault content")?;
        Self::from_content(mem::take(&mut content.0))
    }

    /// Validates source blob content without discarding unknown fields.
    ///
    /// # Errors
    /// Rejects unsupported types, malformed fields/dates or overlong content without echoing plaintext.
    pub fn from_content(content: Value) -> Result<Self> {
        let content = Json(content);
        ensure!(
            Zeroizing::new(serde_json::to_vec(&content.0)?).len() <= MAX_BLOB,
            "Vault blob content exceeds its size limit"
        );
        let kind = schema::validate(&content.0)?;
        Ok(Self { content, kind })
    }
    /// Returns secret plaintext; callers must apply their view and reprompt policy first.
    pub fn content(&self) -> &Value {
        &self.content.0
    }
    pub(crate) fn legacy_content(&self) -> Result<Value> {
        schema::legacy_content(&self.content.0)
    }
    /// Returns the authenticated kind, independently from unsigned cipher metadata.
    pub fn kind(&self) -> Kind {
        self.kind
    }
}

/// Source Cipher.key/data ciphertext output; metadata remains caller-owned.
pub struct SealedBlob {
    pub key: String,
    pub data: String,
}

impl fmt::Debug for SealedBlob {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("SealedVaultBlob")
            .field("bytes", &self.data.len())
            .finish_non_exhaustive()
    }
}

#[derive(Serialize, Deserialize)]
struct Container {
    format_version: u8,
    wrapped_cek: EncString,
    envelope: DataEnvelope,
}
#[derive(Serialize, Deserialize, PartialEq)]
#[serde(transparent)]
struct Content(Value);
impl fmt::Debug for Content {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("VaultContent { secrets: <redacted> }")
    }
}
impl Drop for Content {
    fn drop(&mut self) {
        drop(Json(mem::take(&mut self.0)));
    }
}
impl SealableData for Content {}
generate_versioned_sealable!(Payload, DataEnvelopeNamespace::VaultItem, [Content => "1"]);

/// Verifies account-key versions and signed V2 metadata before native session initialization.
pub(crate) fn login_account(encoded_key: &[u8], token: &Value) -> Result<Option<Account>> {
    let keys = crate::password_prelogin::property(token, "AccountKeys");
    if keys.is_null() {
        ensure!(
            encoded_key.len() == 64,
            "Modern account key metadata is required"
        );
        return Ok(None);
    }
    match account_state(keys)? {
        WrappedAccountCryptographicState::V1 { .. } => {
            ensure!(
                encoded_key.len() == 64,
                "Account key and metadata versions do not match"
            );
            Ok(None)
        }
        state @ WrappedAccountCryptographicState::V2 { .. } => {
            Account::from_state(encoded_key, state).map(Some)
        }
    }
}

/// Checks an approved key against the existing account's encrypted private-key state.
pub(crate) fn approved_account(encoded_key: &[u8], token: &Value) -> Result<Option<Account>> {
    if let Some(account) = login_account(encoded_key, token)? {
        return Ok(Some(account));
    }
    let keys = crate::password_prelogin::property(token, "AccountKeys");
    let state = if keys.is_null() {
        WrappedAccountCryptographicState::V1 {
            private_key: EncString::parse_strict(
                crate::password_prelogin::property(token, "PrivateKey")
                    .as_str()
                    .filter(|value| value.len() <= MAX_KEY_FIELD)
                    .context("Missing account private-key verification data")?,
            )?,
        }
    } else {
        account_state(keys)?
    };
    let key = SymmetricCryptoKey::try_from(&BitwardenLegacyKeyBytes::from(encoded_key))?;
    Client::new(None)
        .internal
        .initialize_user_crypto_decrypted_key(key, state, &None)
        .map_err(|_| anyhow::anyhow!("Approved key does not match the account private key"))?;
    Ok(None)
}
