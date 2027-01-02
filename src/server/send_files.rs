//! Source File Send slot, authenticated upload and owned-slot rollback.
use super::{Method, Session, Value, sends::canonical_id};
use crate::{
    password_prelogin::property,
    send,
    send_crypto::Key,
    vault_transfer::{TransferControl, UploadProgress},
};
use anyhow::{Context, Result, ensure};
use reqwest::{
    Url,
    blocking::{
        Body,
        multipart::{Form, Part},
    },
};
use std::{io::Read, sync::Arc, time::Duration};

/// Source plaintext cap for a new File Send.
pub const MAX_FILE_BYTES: usize = 500 * 1024 * 1024;

pub(super) fn validate_length(length: usize) -> Result<()> {
    ensure!(length <= MAX_FILE_BYTES, "File Send exceeds 500 MiB");
    Ok(())
}

fn upload_url(value: &Value) -> Result<Url> {
    let url = Url::parse(value.as_str().context("Missing Send upload URL")?)
        .map_err(|_| anyhow::anyhow!("Invalid Send upload URL"))?;
    ensure!(
        url.scheme() == "https"
            && url.host_str().is_some()
            && url.username().is_empty()
            && url.password().is_none()
            && url.fragment().is_none(),
        "Send upload URLs require HTTPS without credentials or fragments"
    );
    Ok(url)
}

struct UploadReader {
    bytes: Arc<Vec<u8>>,
    offset: usize,
    progress: UploadProgress,
}
impl UploadReader {
    fn new(bytes: Arc<Vec<u8>>, control: &TransferControl) -> Self {
        let progress = control.upload_progress_handle();
        progress.set(0);
        Self {
            bytes,
            offset: 0,
            progress,
        }
    }
}
impl Read for UploadReader {
    fn read(&mut self, output: &mut [u8]) -> std::io::Result<usize> {
        let count = output.len().min(self.bytes.len() - self.offset);
        output[..count].copy_from_slice(&self.bytes[self.offset..self.offset + count]);
        self.offset += count;
        self.progress
            .set(((self.offset as u64 * 100) / self.bytes.len().max(1) as u64) as u8);
        Ok(count)
    }
}

impl Session {
    fn uncertain_file_send(&mut self, error: anyhow::Error) -> send::Mutation {
        self.invalidate_sends();
        let mut notice = format!(
            "The server accepted a File Send slot, but its response could not be verified: {error:#}. Sync to inspect the result before retrying."
        );
        if let Err(error) = self.persist_cache() {
            notice.push_str(&format!(" Account cache update failed: {error:#}"));
        }
        send::Mutation {
            id: None,
            notice: Some(notice),
        }
    }

    fn rollback_file_send(&mut self, id: &str, error: anyhow::Error) -> anyhow::Error {
        match self.delete_send_target(id, &TransferControl::default()) {
            Ok(result) => match result.notice {
                None => error.context("The incomplete File Send was removed"),
                Some(notice) => {
                    error.context(format!("The incomplete File Send was removed. {notice}"))
                }
            },
            Err(cleanup) => {
                let queued = (|| -> Result<()> {
                    self.send_inventory
                        .as_mut()
                        .context("Send inventory disappeared")?
                        .enqueue_deletion(self.subject.as_deref(), id)?;
                    self.persist_cache()
                })();
                match queued {
                    Ok(()) => error.context(format!("File Send rollback failed and is queued for retry: {cleanup:#}")),
                    Err(queue) => error.context(format!("File Send rollback failed: {cleanup:#}. Its retry queue could not be saved: {queue:#}")),
                }
            }
        }
    }

    fn put_send_blob(
        &self,
        url: Url,
        bytes: Arc<Vec<u8>>,
        control: &TransferControl,
    ) -> Result<()> {
        let mut request = self
            .client
            .put(url.clone())
            .header("x-ms-blob-type", "BlockBlob")
            .header("content-type", "application/octet-stream");
        if let Some((_, version)) = url.query_pairs().find(|(name, _)| name == "sv") {
            request = request.header("x-ms-version", version.as_ref());
        }
        let length = bytes.len() as u64;
        let reply = request
            .body(Body::sized(UploadReader::new(bytes, control), length))
            .timeout(Duration::from_secs(300))
            .send()
            .map_err(|error| anyhow::anyhow!(error.without_url()))
            .context("Send blob upload failed")?;
        ensure!(
            reply.status().is_success(),
            "Send blob upload returned HTTP {}",
            reply.status()
        );
        Ok(())
    }

    fn upload_send_file(
        &mut self,
        id: &str,
        file_id: &str,
        encrypted_name: &str,
        slot: &Value,
        bytes: Vec<u8>,
        control: &TransferControl,
    ) -> Result<()> {
        ensure!(property(slot, "Url").is_string(), "Missing Send upload URL");
        let bytes = Arc::new(bytes);
        match property(slot, "FileUploadType").as_u64() {
            Some(0) => {
                self.refresh_access()?;
                let length = bytes.len() as u64;
                let part = Part::reader_with_length(UploadReader::new(bytes, control), length)
                    .file_name(encrypted_name.to_owned())
                    .mime_str("application/octet-stream")?;
                let reply = self
                    .client
                    .post(format!("{}/sends/{id}/file/{file_id}", self.endpoints.api))
                    .bearer_auth(self.access.as_str())
                    .multipart(Form::new().part("data", part))
                    .timeout(Duration::from_secs(300))
                    .send()
                    .map_err(|error| anyhow::anyhow!(error.without_url()))
                    .context("Direct Send upload failed")?;
                ensure!(
                    reply.status().is_success(),
                    "Direct Send upload returned HTTP {}",
                    reply.status()
                );
                Ok(())
            }
            Some(1) => {
                let url = upload_url(property(slot, "Url"))?;
                // shortcut: pinned SDK uses one blob PUT; adopt block staging when upstream does.
                if self.put_send_blob(url, bytes.clone(), control).is_err() {
                    let renewed =
                        self.request(Method::GET, &format!("/sends/{id}/file/{file_id}"), None)?;
                    self.put_send_blob(upload_url(property(&renewed, "Url"))?, bytes, control)?;
                }
                Ok(())
            }
            _ => anyhow::bail!("Unsupported File Send upload transport"),
        }
    }

