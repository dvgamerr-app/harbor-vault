use super::*;
use crate::vault_transfer::TransferControl;
use bitwarden_crypto::EncString;

// The source attachment form permits 500 MiB of plaintext; authenticated AES adds at most 65 bytes.
pub const MAX_FILE_BYTES: usize = 500 * 1024 * 1024;
const MAX_ENCRYPTED_BYTES: usize = MAX_FILE_BYTES + 65;
const MAX_SINGLE_BLOB_BYTES: usize = 256 * 1024 * 1024;

/// Decrypted attachment metadata for an accessible full server item.
#[derive(Clone, Debug)]
pub struct Attachment {
    pub id: String,
    pub file_name: String,
    pub size_name: String,
    pub needs_upgrade: bool,
    pub has_decryption_error: bool,
}

fn file_url(value: &Value) -> Result<Url> {
    let url = Url::parse(value.as_str().context("Missing attachment file URL")?)
        .map_err(|_| anyhow::anyhow!("Invalid attachment file URL"))?;
    ensure!(
        url.scheme() == "https"
            && url.host_str().is_some()
            && url.username().is_empty()
            && url.password().is_none()
            && url.fragment().is_none(),
        "Attachment file URLs must use HTTPS without embedded credentials or fragments"
    );
    Ok(url)
}

fn wrap_file_key(file_key: &[u8], item_key: &[u8]) -> Result<String> {
    use bitwarden_crypto::{BitwardenLegacyKeyBytes, SymmetricCryptoKey};
    let sdk = bitwarden_core::Client::new(None);
    let mut context = sdk.internal.get_key_store().context_mut();
    let parent = context.add_local_symmetric_key(SymmetricCryptoKey::try_from(
        &BitwardenLegacyKeyBytes::from(item_key),
    )?);
    let file = context.add_local_symmetric_key(SymmetricCryptoKey::try_from(
        &BitwardenLegacyKeyBytes::from(file_key),
    )?);
    Ok(context.wrap_symmetric_key(parent, file)?.to_string())
}

struct UploadReader {
    bytes: std::io::Cursor<Vec<u8>>,
    progress: crate::vault_transfer::UploadProgress,
}
impl UploadReader {
    fn new(bytes: Vec<u8>, control: &TransferControl) -> Self {
        let progress = control.upload_progress_handle();
        progress.set(0);
        Self {
            bytes: std::io::Cursor::new(bytes),
            progress,
        }
    }
}
impl Read for UploadReader {
    fn read(&mut self, buffer: &mut [u8]) -> std::io::Result<usize> {
        let count = self.bytes.read(buffer)?;
        let total = self.bytes.get_ref().len() as u64;
        self.progress
            .set((self.bytes.position().saturating_mul(100) / total.max(1)) as u8);
        Ok(count)
    }
}

