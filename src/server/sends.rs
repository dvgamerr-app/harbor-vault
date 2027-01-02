use super::{Method, Session, Value};
use crate::{
    send::{self, Row, View},
    vault_transfer::TransferControl,
};
use anyhow::{Context, Result, ensure};

#[derive(Debug)]
struct AttemptedSendWrite;
impl std::fmt::Display for AttemptedSendWrite {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("The Send HTTP operation was attempted")
    }
}

pub(super) fn canonical_id(value: &str) -> Result<String> {
    Ok(value
        .parse::<bitwarden_core::UserId>()
        .context("Invalid Send UUID")?
        .to_string())
}

/// The reason a server refused to save a Send. Servers check a Send before saving it, so a
/// 400 reply means that nothing changed.
pub(super) fn refused_send(reply: reqwest::blocking::Response) -> anyhow::Error {
    let Err(error) = super::response(reply) else {
        return anyhow::anyhow!("Send request was not accepted");
    };
    // Vaultwarden sends this for SENDS_ALLOWED=false too, which no client can read in advance.
    if error
        .to_string()
        .to_lowercase()
        .contains("only able to delete an existing send")
    {
        return anyhow::anyhow!(
            "Your server or organization does not allow creating or editing Sends. You can still delete existing Sends."
        );
    }
    error
}

impl Session {
    /// Builds this account's recipient link with the secret confined to its URL fragment.
    ///
    /// # Errors
    /// Rejects unavailable/corrupt Sends, missing access IDs and unsupported endpoint metadata.
    pub fn send_link(&self, id: &str) -> Result<zeroize::Zeroizing<String>> {
        let view = self.send_view(id)?;
        ensure!(
            !matches!(view.draft.content, send::Content::Item(_)),
            "Vault item sharing is disabled"
        );
        let access = view
            .access_id
            .as_deref()
            .context("Send access identifier is unavailable")?;
        ensure!(
            !access.is_empty()
                && access.len() <= 128
                && access
                    .bytes()
                    .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-' || byte == b'_'),
            "Invalid Send access identifier"
        );
        let base = match self.endpoints.api.as_str() {
            "https://api.bitwarden.com" => "https://send.bitwarden.com/#".to_owned(),
            "https://api.bitwarden.eu" => "https://vault.bitwarden.eu/#/send/".to_owned(),
            api => format!(
                "{}/#/send/",
                api.strip_suffix("/api")
                    .context("Send web vault endpoint is unavailable")?
            ),
        };
        Ok(zeroize::Zeroizing::new(format!(
            "{base}{access}/{}",
            view.key.url_key().as_str()
        )))
    }

    pub(super) fn retry_pending_send_deletions(&mut self) -> Result<()> {
        let Some(inventory) = &self.send_inventory else {
            return Ok(());
        };
        let queue = inventory.pending_deletions(self.subject.as_deref())?;
        if queue.is_empty() {
            return Ok(());
        }
        self.refresh_access()?;
        let mut changed = false;
        for id in queue {
            let result = self
                .client
                .delete(format!("{}/sends/{id}", self.endpoints.api))
                .bearer_auth(self.access.as_str())
                .send();
            match result {
                Ok(reply)
                    if reply.status().is_success()
                        || reply.status() == reqwest::StatusCode::NOT_FOUND =>
                {
                    self.send_inventory
                        .as_mut()
                        .context("Send inventory disappeared")?
                        .resolve_deletion(self.subject.as_deref(), &id)?;
                    changed = true;
                }
                Ok(reply) => eprintln!(
                    "Pending Send deletion failed (HTTP {}); retained for the next Sync",
                    reply.status()
                ),
                Err(error) => eprintln!(
                    "Pending Send deletion request failed; retained for the next Sync: {error}"
                ),
            }
        }
        if changed {
            self.persist_cache()?;
        }
        Ok(())
    }

    pub(super) fn require_send_inventory(&self, id: Option<&str>) -> Result<()> {
        self.send_inventory
            .as_ref()
            .context("Sync to load this account's Sends")?
            .require(self.subject.as_deref(), id)
    }

    pub(super) fn invalidate_sends(&mut self) {
        if let Some(inventory) = &mut self.send_inventory {
            inventory.invalidate();
        }
    }

