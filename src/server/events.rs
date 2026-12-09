use super::*;
use crate::{
    creation::MigrationInfo,
    ownership_events::{BATCH_SIZE, Queue},
};

impl Endpoints {
    pub(crate) fn events_collect_url(&self) -> Result<Url> {
        let url = match self.api.as_str() {
            "https://api.bitwarden.com" => "https://events.bitwarden.com/collect".to_owned(),
            "https://api.bitwarden.eu" => "https://events.bitwarden.eu/collect".to_owned(),
            _ => {
                let base = self
                    .api
                    .strip_suffix("/api")
                    .context("Unsupported events server address")?;
                ensure!(
                    Endpoints::new(base)?.api == self.api,
                    "Invalid events server address"
                );
                format!("{base}/events/collect")
            }
        };
        Url::parse(&url).context("Invalid events endpoint")
    }
}

impl Session {
    /// Records authenticated client activity without granting additional item access.
    ///
    /// # Errors
    /// Reports unavailable items, stale organization facts or durable queue failures.
    pub fn collect_cipher_event(
        &mut self,
        kind: crate::ownership_events::CipherEventKind,
        id: &str,
    ) -> Result<()> {
        ensure!(
            self.item_access(id) != ItemAccess::Denied,
            "This item cannot be viewed"
        );
        ensure!(
            !kind.requires_sensitive_access() || self.permits_sensitive_access(id),
            "Verify the item and its sensitive-access permissions before recording this action"
        );
        self.append_cipher_event(kind, id)
    }

    pub(super) fn append_cipher_event(
        &mut self,
        kind: crate::ownership_events::CipherEventKind,
        id: &str,
    ) -> Result<()> {
        let raw = self.raw.get(id).context("Item no longer exists")?;
        let Some(organization) = raw["organizationId"].as_str() else {
            return Ok(());
        };
        let organization = organization.to_owned();
        let enabled = self
            .organization_directory
            .as_ref()
            .context("Sync to check organization event permissions")?
            .ownership_events_enabled(&organization)?;
        if !enabled {
            return Ok(());
        }
        self.require_event_storage()?;
        let subject = self.event_subject()?.to_owned();
        if self.pending_events.is_none() {
            self.pending_events = Some(Queue::new(&subject)?);
        }
        let queue = self
            .pending_events
            .as_mut()
            .context("Missing event queue")?;
        queue.validate(Some(&subject))?;
        queue.push_cipher(kind, id, &organization)?;
        self.persist_cache().context(
            "The action completed, but its event could not be saved; the record remains queued in memory",
        )
    }

    fn require_event_storage(&self) -> Result<()> {
        ensure!(
            self.cache_base.is_some() && (self.cache.is_some() || self.subject.is_some()),
            "Ownership events require this account's encrypted cache"
        );
        Ok(())
    }
    fn event_subject(&self) -> Result<&str> {
        self.subject
            .as_deref()
            .or_else(|| {
                self.organization_keys
                    .as_ref()
                    .and_then(|keys| keys.subject())
            })
            .context("Ownership events require an authenticated account UUID")
    }
    pub(super) fn prepare_ownership_event(&mut self, expected: &MigrationInfo) -> Result<()> {
        let enabled = self
            .organization_directory
            .as_ref()
            .context("Sync to check organization event permissions")?
            .ownership_events_enabled(&expected.organization_id)?;
        if self.pending_events.is_none() {
            self.pending_events = Some(Queue::new(self.event_subject()?)?);
        }
        let queue = self
            .pending_events
            .as_ref()
            .context("Missing event queue")?;
        queue.validate(Some(&expected.account_id))?;
        if enabled {
            self.require_event_storage()?;
            queue.require_capacity()?;
        }
        Ok(())
    }
    pub(super) fn collect_ownership_event(&mut self, organization: &str) -> Result<()> {
        let enabled = self
            .organization_directory
            .as_ref()
            .map(|directory| directory.ownership_events_enabled(organization))
            .transpose()?
            .unwrap_or(false);
        if !enabled {
            return Ok(());
        }
        self.require_event_storage()?;
        let subject = self.event_subject()?.to_owned();
        if self.pending_events.is_none() {
            self.pending_events = Some(Queue::new(&subject)?);
        }
        let queue = self
            .pending_events
            .as_mut()
            .context("Missing event queue")?;
        queue.validate(Some(&subject))?;
        queue.push(organization)?;
        self.persist_cache().context("Items transferred, but the acceptance event could not be saved; the record remains queued in memory")
    }
    /// Number of durable or retryable ownership acceptance events for this session.
    pub fn pending_ownership_event_count(&self) -> usize {
        self.pending_events
            .as_ref()
            .map_or(0, |queue| queue.events.len())
    }
    /// Uploads acceptance records in order, preserving failed/unattempted batches.
    ///
    /// # Errors
    /// Reports account, token, HTTP or cache failures; unacknowledged records remain queued.
    pub fn upload_ownership_events(&mut self) -> Result<()> {
        if self.pending_ownership_event_count() == 0 {
            return Ok(());
        }
        self.require_event_storage()?;
        let subject = self.event_subject()?.to_owned();
        self.pending_events
            .as_ref()
            .context("Missing event queue")?
            .validate(Some(&subject))?;
        let url = self.endpoints.events_collect_url()?;
        self.persist_cache()
            .context("Ownership events could not be saved before upload; records remain queued")?;
        while self.pending_ownership_event_count() > 0 {
            let batch = self
                .pending_events
                .as_ref()
                .context("Missing event queue")?
                .events
                .iter()
                .take(BATCH_SIZE)
                .cloned()
                .collect::<Vec<_>>();
            let requests = batch
                .iter()
                .map(crate::ownership_events::Event::request)
                .collect::<Vec<_>>();
            self.refresh_access()
                .context("Cannot refresh event authorization; records remain queued")?;
            let response = self
                .client
                .post(url.clone())
                .bearer_auth(self.access.as_str())
                .header("Device-Type", crate::login_challenge::device_type())
                .header("Cache-Control", "no-store")
                .header("Content-Type", "application/json; charset=utf-8")
                .json(&requests)
                .timeout(Duration::from_secs(30))
                .send()
                .context("Ownership event upload failed; records remain queued for retry")?;
            ensure!(
                response.status() == reqwest::StatusCode::OK,
                "Ownership event upload returned {}; failed and remaining records stay queued",
                response.status()
            );
            self.pending_events
                .as_mut()
                .context("Missing event queue")?
                .events
                .drain(..batch.len());
            if let Err(error) = self.persist_cache() {
                self.pending_events
                    .as_mut()
                    .context("Missing event queue")?
                    .events
                    .splice(0..0, batch);
                return Err(error.context("Events were acknowledged but queue persistence failed; records remain retryable and may be delivered again"));
            }
        }
        Ok(())
    }
}
