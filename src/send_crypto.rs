//! Source-compatible Send key derivation and authenticated content codecs, without IO.
use crate::{
    send::{self, Access, AuthEdit, Authentication, Content},
    vault_transfer::Json,
};
use anyhow::{Context, Result, ensure};
use base64::{
    Engine,
    engine::general_purpose::{STANDARD, URL_SAFE, URL_SAFE_NO_PAD},
};
use bitwarden_crypto::{
    BitwardenLegacyKeyBytes, EncString, KeyDecryptable, KeyEncryptable, OctetStreamBytes,
    SymmetricCryptoKey, derive_shareable_key,
};
use chrono::{DateTime, Utc};
use rand::{RngCore, rngs::OsRng};
use ring::pbkdf2;
use serde_json::{Value, json};
use std::{fmt, num::NonZeroU32};
use zeroize::Zeroizing;

/// A source Send's 16-byte URL secret, with redacted Debug output and zeroizing storage.
pub struct Key(Zeroizing<[u8; 16]>);
impl fmt::Debug for Key {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("SendKey { secret: <redacted> }")
    }
}

/// Encrypted request and optional encrypted file; account policy checks belong to the caller.
pub struct Prepared {
    request: Json,
    file: Option<Vec<u8>>,
}
impl Prepared {
    pub(crate) fn take_encrypted_file(&mut self) -> Result<Vec<u8>> {
        self.file.take().context("Missing encrypted Send file")
    }

    /// Borrows the wire request; it contains encrypted content and derived authentication proofs.
    pub fn request(&self) -> &Value {
        &self.request.0
    }
    /// Borrows ciphertext for a new file Send upload.
    pub fn encrypted_file(&self) -> Option<&[u8]> {
        self.file.as_deref()
    }
}

fn account_key(encoded: &[u8]) -> Result<SymmetricCryptoKey> {
    let key = SymmetricCryptoKey::try_from(&BitwardenLegacyKeyBytes::from(encoded))
        .context("Invalid Send account key")?;
    ensure!(
        matches!(
            key,
            SymmetricCryptoKey::Aes256CbcHmacKey(_) | SymmetricCryptoKey::XAes256GcmKey(_)
        ),
        "Unsupported Send account key"
    );
    Ok(key)
}
fn seal_text(value: &str, key: &SymmetricCryptoKey) -> Result<String> {
    let value: EncString = value.encrypt_with_key(key)?;
    Ok(value.to_string())
}
fn open_text(value: &Value, key: &SymmetricCryptoKey) -> Result<Zeroizing<String>> {
    let encoded = EncString::parse_strict(value.as_str().context("Missing Send encrypted field")?)?;
    let bytes: Vec<u8> = encoded.decrypt_with_key(key)?;
    let bytes = Zeroizing::new(bytes);
    Ok(Zeroizing::new(
        std::str::from_utf8(&bytes)
            .context("Invalid Send text encoding")?
            .to_owned(),
    ))
}
fn optional_text(value: &Value, key: &SymmetricCryptoKey) -> Result<Option<Zeroizing<String>>> {
    if value.is_null() {
        Ok(None)
    } else {
        open_text(value, key).map(Some)
    }
}
fn compact(mut value: Value) -> Value {
    if let Value::Object(fields) = &mut value {
        fields.retain(|_, v| !v.is_null());
    }
    value
}
fn access_number(access: Access) -> u8 {
    match access {
        Access::Email => 0,
        Access::Password => 1,
        Access::None => 2,
    }
}
fn access(value: &Value) -> Result<Access> {
    match value.as_u64() {
        Some(0) => Ok(Access::Email),
        Some(1) => Ok(Access::Password),
        Some(2) => Ok(Access::None),
        _ => anyhow::bail!("Unsupported Send authentication mode"),
    }
}
fn date(value: &Value) -> Result<DateTime<Utc>> {
    Ok(
        DateTime::parse_from_rfc3339(value.as_str().context("Missing Send timestamp")?)
            .context("Invalid Send timestamp")?
            .to_utc(),
    )
}
fn optional_date(value: &Value) -> Result<Option<DateTime<Utc>>> {
    if value.is_null() {
        Ok(None)
    } else {
        date(value).map(Some)
    }
}
fn count(value: &Value) -> Result<u32> {
    u32::try_from(value.as_u64().context("Invalid Send access count")?)
        .context("Send access count overflows")
}
fn optional_count(value: &Value) -> Result<Option<u32>> {
    if value.is_null() {
        Ok(None)
    } else {
        count(value).map(Some)
    }
}
fn flag(value: &Value) -> Result<bool> {
    if value.is_null() {
        Ok(false)
    } else {
        value.as_bool().context("Invalid Send flag")
    }
}
fn optional_string(value: &Value) -> Result<Option<String>> {
    if value.is_null() {
        Ok(None)
    } else {
        Ok(Some(
            value
                .as_str()
                .context("Invalid Send metadata string")?
                .to_owned(),
        ))
    }
}