    fn send_write(
        &mut self,
        method: Method,
        path: &str,
        body: Option<&Value>,
        control: &TransferControl,
    ) -> Result<Result<Value>> {
        control.check()?;
        ensure!(
            !control.is_committed(),
            "Review the Send result before starting a new operation"
        );
        self.refresh_access()?;
        control.begin_commit()?;
        let reply = self
            .authorized(|session| {
                let request = session
                    .client
                    .request(method.clone(), format!("{}{path}", session.endpoints.api));
                match body {
                    Some(body) => request.json(body),
                    None => request,
                }
            })
            .context("Send request failed; the server may have accepted it. Sync before retrying");
        let reply = match reply {
            // A refused deletion still goes to the retry queue.
            Ok(reply)
                if method != Method::DELETE
                    && reply.status() == reqwest::StatusCode::BAD_REQUEST =>
            {
                return Err(refused_send(reply));
            }
            reply => reply,
        };
        let attempted = (|| {
            let reply = reply?;
            if !reply.status().is_success() {
                return super::response(reply)
                    .and_then(|_| anyhow::bail!("Send request was not accepted"));
            }
            if reply.status() == reqwest::StatusCode::NO_CONTENT
                || reply.content_length() == Some(0)
            {
                return Ok(Ok(Value::Null));
            }
            // Acceptance survives a malformed response so a create is never retried implicitly.
            Ok(super::response(reply))
        })()
        .map_err(|error| error.context(AttemptedSendWrite));
        if attempted.is_err() {
            self.invalidate_sends();
            if let Err(error) = self.persist_cache() {
                return attempted.with_context(|| {
                    format!("Send inventory could not be invalidated in the cache: {error:#}")
                });
            }
        }
        attempted
    }

    pub(super) fn accepted_send(
        &mut self,
        target: Option<&str>,
        reply: Result<Value>,
    ) -> send::Mutation {
        let mut accepted_id = target.map(str::to_owned);
        let refreshed = (|| -> Result<String> {
            let value = reply?;
            let returned = crate::password_prelogin::property(&value, "Id")
                .as_str()
                .context("Accepted Send response is missing its UUID")?;
            let returned = canonical_id(returned)?;
            if let Some(target) = target {
                ensure!(
                    target == returned,
                    "Accepted Send response returned a different UUID"
                );
            }
            accepted_id = Some(returned.clone());
            let raw = self.request(Method::GET, &format!("/sends/{returned}"), None)?;
            let fetched = canonical_id(
                crate::password_prelogin::property(&raw, "Id")
                    .as_str()
                    .context("Send read-back is missing its UUID")?,
            )?;
            ensure!(
                fetched == returned,
                "Send read-back returned a different UUID"
            );
            self.send_inventory
                .as_mut()
                .context("Send inventory disappeared")?
                .upsert(self.subject.as_deref(), &self.key, raw)
        })();
        let (id, mut notice) = match refreshed {
            Ok(id) => (Some(id), None),
            Err(error) => {
                self.invalidate_sends();
                (
                    accepted_id,
                    Some(format!(
                        "The server accepted the Send change, but read-back failed: {error:#}. Sync to inspect the result; do not repeat the create."
                    )),
                )
            }
        };
        if let Err(error) = self.persist_cache() {
            let cache_notice = format!(
                "The server accepted the Send change, but saving the account cache failed: {error:#}"
            );
            notice = Some(match notice {
                Some(previous) => format!("{previous} {cache_notice}"),
                None => cache_notice,
            });
        }
        send::Mutation { id, notice }
    }

    /// Creates a Text Send after current account-policy checks and explicit submission.
    ///
    /// # Errors
    /// Rejects invalid drafts, incomplete Sync, disallowed policy/authentication and failed requests.
    /// Accepted requests return a notice if read-back or persistence fails; callers must not retry them.
    pub fn create_text_send(
        &mut self,
        draft: &send::Draft,
        auth: &send::Authentication,
        control: &TransferControl,
    ) -> Result<send::Mutation> {
        control.check()?;
        self.require_send_inventory(None)?;
        ensure!(
            matches!(draft.content, send::Content::Text { .. }),
            "Text creation requires Text Send content"
        );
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
        let prepared = crate::send_crypto::Key::generate().prepare(
            &self.key,
            draft,
            send::AuthEdit::Set(auth),
            None,
        )?;
        let reply = self.send_write(Method::POST, "/sends", Some(prepared.request()), control)?;
        Ok(self.accepted_send(None, reply))
    }