impl Session {
    /// Encrypts a new attachment, uploads it once and reconciles the result through Sync.
    /// # Errors
    /// Reports current-access, duplicate-name, slot/upload/cleanup and unconfirmed-result failures.
    pub fn upload_attachment(
        &mut self,
        id: &str,
        name: &str,
        plain: &[u8],
        control: &TransferControl,
    ) -> Result<()> {
        control.check()?;
        self.attachment_upload_access(id)?;
        ensure!(!name.is_empty(), "Attachment file name is unavailable");
        ensure!(plain.len() <= MAX_FILE_BYTES, "Attachment exceeds 500 MiB");
        let rows = self.attachments(id)?;
        ensure!(
            !rows
                .iter()
                .any(|row| !row.has_decryption_error && row.file_name == name),
            "An attachment with this file name already exists"
        );
        let raw = self.raw.get(id).context("Item no longer exists")?.clone();
        let revision = chrono::DateTime::parse_from_rfc3339(required(&raw, "revisionDate")?)?
            .to_utc()
            .to_rfc3339_opts(chrono::SecondsFormat::Millis, true);
        let key = self.item_key(&raw)?;
        let mut file_key = Zeroizing::new(vec![0; 64]);
        OsRng.fill_bytes(&mut file_key);
        let bytes = EncString::parse_strict(&encrypt(plain, &file_key)?)?.to_buffer()?;
        let request = json!({"adminRequest":false,"key":wrap_file_key(&file_key,&key)?,"fileName":encrypt(name.as_bytes(),&key)?,"fileSize":bytes.len(),"lastKnownRevisionDate":revision});
        control.check()?;
        control.begin_commit()?;
        let mut created_id = None;
        let mut inaccessible = false;
        let operation = (|| -> Result<()> {
            let slot = self.request(
                Method::POST,
                &format!("/ciphers/{id}/attachment/v2"),
                Some(&request),
            )?;
            let returned = if slot["cipherResponse"].is_object() {
                &slot["cipherResponse"]
            } else {
                &slot["cipherMiniResponse"]
            };
            inaccessible = !returned.is_object()
                || returned["id"] != id
                || returned["organizationId"] != raw["organizationId"]
                || returned["type"] != raw["type"]
                || !returned["partialData"].is_null();
            let new_id = required(&slot, "attachmentId")?;
            validate_identifier(new_id)?;
            ensure!(
                !rows.iter().any(|row| row.id == new_id),
                "Server returned an existing attachment ID; no existing file was deleted. Sync before retrying"
            );
            created_id = Some(new_id.to_owned());
            let uploaded = (|| -> Result<()> {
                ensure!(
                    !inaccessible,
                    "Server returned an unconfirmed or inaccessible attachment item"
                );
                ensure!(
                    returned["attachments"].as_array().is_some_and(|rows| rows
                        .iter()
                        .filter(|row| row["id"] == new_id)
                        .count()
                        == 1
                        && rows.iter().any(|row| row["id"] == new_id
                            && row["key"] == request["key"]
                            && row["fileName"] == request["fileName"])),
                    "Server did not confirm the new attachment metadata"
                );
                ensure!(
                    slot["url"].is_string(),
                    "Server did not return an attachment upload URL"
                );
                self.upload_fixed_attachment(
                    id,
                    new_id,
                    &slot,
                    bytes,
                    required(&request, "fileName")?,
                    control,
                )
            })();
            if let Err(error) = uploaded {
                return match self.request(Method::DELETE,&format!("/ciphers/{id}/attachment/{new_id}"),None) {
                    Ok(_) => Err(error.context("Attachment upload failed; cleanup requested for the new slot. Review synced state before retrying")),
                    Err(cleanup)=>Err(anyhow::anyhow!("Attachment upload failed: {error:#}; new-slot cleanup failed: {cleanup:#}. Sync before retrying")),
                };
            }
            Ok(())
        })();
        let eviction = if inaccessible {
            self.evict_attachment_item(id)
        } else {
            Ok(())
        };
        let sync = self.sync();
        let final_eviction = if inaccessible {
            self.evict_attachment_item(id)
        } else {
            Ok(())
        };
        eviction.context("Cannot persist removal of inaccessible upload item")?;
        final_eviction.context("Cannot persist removal of inaccessible upload item after Sync")?;
        if let Err(error) = operation {
            return match sync {
                Ok(()) => Err(error),
                Err(sync) => Err(anyhow::anyhow!(
                    "Attachment upload failed: {error:#}; Sync failed: {sync:#}. Review before retrying"
                )),
            };
        }
        sync.context("Attachment uploaded but Sync failed; Sync before retrying")?;
        let current = self
            .raw
            .get(id)
            .context("Attachment uploaded but item access changed")?;
        ensure!(
            self.item_access(id) != ItemAccess::Denied
                && current["organizationId"] == raw["organizationId"]
                && current["attachments"]
                    .as_array()
                    .is_some_and(|rows| rows
                        .iter()
                        .any(|row| row["id"].as_str() == created_id.as_deref()
                            && row["key"] == request["key"]
                            && row["fileName"] == request["fileName"])),
            "Attachment upload was not confirmed after Sync; review before retrying"
        );
        let current_key = self.item_key(current)?;
        ensure!(
            decrypt(required(&request, "key")?, &current_key)?.as_slice() == file_key.as_slice(),
            "Uploaded attachment key was not confirmed after Sync"
        );
        Ok(())
    }