impl Key {
    /// Generates a fresh key using the operating system's secure random source.
    pub fn generate() -> Self {
        let mut key = Zeroizing::new([0; 16]);
        OsRng.fill_bytes(key.as_mut());
        Self(key)
    }
    /// Reads a recipient URL key, validating its alphabet and exact secret length.
    ///
    /// # Errors
    /// Rejects malformed base64url or keys other than sixteen bytes.
    pub fn from_url(value: &str) -> Result<Self> {
        let bytes = Zeroizing::new(
            URL_SAFE_NO_PAD
                .decode(value)
                .or_else(|_| URL_SAFE.decode(value))
                .context("Invalid Send URL key")?,
        );
        Ok(Self(Zeroizing::new(
            bytes
                .as_slice()
                .try_into()
                .context("Send URL key must contain 16 bytes")?,
        )))
    }
    /// Returns the source URL-safe, unpadded key; callers must handle it as a secret.
    pub fn url_key(&self) -> Zeroizing<String> {
        Zeroizing::new(URL_SAFE_NO_PAD.encode(self.0.as_slice()))
    }
    fn content_key(&self) -> SymmetricCryptoKey {
        SymmetricCryptoKey::Aes256CbcHmacKey(derive_shareable_key(
            Zeroizing::new(*self.0),
            "send",
            Some("send"),
        ))
    }
    /// Unwraps an existing Send key with an already verified account key.
    ///
    /// # Errors
    /// Rejects unknown key formats, authentication failure and invalid secret length.
    pub fn unwrap(value: &str, encoded_account_key: &[u8]) -> Result<Self> {
        let wrapped = EncString::parse_strict(value)?;
        let bytes: Vec<u8> = wrapped.decrypt_with_key(&account_key(encoded_account_key)?)?;
        let bytes = Zeroizing::new(bytes);
        Ok(Self(Zeroizing::new(
            bytes
                .as_slice()
                .try_into()
                .context("Wrapped Send key must contain 16 bytes")?,
        )))
    }
    /// Encrypts create/edit fields under this key, including binary file content when supplied.
    /// Item content follows the Share UI's stripping rules before sealing.
    ///
    /// # Errors
    /// Rejects empty email-auth lists, API count overflow, mismatched file content and invalid item metadata.
    pub fn prepare(
        &self,
        encoded_account_key: &[u8],
        draft: &send::Draft,
        auth: AuthEdit<'_>,
        file_bytes: Option<&[u8]>,
    ) -> Result<Prepared> {
        ensure!(
            draft
                .max_access_count
                .is_none_or(|v| i32::try_from(v).is_ok()),
            "Send access quota exceeds the API limit"
        );
        let key = self.content_key();
        let wrapped: EncString = (&OctetStreamBytes::from(self.0.as_slice()))
            .encrypt_with_key(&account_key(encoded_account_key)?)?;
        let (mut auth_type, mut password, mut emails) = (Access::None, None, None);
        match auth {
            AuthEdit::Preserve(value) => auth_type = value,
            AuthEdit::Set(Authentication::None) => {}
            AuthEdit::Set(Authentication::Password(value)) => {
                auth_type = Access::Password;
                let mut proof = Zeroizing::new([0; 32]);
                pbkdf2::derive(
                    pbkdf2::PBKDF2_HMAC_SHA256,
                    NonZeroU32::new(100_000).expect("Send PBKDF2 iteration count is nonzero"),
                    self.0.as_slice(),
                    value.as_bytes(),
                    proof.as_mut(),
                );
                password = Some(STANDARD.encode(proof.as_slice()));
            }
            AuthEdit::Set(Authentication::Emails(value)) => {
                ensure!(
                    !value.is_empty(),
                    "Email authentication requires recipients"
                );
                auth_type = Access::Email;
                emails = Some(value.join(","));
            }
        }
        let mut request = compact(
            json!({"authType":access_number(auth_type),"name":seal_text(&draft.name,&key)?,"notes":draft.notes.as_ref().map(|v|seal_text(v,&key)).transpose()?,"key":wrapped.to_string(),"maxAccessCount":draft.max_access_count,"expirationDate":draft.expiration_date.map(|v|v.to_rfc3339()),"deletionDate":draft.deletion_date.to_rfc3339(),"password":password,"emails":emails,"disabled":draft.disabled,"hideEmail":draft.hide_email}),
        );
        let mut file = None;
        match &draft.content {
            Content::Text { text, hidden } => {
                ensure!(file_bytes.is_none(), "File bytes require a File Send");
                request["type"] = json!(0);
                request["text"] = compact(
                    json!({"text":text.as_ref().map(|v|seal_text(v,&key)).transpose()?,"hidden":hidden}),
                );
            }
            Content::File(value) => {
                request["type"] = json!(1);
                request["file"] = compact(
                    json!({"id":value.id,"fileName":seal_text(&value.name,&key)?,"size":value.size,"sizeName":value.size_name}),
                );
                if let Some(bytes) = file_bytes {
                    ensure!(
                        value.id.is_none(),
                        "Existing Send file contents are immutable"
                    );
                    let encrypted: EncString =
                        (&OctetStreamBytes::from(bytes)).encrypt_with_key(&key)?;
                    file = Some(encrypted.to_buffer()?);
                    request["fileLength"] =
                        json!(file.as_ref().context("Missing encrypted Send file")?.len());
                }
            }
            Content::Item(value) => {
                ensure!(file_bytes.is_none(), "File bytes require a File Send");
                request["type"] = json!(2);
                let metadata = &value.metadata;
                let _: bitwarden_core::OrganizationId = metadata
                    .item_id
                    .parse()
                    .context("Invalid shared item UUID")?;
                request["data"] = json!({"encryptionVersion":1,"data":value.blob.seal_for_send(self.0.as_slice())?,"metadata":compact(json!({"itemId":metadata.item_id,"folderName":metadata.folder_name.as_ref().map(|v|seal_text(v,&key)).transpose()?,"collectionNames":metadata.collection_names.as_ref().map(|values|values.iter().map(|v|seal_text(v,&key)).collect::<Result<Vec<_>>>()).transpose()?,"organizationName":metadata.organization_name,"creationDate":metadata.creation_date.map(|v|v.to_rfc3339()),"revisionDate":metadata.revision_date.map(|v|v.to_rfc3339())}))});
            }
        }
        Ok(Prepared {
            request: Json(request),
            file,
        })
    }
    /// Authenticates and decrypts an encrypted file Send payload.
    ///
    /// # Errors
    /// Rejects malformed buffers, wrong keys and corrupt ciphertext.
    pub fn decrypt_file(&self, bytes: &[u8]) -> Result<Zeroizing<Vec<u8>>> {
        let encrypted = EncString::from_buffer(bytes)?;
        Ok(Zeroizing::new(
            encrypted.decrypt_with_key(&self.content_key())?,
        ))
    }
}