    /// Encrypts, creates and uploads a File Send, rolling back owned incomplete slots.
    ///
    /// # Errors
    /// Rejects invalid policy/Premium, files over 500 MiB, cancellation, failed uploads and cleanup.
    /// Accepted-but-unreadable slot/final responses return notices and must not be retried implicitly.
    pub fn create_file_send(
        &mut self,
        draft: &send::Draft,
        auth: &send::Authentication,
        plain: &[u8],
        control: &TransferControl,
    ) -> Result<send::Mutation> {
        control.check()?;
        ensure!(
            !control.is_committed(),
            "Start a new File Send operation before retrying"
        );
        self.require_send_inventory(None)?;
        let send::Content::File(file) = &draft.content else {
            anyhow::bail!("File Send creation requires file metadata");
        };
        ensure!(
            file.id.is_none(),
            "File Send creation cannot reuse an existing file ID"
        );
        validate_length(plain.len())?;
        let policy = self.send_policy_options()?;
        let access = crate::send_validation::authentication(auth, &policy)?;
        crate::send_validation::draft(
            draft,
            access,
            &policy,
            self.premium,
            chrono::Utc::now(),
            None,
        )?;
        let key = Key::generate();
        let mut prepared = key.prepare(&self.key, draft, send::AuthEdit::Set(auth), Some(plain))?;
        self.refresh_access()?;
        control.check()?;
        let reply = self.authorized(|session| session.client
            .post(format!("{}/sends/file/v2", session.endpoints.api))
            .json(prepared.request()))
            .map_err(|error| anyhow::anyhow!(error.without_url()))
            .context("File Send slot request failed; the server may have accepted it. Sync before retrying");
        let reply = match reply {
            Ok(reply) if reply.status() == reqwest::StatusCode::BAD_REQUEST => {
                control.cancel();
                return Err(super::sends::refused_send(reply));
            }
            reply => reply,
        };
        let sent = (|| {
            let reply = reply?;
            if !reply.status().is_success() {
                return super::response(reply)
                    .and_then(|_| anyhow::bail!("File Send slot was not accepted"));
            }
            Ok(super::response(reply))
        })();
        let slot = match sent {
            Ok(Ok(slot)) => slot,
            Ok(Err(error)) => {
                control.cancel();
                return Ok(self.uncertain_file_send(error));
            }
            Err(error) => {
                control.cancel();
                self.invalidate_sends();
                if let Err(cache) = self.persist_cache() {
                    return Err(error).context(format!(
                        "Cannot save the incomplete File Send inventory: {cache:#}"
                    ));
                }
                return Err(error);
            }
        };
        let raw = property(&slot, "SendResponse");
        // Verify ownership before accepting a rollback target from a damaged slot response.
        let owned_id = (|| {
            let id = canonical_id(
                property(raw, "Id")
                    .as_str()
                    .context("Missing File Send UUID")?,
            )?;
            ensure!(
                self.require_send_inventory(Some(&id)).is_err(),
                "Server returned an existing Send UUID"
            );
            let returned = Key::unwrap(
                property(raw, "Key")
                    .as_str()
                    .context("Missing File Send key")?,
                &self.key,
            )?;
            ensure!(
                returned.url_key() == key.url_key(),
                "Server returned a different File Send key"
            );
            Ok(id)
        })();
        let id = match owned_id {
            Ok(id) => id,
            Err(error) => {
                control.cancel();
                return Ok(self.uncertain_file_send(error));
            }
        };
        let uploaded = (|| {
            let view = crate::send_inventory::Inventory::decrypt(raw, &self.key)?;
            let send::Content::File(returned) = &view.draft.content else {
                anyhow::bail!("Server returned a different Send content type");
            };
            let file_id = returned
                .id
                .as_deref()
                .context("Missing File Send file ID")?;
            super::validate_identifier(file_id)?;
            ensure!(
                returned.name == file.name,
                "Server returned a different File Send filename"
            );
            let encrypted_name = property(property(raw, "File"), "FileName")
                .as_str()
                .context("Missing encrypted Send filename")?;
            self.send_inventory
                .as_mut()
                .context("Send inventory disappeared")?
                .upsert(self.subject.as_deref(), &self.key, raw.clone())?;
            self.persist_cache()?;
            self.upload_send_file(
                &id,
                file_id,
                encrypted_name,
                &slot,
                prepared.take_encrypted_file()?,
                control,
            )?;
            control.begin_commit()?;
            Ok(())
        })();
        if let Err(error) = uploaded {
            control.cancel();
            return Err(self.rollback_file_send(&id, error));
        }
        Ok(self.accepted_send(Some(&id), Ok(raw.clone())))
    }
}