    /// Checks current item proof, edit permission and the owning vault's file storage.
    /// # Errors
    /// Reports unavailable item access, Premium/storage requirements or stale cached facts.
    pub fn attachment_upload_access(&self, id: &str) -> Result<()> {
        validate_identifier(id)?;
        ensure!(
            self.item_access(id) == ItemAccess::Allowed,
            "Verify this item before uploading attachments"
        );
        let raw = self.raw.get(id).context("Item no longer exists")?;
        ensure!(
            raw["edit"].as_bool() == Some(true),
            "This item does not permit attachment uploads"
        );
        match &raw["organizationId"] {
            Value::Null => ensure!(
                self.premium,
                "Premium is required to upload attachments to your personal vault"
            ),
            Value::String(org) => self
                .organization_directory
                .as_ref()
                .context("Sync to check organization attachment storage before uploading")?
                .require_attachment_storage(org)?,
            _ => anyhow::bail!("Invalid item organization"),
        }
        Ok(())
    }

    /// Whether the current ordinary-vault item permits deleting this attachment.
    pub fn can_delete_attachment(&self, id: &str, attachment_id: &str) -> bool {
        if self.item_access(id) != ItemAccess::Allowed
            || validate_identifier(id).is_err()
            || validate_identifier(attachment_id).is_err()
        {
            return false;
        }
        let Some(raw) = self.raw.get(id) else {
            return false;
        };
        let Some(rows) = raw["attachments"].as_array() else {
            return false;
        };
        let mut ids = std::collections::BTreeSet::new();
        raw["edit"].as_bool() == Some(true)
            && raw["permissions"]["delete"].as_bool() == Some(true)
            && rows.iter().all(|row| {
                row["id"]
                    .as_str()
                    .is_some_and(|id| validate_identifier(id).is_ok() && ids.insert(id))
            })
            && ids.contains(attachment_id)
    }

    fn evict_attachment_item(&mut self, id: &str) -> Result<()> {
        self.raw.remove(id);
        self.data.items.retain(|item| item.id != id);
        self.clear_item_verification();
        self.persist_cache()
    }

    /// Deletes one attachment once and reconciles the server result through Sync.
    /// # Errors
    /// Reports stale permissions, cancellation, HTTP failure and unconfirmed changes.
    pub fn delete_attachment(
        &mut self,
        id: &str,
        attachment_id: &str,
        control: &TransferControl,
    ) -> Result<()> {
        control.check()?;
        ensure!(
            self.can_delete_attachment(id, attachment_id),
            "Attachment or delete permission changed; reopen the item"
        );
        let original = self.raw.get(id).context("Item no longer exists")?;
        let organization = original["organizationId"].clone();
        let item_type = original["type"].clone();
        control.begin_commit()?;
        let operation = self.request(
            Method::DELETE,
            &format!("/ciphers/{id}/attachment/{attachment_id}"),
            None,
        );
        let invalid = operation.as_ref().is_ok_and(|response| {
            let cipher = &response["cipher"];
            !cipher.is_object()
                || cipher["id"] != id
                || cipher["organizationId"] != organization
                || !item_type.is_number()
                || cipher["type"] != item_type
                || !cipher["partialData"].is_null()
                || !(cipher["attachments"].is_null()
                    || cipher["attachments"].as_array().is_some_and(|rows| {
                        rows.iter().all(|row| {
                            row["id"].as_str().is_some_and(|file| {
                                file != attachment_id && validate_identifier(file).is_ok()
                            })
                        })
                    }))
        });
        // A lost-access response must not leave the previous full item available after stale Sync.
        let eviction = if invalid {
            self.evict_attachment_item(id)
        } else {
            Ok(())
        };
        let sync = self.sync();
        let final_eviction = if invalid {
            self.evict_attachment_item(id)
        } else {
            Ok(())
        };
        eviction.context("Cannot persist removal of stale attachment item")?;
        final_eviction.context("Cannot persist removal of stale attachment item after Sync")?;
        if let Err(error) = operation {
            return match sync {
                Ok(()) => Err(error
                    .context("Attachment deletion failed; review synced state before retrying")),
                Err(sync) => Err(anyhow::anyhow!(
                    "Attachment deletion failed: {error:#}; Sync failed: {sync:#}. Sync before retrying"
                )),
            };
        }
        if invalid {
            return match sync {
                Ok(()) => Err(anyhow::anyhow!(
                    "Attachment deletion returned an unconfirmed or inaccessible item; previous item data was removed. Sync before retrying"
                )),
                Err(sync) => Err(anyhow::anyhow!(
                    "Attachment deletion returned an unconfirmed item; previous item data was removed. Sync failed: {sync:#}"
                )),
            };
        }
        sync.context("Attachment changed on the server but Sync failed; Sync before retrying")?;
        let current = self
            .raw
            .get(id)
            .context("Attachment deletion completed but item access changed")?;
        ensure!(
            self.item_access(id) != ItemAccess::Denied
                && (current["attachments"].is_null()
                    || current["attachments"]
                        .as_array()
                        .is_some_and(|rows| !rows.iter().any(|row| row["id"] == attachment_id))),
            "Attachment deletion was not confirmed after Sync; review before retrying"
        );
        Ok(())
    }