    /// Edits an existing Send using its account-resolved key and authentication.
    ///
    /// # Errors
    /// Rejects missing/corrupt records, changed content types or file IDs, invalid policy and failed requests.
    pub fn edit_send(
        &mut self,
        id: &str,
        draft: &send::Draft,
        auth: &send::EditAuthentication,
        control: &TransferControl,
    ) -> Result<send::Mutation> {
        control.check()?;
        ensure!(
            !matches!(draft.content, send::Content::Item(_)),
            "Vault item sharing is disabled"
        );
        let id = canonical_id(id)?;
        let existing = self.send_view(&id)?;
        ensure!(
            std::mem::discriminant(&existing.draft.content)
                == std::mem::discriminant(&draft.content),
            "An existing Send cannot change content type"
        );
        if let (send::Content::File(old), send::Content::File(new)) =
            (&existing.draft.content, &draft.content)
        {
            ensure!(
                old.id == new.id && old.id.is_some(),
                "An existing File Send cannot replace its file ID"
            );
        }
        let policy = self.send_policy_options()?;
        let (access, edit) = match auth {
            send::EditAuthentication::Preserve => {
                ensure!(
                    existing.access != send::Access::Password || existing.has_password,
                    "Set a password before preserving password authentication"
                );
                if existing.access == send::Access::Email {
                    crate::send_validation::emails(&existing.emails, &policy)?;
                }
                (existing.access, send::AuthEdit::Preserve(existing.access))
            }
            send::EditAuthentication::Set(auth) => (
                crate::send_validation::authentication(auth, &policy)?,
                send::AuthEdit::Set(auth),
            ),
        };
        crate::send_validation::draft(
            draft,
            access,
            &policy,
            self.premium,
            chrono::Utc::now(),
            Some(&existing),
        )?;
        let prepared = existing.key.prepare(&self.key, draft, edit, None)?;
        let reply = self.send_write(
            Method::PUT,
            &format!("/sends/{id}"),
            Some(prepared.request()),
            control,
        )?;
        Ok(self.accepted_send(Some(&id), reply))
    }

    /// Permanently deletes a Send only after confirmation; damaged content may still be deleted.
    ///
    /// # Errors
    /// Rejects absent confirmation, invalid account/record IDs, cancellation and refused requests.
    pub fn delete_send(
        &mut self,
        id: &str,
        confirmed: bool,
        control: &TransferControl,
    ) -> Result<send::Mutation> {
        control.check()?;
        ensure!(confirmed, "Confirm permanent Send deletion first");
        let id = canonical_id(id)?;
        self.require_send_inventory(Some(&id))?;
        self.delete_send_target(&id, control)
    }

    pub(super) fn delete_send_target(
        &mut self,
        id: &str,
        control: &TransferControl,
    ) -> Result<send::Mutation> {
        if let Err(error) = self.send_write(Method::DELETE, &format!("/sends/{id}"), None, control)
        {
            if error.is::<AttemptedSendWrite>() {
                let queued = (|| -> Result<()> {
                    self.send_inventory
                        .as_mut()
                        .context("Send inventory disappeared")?
                        .enqueue_deletion(self.subject.as_deref(), id)?;
                    self.persist_cache()
                })();
                if let Err(queue_error) = queued {
                    return Err(error).context(format!("Send deletion failed and its retry queue could not be saved: {queue_error:#}"));
                }
                return Err(error).context("Send deletion failed; queued for retry after this account's next successful Sync");
            }
            return Err(error);
        }
        let local = (|| -> Result<()> {
            self.send_inventory
                .as_mut()
                .context("Send inventory disappeared")?
                .resolve_deletion(self.subject.as_deref(), id)?;
            self.persist_cache()
        })();
        Ok(send::Mutation { id: Some(id.to_owned()), notice: local.err().map(|error| format!("Send was deleted, but updating its account cache failed: {error:#}. Sync before further changes.")) })
    }

    /// Removes password/email recipient authentication after a current explicit confirmation.
    ///
    /// # Errors
    /// Rejects disabled Sends, required-auth policy, absent auth/confirmation and failed requests.
    pub fn remove_send_auth(
        &mut self,
        id: &str,
        confirmed: bool,
        control: &TransferControl,
    ) -> Result<send::Mutation> {
        control.check()?;
        ensure!(confirmed, "Confirm removing Send authentication first");
        let id = canonical_id(id)?;
        let existing = self.send_view(&id)?;
        ensure!(
            !matches!(existing.draft.content, send::Content::Item(_)),
            "Vault item sharing is disabled"
        );
        let policy = self.send_policy_options()?;
        ensure!(
            !policy.disabled
                && policy.authentication == crate::send_policy::Authentication::Any
                && !existing.draft.disabled,
            "Send authentication cannot be removed under current policy"
        );
        ensure!(
            existing.access != send::Access::None,
            "This Send has no recipient authentication to remove"
        );
        let reply = self.send_write(
            Method::PUT,
            &format!("/sends/{id}/remove-password"),
            None,
            control,
        )?;
        Ok(self.accepted_send(Some(&id), reply))
    }

    /// Reads the current account's complete Send inventory, retaining per-row failures.
    ///
    /// # Errors
    /// Requires a complete authenticated Sync or a matching cached inventory.
    pub fn send_rows(&self) -> Result<Vec<Row>> {
        self.send_inventory
            .as_ref()
            .context("Sync to load this account's Sends")?
            .rows(self.subject.as_deref(), &self.key)
    }

    /// Decrypts one Send from this account's current inventory.
    ///
    /// # Errors
    /// Rejects incomplete inventories, missing IDs and corrupt or unsupported records.
    pub fn send_view(&self, id: &str) -> Result<View> {
        self.send_inventory
            .as_ref()
            .context("Sync to load this account's Sends")?
            .view(self.subject.as_deref(), &self.key, id)
    }
}