/// Decrypts a server Send record without retaining its existing password proof.
///
/// # Errors
/// Rejects unsupported content/auth formats, corrupt fields and invalid metadata instead of granting content access.
pub fn decrypt(raw: &Value, encoded_account_key: &[u8]) -> Result<send::View> {
    let key = Key::unwrap(
        raw["key"].as_str().context("Missing wrapped Send key")?,
        encoded_account_key,
    )?;
    let content_key = key.content_key();
    let content = match raw["type"].as_u64() {
        Some(0) => {
            ensure!(raw["text"].is_object(), "Missing Send text");
            Content::Text {
                text: optional_text(&raw["text"]["text"], &content_key)?,
                hidden: flag(&raw["text"]["hidden"])?,
            }
        }
        Some(1) => {
            ensure!(raw["file"].is_object(), "Missing Send file metadata");
            let value = &raw["file"];
            Content::File(send::File {
                id: optional_string(&value["id"])?,
                name: open_text(&value["fileName"], &content_key)?,
                size: optional_string(&value["size"])?,
                size_name: optional_string(&value["sizeName"])?,
            })
        }
        Some(2) => {
            let data = &raw["data"];
            ensure!(
                data["encryptionVersion"].as_u64() == Some(1),
                "Unsupported Item Send encryption version"
            );
            let metadata = &data["metadata"];
            let item_id = metadata["itemId"]
                .as_str()
                .context("Missing shared item UUID")?
                .to_owned();
            let _: bitwarden_core::OrganizationId =
                item_id.parse().context("Invalid shared item UUID")?;
            let collection_names = if metadata["collectionNames"].is_null() {
                None
            } else {
                Some(
                    metadata["collectionNames"]
                        .as_array()
                        .context("Invalid Send collection metadata")?
                        .iter()
                        .map(|v| open_text(v, &content_key))
                        .collect::<Result<Vec<_>>>()?,
                )
            };
            Content::Item(Box::new(send::Item {
                blob: crate::v2_crypto::Blob::open_for_send(
                    data["data"].as_str().context("Missing Item Send blob")?,
                    key.0.as_slice(),
                )?,
                metadata: send::Metadata {
                    item_id,
                    folder_name: optional_text(&metadata["folderName"], &content_key)?,
                    collection_names,
                    organization_name: optional_string(&metadata["organizationName"])?,
                    creation_date: optional_date(&metadata["creationDate"])?,
                    revision_date: optional_date(&metadata["revisionDate"])?,
                },
            }))
        }
        _ => anyhow::bail!("Unsupported Send content type"),
    };
    ensure!(
        raw["password"].is_null() || raw["password"].is_string(),
        "Invalid Send password proof"
    );
    let has_password = !raw["password"].is_null();
    let authentication = if raw["authType"].is_null() {
        if has_password {
            Access::Password
        } else if !raw["emails"].is_null() {
            Access::Email
        } else {
            Access::None
        }
    } else {
        access(&raw["authType"])?
    };
    let emails = optional_string(&raw["emails"])?
        .unwrap_or_default()
        .split(',')
        .map(str::trim)
        .filter(|v| !v.is_empty())
        .map(str::to_owned)
        .collect();
    let draft = send::Draft {
        name: open_text(&raw["name"], &content_key)?,
        notes: optional_text(&raw["notes"], &content_key)?,
        content,
        max_access_count: optional_count(&raw["maxAccessCount"])?,
        disabled: flag(&raw["disabled"])?,
        hide_email: flag(&raw["hideEmail"])?,
        deletion_date: date(&raw["deletionDate"])?,
        expiration_date: optional_date(&raw["expirationDate"])?,
    };
    let id = optional_string(&raw["id"])?;
    if let Some(id) = &id {
        let _: bitwarden_core::OrganizationId = id.parse().context("Invalid Send UUID")?;
    }
    Ok(send::View {
        id,
        access_id: optional_string(&raw["accessId"])?,
        draft,
        key,
        access: authentication,
        has_password,
        emails,
        access_count: count(&raw["accessCount"])?,
        revision_date: date(&raw["revisionDate"])?,
    })
}