    fn attachment_url(&mut self, id: &str, attachment_id: &str, cached: &Value) -> Result<Url> {
        self.refresh_access()?;
        let metadata = self
            .client
            .get(format!(
                "{}/ciphers/{id}/attachment/{attachment_id}",
                self.endpoints.api
            ))
            .bearer_auth(self.access.as_str())
            .send()
            .context("Cannot get attachment download information")?;
        if metadata.status() == reqwest::StatusCode::NOT_FOUND {
            file_url(cached)
        } else {
            file_url(&response(metadata)?["url"])
        }
    }

    /// Downloads and authenticates a keyed attachment for the currently verified item.
    ///
    /// # Errors
    /// Rejects stale access, old encryption, invalid keys/URLs, cancellation and corrupt files.
    pub fn attachment_bytes(
        &mut self,
        id: &str,
        attachment_id: &str,
        control: &TransferControl,
    ) -> Result<Zeroizing<Vec<u8>>> {
        control.check()?;
        validate_identifier(id)?;
        validate_identifier(attachment_id)?;
        ensure!(
            self.permits_sensitive_access(id),
            "Verify this item and its attachment access first"
        );
        let rows = self.attachments(id)?;
        let selected = rows
            .iter()
            .find(|row| row.id == attachment_id)
            .context("Attachment no longer exists")?;
        ensure!(
            !selected.has_decryption_error,
            "Cannot decrypt attachment metadata"
        );
        ensure!(
            !selected.needs_upgrade,
            "Fix this attachment's encryption before downloading"
        );
        ensure!(
            !selected.file_name.is_empty(),
            "Attachment file name is unavailable"
        );
        let raw = self.raw.get(id).context("Item no longer exists")?;
        let row = raw["attachments"]
            .as_array()
            .context("Invalid attachment list")?
            .iter()
            .find(|row| row["id"] == attachment_id)
            .context("Attachment no longer exists")?;
        let item_key = self.item_key(raw)?;
        let key =
            decrypt(required(row, "key")?, &item_key).context("Cannot decrypt attachment key")?;
        let cached = row["url"].clone();
        let url = self.attachment_url(id, attachment_id, &cached)?;
        let encrypted = self.download_attachment(url, control)?;
        let encoded =
            EncString::from_buffer(&encrypted).context("Invalid attachment ciphertext")?;
        let plain =
            decrypt(&encoded.to_string(), &key).context("Attachment authentication failed")?;
        ensure!(plain.len() <= MAX_FILE_BYTES, "Attachment exceeds 500 MiB");
        control.check()?;
        Ok(plain)
    }

    /// Lists attachment metadata after current item authorization.
    ///
    /// # Errors
    /// Rejects missing, restricted or unverified items and malformed encrypted metadata.
    pub fn attachments(&self, id: &str) -> Result<Vec<Attachment>> {
        ensure!(
            self.item_access(id) == ItemAccess::Allowed,
            "Verify this item and its attachment access first"
        );
        let raw = self.raw.get(id).context("Item no longer exists")?;
        if raw["attachments"].is_null() {
            return Ok(Vec::new());
        }
        let key = self.item_key(raw)?;
        let mut ids = std::collections::BTreeSet::new();
        raw["attachments"]
            .as_array()
            .context("Invalid attachment list")?
            .iter()
            .map(|row| {
                let id = row["id"].as_str().context("Missing attachment ID")?;
                validate_identifier(id)?;
                ensure!(ids.insert(id), "Duplicate attachment ID");
                let name = (|| -> Result<String> {
                    if !row["key"].is_null() {
                        let bytes = decrypt(required(row, "key")?, &key)?;
                        bitwarden_crypto::SymmetricCryptoKey::try_from(
                            &bitwarden_crypto::BitwardenLegacyKeyBytes::from(bytes.as_slice()),
                        )?;
                    }
                    field(row, "fileName", &key)
                })();
                let has_decryption_error = name.is_err();
                Ok(Attachment {
                    id: id.to_owned(),
                    file_name: name.unwrap_or_else(|_| "Could not decrypt attachment".into()),
                    size_name: row["sizeName"].as_str().unwrap_or_default().to_owned(),
                    needs_upgrade: row["key"].is_null(),
                    has_decryption_error,
                })
            })
            .collect()
    }

    fn download_attachment(
        &self,
        url: Url,
        control: &TransferControl,
    ) -> Result<Zeroizing<Vec<u8>>> {
        control.check()?;
        let mut response = self
            .client
            .get(url)
            .timeout(Duration::from_secs(300))
            .send()
            .map_err(|_| anyhow::anyhow!("Attachment download failed"))?;
        ensure!(
            response.status() == reqwest::StatusCode::OK,
            "Attachment download returned {}",
            response.status()
        );
        ensure!(
            response
                .content_length()
                .is_none_or(|length| length <= MAX_ENCRYPTED_BYTES as u64),
            "Attachment exceeds 500 MiB"
        );
        let mut output = Zeroizing::new(Vec::new());
        let mut chunk = [0u8; 64 * 1024];
        loop {
            control.check()?;
            let count = response
                .read(&mut chunk)
                .map_err(|_| anyhow::anyhow!("Attachment download interrupted"))?;
            if count == 0 {
                break;
            }
            ensure!(
                output
                    .len()
                    .checked_add(count)
                    .is_some_and(|length| length <= MAX_ENCRYPTED_BYTES),
                "Attachment exceeds 500 MiB"
            );
            output.extend_from_slice(&chunk[..count]);
        }
        control.check()?;
        Ok(output)
    }

    fn upload_fixed_attachment(
        &mut self,
        id: &str,
        new_id: &str,
        slot: &Value,
        bytes: Vec<u8>,
        file_name: &str,
        control: &TransferControl,
    ) -> Result<()> {
        let response = match slot["fileUploadType"].as_u64() {
            Some(0) => {
                self.refresh_access()?;
                let length = bytes.len() as u64;
                let part = reqwest::blocking::multipart::Part::reader_with_length(
                    UploadReader::new(bytes, control),
                    length,
                )
                .file_name(file_name.to_owned())
                .mime_str("application/octet-stream")?;
                self.client
                    .post(format!(
                        "{}/ciphers/{id}/attachment/{new_id}",
                        self.endpoints.api
                    ))
                    .bearer_auth(self.access.as_str())
                    .multipart(reqwest::blocking::multipart::Form::new().part("data", part))
                    .timeout(Duration::from_secs(300))
                    .send()
            }
            Some(1) => {
                let url = file_url(&slot["url"])?;
                return self.upload_azure_attachment(id, new_id, url, bytes, control);
            }
            _ => anyhow::bail!("Unsupported attachment upload transport"),
        }
        .map_err(|_| anyhow::anyhow!("Attachment upload failed"))?;
        ensure!(
            response.status().is_success(),
            "Attachment upload returned {}",
            response.status()
        );
        Ok(())
    }

    fn renew_attachment_upload_url(
        &mut self,
        id: &str,
        attachment_id: &str,
        url: Url,
    ) -> Result<Url> {
        let expired = url
            .query_pairs()
            .find(|(name, _)| name == "se")
            .and_then(|(_, value)| chrono::DateTime::parse_from_rfc3339(&value).ok())
            .is_some_and(|expiry| expiry < chrono::Utc::now() + chrono::Duration::seconds(1));
        if !expired {
            return Ok(url);
        }
        let response = self.request(
            Method::GET,
            &format!("/ciphers/{id}/attachment/{attachment_id}/renew"),
            None,
        )?;
        ensure!(
            response["attachmentId"].is_null() || response["attachmentId"] == attachment_id,
            "Server renewed a different attachment upload"
        );
        file_url(&response["url"])
    }

    fn upload_azure_attachment(
        &mut self,
        id: &str,
        attachment_id: &str,
        mut url: Url,
        bytes: Vec<u8>,
        control: &TransferControl,
    ) -> Result<()> {
        let block = bytes.len() > MAX_SINGLE_BLOB_BYTES;
        if block {
            url = self.renew_attachment_upload_url(id, attachment_id, url)?;
        }
        let version = url
            .query_pairs()
            .find(|(name, _)| name == "sv")
            .map(|(_, value)| value.into_owned())
            .context("Missing Azure storage version")?;
        let block_id = STANDARD.encode("000000000000000000000000000000000000000000000000");
        let original = url.clone();
        if block {
            url.query_pairs_mut()
                .append_pair("comp", "block")
                .append_pair("blockid", &block_id);
        }
        let mut request = self
            .client
            .put(url)
            .header(
                "x-ms-date",
                chrono::Utc::now()
                    .format("%a, %d %b %Y %H:%M:%S GMT")
                    .to_string(),
            )
            .header("x-ms-version", &version);
        if !block {
            request = request.header("x-ms-blob-type", "BlockBlob");
        }
        let length = bytes.len() as u64;
        let response = request
            .body(reqwest::blocking::Body::sized(
                UploadReader::new(bytes, control),
                length,
            ))
            .timeout(Duration::from_secs(300))
            .send()
            .map_err(|_| anyhow::anyhow!("Azure attachment upload failed"))?;
        ensure!(
            response.status() == reqwest::StatusCode::CREATED,
            "Azure attachment upload returned {}",
            response.status()
        );
        if block {
            let mut url = self.renew_attachment_upload_url(id, attachment_id, original)?;
            let version = url
                .query_pairs()
                .find(|(name, _)| name == "sv")
                .map(|(_, value)| value.into_owned())
                .context("Missing renewed Azure storage version")?;
            url.query_pairs_mut().append_pair("comp", "blocklist");
            let xml = format!(
                "<?xml version=\"1.0\" encoding=\"utf-8\"?><BlockList><Latest>{block_id}</Latest></BlockList>"
            );
            let response = self
                .client
                .put(url)
                .header(
                    "x-ms-date",
                    chrono::Utc::now()
                        .format("%a, %d %b %Y %H:%M:%S GMT")
                        .to_string(),
                )
                .header("x-ms-version", version)
                .body(xml)
                .timeout(Duration::from_secs(300))
                .send()
                .map_err(|_| anyhow::anyhow!("Azure attachment block commit failed"))?;
            ensure!(
                response.status() == reqwest::StatusCode::CREATED,
                "Azure attachment block commit returned {}",
                response.status()
            );
        }
        Ok(())
    }

    /// Repairs one legacy attachment without deleting its old file before successful upload.
    ///
    /// # Errors
    /// Reports authorization, file authentication, transport, cleanup and unconfirmed Sync failures.
    pub fn upgrade_attachment(
        &mut self,
        id: &str,
        attachment_id: &str,
        control: &TransferControl,
    ) -> Result<()> {
        self.upgrade_attachment_scoped(id, attachment_id, control, None)
    }

    pub(super) fn upgrade_migration_attachment(
        &mut self,
        id: &str,
        attachment_id: &str,
        control: &TransferControl,
        migration: &crate::creation::MigrationInfo,
    ) -> Result<()> {
        self.require_current_migration(migration)?;
        ensure!(
            self.raw
                .get(id)
                .is_some_and(|raw| raw["organizationId"].is_null()),
            "Only personal attachments can be upgraded during ownership transfer"
        );
        self.upgrade_attachment_scoped(id, attachment_id, control, Some(migration))
    }

    fn upgrade_attachment_scoped(
        &mut self,
        id: &str,
        attachment_id: &str,
        control: &TransferControl,
        migration: Option<&crate::creation::MigrationInfo>,
    ) -> Result<()> {
        control.check()?;
        validate_identifier(id)?;
        validate_identifier(attachment_id)?;
        ensure!(
            self.permits_sensitive_access(id),
            "Verify this item and its attachment access first"
        );
        let rows = self.attachments(id)?;
        let selected = rows
            .iter()
            .find(|row| row.id == attachment_id)
            .context("Attachment no longer exists")?;
        ensure!(
            !selected.has_decryption_error,
            "Cannot decrypt attachment metadata"
        );
        ensure!(
            selected.needs_upgrade,
            "This attachment already has its own key"
        );
        let raw = self.raw.get(id).context("Item no longer exists")?.clone();
        ensure!(
            migration.is_some() || (raw["deletedDate"].is_null() && !archived(&raw)),
            "Restore and unarchive this item before fixing attachments"
        );
        let old = raw["attachments"]
            .as_array()
            .context("Invalid attachment list")?
            .iter()
            .find(|row| row["id"] == attachment_id)
            .context("Attachment no longer exists")?;
        let revision = required(&raw, "revisionDate")?;
        chrono::DateTime::parse_from_rfc3339(revision).context("Invalid item revision date")?;
        let key = self.item_key(&raw)?;
        let mut parent = raw.clone();
        parent["key"] = Value::Null;
        let parent_key = self.item_key(&parent)?;
        let url = self.attachment_url(id, attachment_id, &old["url"])?;
        let encrypted = self.download_attachment(url, control)?;
        let encoded =
            EncString::from_buffer(&encrypted).context("Invalid legacy attachment ciphertext")?;
        let plaintext = decrypt(&encoded.to_string(), &parent_key)
            .context("Legacy attachment authentication failed")?;
        ensure!(
            plaintext.len() <= MAX_FILE_BYTES,
            "Attachment exceeds 500 MiB"
        );
        let mut file_key = Zeroizing::new(vec![0; 64]);
        OsRng.fill_bytes(&mut file_key);
        let new_file = EncString::parse_strict(&encrypt(&plaintext, &file_key)?)?.to_buffer()?;
        drop(plaintext);
        let request = json!({"adminRequest":false,"key":wrap_file_key(&file_key,&key)?,"fileName":encrypt(selected.file_name.as_bytes(),&key)?,"fileSize":new_file.len(),"lastKnownRevisionDate":revision});
        control.check()?;
        if migration.is_none() || !control.is_committed() {
            control.begin_commit()?;
        }
        let mut new_id = None;
        let operation = (|| -> Result<()> {
            let slot = self.request(
                Method::POST,
                &format!("/ciphers/{id}/attachment/v2"),
                Some(&request),
            )?;
            let created = required(&slot, "attachmentId")?;
            validate_identifier(created)?;
            ensure!(
                !rows.iter().any(|row| row.id == created),
                "Server returned an existing attachment ID; Sync before retrying"
            );
            new_id = Some(created.to_owned());
            let upload = (|| -> Result<()> {
                let returned = if slot["cipherResponse"].is_object() {
                    &slot["cipherResponse"]
                } else {
                    &slot["cipherMiniResponse"]
                };
                ensure!(
                    returned["id"] == id
                        && returned["organizationId"] == raw["organizationId"]
                        && returned["partialData"].is_null()
                        && returned["attachments"]
                            .as_array()
                            .is_some_and(|rows| rows.iter().any(|row| row["id"] == created
                                && row["key"] == request["key"]
                                && row["fileName"] == request["fileName"])),
                    "Server did not confirm the new attachment metadata; the original file will be retained"
                );
                self.upload_fixed_attachment(id, created, &slot, new_file, "data", control)
            })();
            if let Err(error) = upload {
                return match self.request(Method::DELETE, &format!("/ciphers/{id}/attachment/{created}"), None) {
                    Ok(_) => Err(error.context("Upload failed; cleanup requested for the new slot. The original attachment was not deleted")),
                    Err(cleanup) => Err(anyhow::anyhow!("Upload failed: {error:#}; new-slot cleanup failed: {cleanup:#}. The old attachment was retained; Sync before retrying")),
                };
            }
            let deleted = self.request(
                Method::DELETE,
                &format!("/ciphers/{id}/attachment/{attachment_id}"),
                None,
            )?;
            ensure!(
                deleted["cipher"].is_object(),
                "Attachment deletion returned no cipher; Sync before retrying"
            );
            Ok(())
        })();
        let sync = self.sync();
        if let Err(error) = operation {
            return match sync {
                Ok(()) => Err(error),
                Err(sync) => Err(anyhow::anyhow!(
                    "Attachment repair failed: {error:#}; Sync failed: {sync:#}. Sync before retrying"
                )),
            };
        }
        sync.context("Attachment changed on the server but Sync failed; Sync before retrying")?;
        let current = self
            .raw
            .get(id)
            .context("Attachment repair completed but item access changed")?;
        let current_rows = current["attachments"]
            .as_array()
            .context("Attachment repair was not confirmed after Sync")?;
        ensure!(
            !current_rows.iter().any(|row| row["id"] == attachment_id)
                && current_rows
                    .iter()
                    .any(|row| row["id"].as_str() == new_id.as_deref()
                        && row["key"] == request["key"]
                        && row["fileName"] == request["fileName"]),
            "Attachment repair was not confirmed after Sync; review before retrying"
        );
        Ok(())
    }
}
