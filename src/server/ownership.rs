use super::*;
use crate::{creation::MigrationInfo, vault_transfer::TransferControl};
use std::collections::BTreeSet;

impl Session {
    pub(super) fn require_current_migration(&self, expected: &MigrationInfo) -> Result<()> {
        self.require_current_migration_context(expected)?;
        self.organization_context
            .scope(&expected.organization_id)?
            .validate_owner(&Value::String(expected.organization_id.clone()))?;
        Ok(())
    }

    fn require_current_migration_context(&self, expected: &MigrationInfo) -> Result<()> {
        ensure!(
            self.ownership_migration()?.as_ref() == Some(expected),
            "Organization transfer requirements changed; review the current confirmation"
        );
        let collection = expected
            .default_collection_id
            .as_deref()
            .context("The organization default collection is missing; Sync before transferring")?;
        validate_identifier(collection)?;
        Ok(())
    }

    /// Revokes this account's membership only after a current explicit Leave confirmation.
    ///
    /// # Errors
    /// Rejects stale context/cancellation and reports revoke or unconfirmed Sync failures.
    pub fn leave_ownership_organization(
        &mut self,
        expected: &MigrationInfo,
        control: &TransferControl,
    ) -> Result<()> {
        control.check()?;
        ensure!(
            !control.is_committed(),
            "Start a new confirmed operation before retrying Leave"
        );
        self.require_current_migration_context(expected)?;
        control.begin_commit()?;
        self.request(
            Method::PUT,
            &format!(
                "/organizations/{}/users/revoke-self",
                expected.organization_id
            ),
            None,
        )
        .context("Organization Leave was not confirmed; Sync and review before retrying")?;
        let eviction = self.forget_left_organization(&expected.organization_id);
        let sync = self.sync();
        let confirmed = sync.is_ok()
            && !self
                .organizations()
                .iter()
                .any(|org| org.id == expected.organization_id && org.can_access());
        let final_eviction = self.forget_left_organization(&expected.organization_id);
        let failures = [
            eviction.context("Cannot persist removed organization access"),
            sync.context("Membership was revoked but Sync failed"),
            final_eviction.context("Cannot persist removed organization access after Sync"),
        ]
        .into_iter()
        .filter_map(|result| result.err().map(|error| format!("{error:#}")))
        .collect::<Vec<_>>();
        ensure!(
            failures.is_empty(),
            "{}. Membership may already be revoked; review before retrying",
            failures.join("; ")
        );
        ensure!(
            confirmed,
            "Membership revocation was not confirmed after Sync; cached organization access was removed. Review before retrying"
        );
        Ok(())
    }

    fn forget_left_organization(&mut self, id: &str) -> Result<()> {
        let removed = self
            .raw
            .iter()
            .filter(|(_, raw)| raw["organizationId"] == id)
            .map(|(id, _)| id.clone())
            .collect::<BTreeSet<_>>();
        self.raw.retain(|id, _| !removed.contains(id));
        self.data.items.retain(|item| !removed.contains(&item.id));
        self.clear_item_verification();
        if let Some(directory) = self.organization_directory.as_mut() {
            directory.forget_organization(id);
        }
        if let Some(keys) = self.organization_keys.as_mut() {
            keys.forget_organization(id);
        }
        self.organization_context = Default::default();
        let context =
            crate::server_org::KeyContext::prepare(self.organization_keys.as_ref(), &self.key);
        let cache = self.persist_cache();
        match (context, cache) {
            (Ok(context), Ok(())) => {
                self.organization_context = context;
                Ok(())
            }
            (Err(context), Err(cache)) => Err(anyhow::anyhow!(
                "Cannot rebuild remaining organization keys: {context:#}; cannot persist removed organization access: {cache:#}"
            )),
            (Err(error), _) | (_, Err(error)) => Err(error),
        }
    }

    fn personal_migration_ids(&self) -> BTreeSet<String> {
        self.raw
            .iter()
            .filter(|(_, raw)| raw["organizationId"].is_null())
            .map(|(id, _)| id.clone())
            .collect()
    }

    /// Rechecks the displayed enforcement context and existing item proof requirements.
    ///
    /// # Errors
    /// Rejects changed accounts/targets, unavailable keys, incomplete items or invalid proof.
    pub fn validate_ownership_migration(
        &mut self,
        expected: &MigrationInfo,
        password: &str,
    ) -> Result<()> {
        self.clear_item_verification();
        self.require_current_migration(expected)?;
        self.prepare_ownership_event(expected)?;
        let ids = self.personal_migration_ids();
        ensure!(
            ids.len() == expected.personal_item_count,
            "Personal selection changed; reopen transfer"
        );
        for id in &ids {
            validate_identifier(id)?;
            let raw = &self.raw[id];
            ensure!(
                raw["partialData"].is_null()
                    && self
                        .data
                        .items
                        .iter()
                        .any(|item| item.id == *id && !item.decryption_failure)
                    && self.item_access(id) != ItemAccess::Denied,
                "A personal item is unavailable or cannot be decrypted; Sync before transferring"
            );
            self.item_key(raw)?;
        }
        if self.batch_requires_password(&ids.iter().cloned().collect::<Vec<_>>()) {
            self.cache
                .as_ref()
                .context("Master-password verification is unavailable")?
                .verify_password(password)?;
        }
        Ok(())
    }

    /// Upgrades legacy files and transfers all confirmed personal items once, then reconciles.
    ///
    /// # Errors
    /// Reports cancellation, stale context, file/share/Sync errors and partial committed work.
    pub fn transfer_ownership(
        &mut self,
        expected: &MigrationInfo,
        password: &str,
        control: &TransferControl,
    ) -> Result<()> {
        control.check()?;
        ensure!(
            !control.is_committed(),
            "Start a new confirmed operation before retrying ownership transfer"
        );
        self.validate_ownership_migration(expected, password)?;
        let ids = self.personal_migration_ids();
        let operation = (|| -> Result<()> {
            for id in &ids {
                self.verify_item(id, password)?;
                let attachments = self.attachments(id)?;
                ensure!(
                    attachments.iter().all(|file| !file.has_decryption_error),
                    "An attachment cannot be decrypted; no ownership transfer was submitted"
                );
                for file in attachments.iter().filter(|file| file.needs_upgrade) {
                    control.check()?;
                    self.require_current_migration(expected)?;
                    ensure!(
                        self.personal_migration_ids() == ids,
                        "Personal selection changed during file upgrades; review before retrying"
                    );
                    self.verify_item(id, password)?;
                    self.upgrade_migration_attachment(id, &file.id, control, expected)?;
                }
            }
            self.require_current_migration(expected)?;
            ensure!(
                self.personal_migration_ids() == ids,
                "Personal selection changed; no ownership transfer was submitted"
            );
            let user = self.organization_context.user_scope()?;
            let destination = self.organization_context.scope(&expected.organization_id)?;
            let collection = expected
                .default_collection_id
                .as_deref()
                .context("Missing default collection")?;
            let mut ciphers = Vec::with_capacity(ids.len());
            let mut lifecycle = Vec::with_capacity(ids.len());
            for id in &ids {
                let raw = &self.raw[id];
                ciphers.push(crate::server_blob::transfer(
                    raw,
                    &user,
                    &destination,
                    &expected.organization_id,
                    &expected.account_id,
                )?);
                lifecycle.push((
                    id.clone(),
                    raw["deletedDate"].clone(),
                    raw["archivedDate"].clone(),
                ));
            }
            control.check()?;
            if !control.is_committed() {
                control.begin_commit()?;
            }
            let response = match self.request(
                Method::PUT,
                "/ciphers/share",
                Some(&json!({"ciphers":ciphers,"collectionIds":[collection]})),
            ) {
                Ok(response)=>response,
                Err(error)=>return match self.sync(){
                    Ok(())=>Err(error.context("Ownership transfer failed; completed server changes were synced. Review before retrying")),
                    Err(sync)=>Err(anyhow::anyhow!("Ownership transfer failed: {error:#}; Sync failed: {sync:#}. Review before retrying")),
                },
            };
            let mut inaccessible = ids.clone();
            if let Some(rows) = response["data"].as_array() {
                let mut seen = BTreeSet::new();
                for row in rows {
                    if let Some(id) = row["id"].as_str().filter(|id| ids.contains(*id)) {
                        if !seen.insert(id.to_owned()) {
                            inaccessible.insert(id.to_owned());
                        } else if row["organizationId"] == expected.organization_id
                            && row["partialData"].is_null()
                        {
                            inaccessible.remove(id);
                        }
                    }
                }
            }
            let eviction = if inaccessible.is_empty() {
                Ok(())
            } else {
                self.evict_migration_views(&inaccessible)
            };
            let sync = self.sync();
            let final_eviction = if inaccessible.is_empty() {
                Ok(())
            } else {
                self.evict_migration_views(&inaccessible)
            };
            let failures = [
                eviction.context("Cannot persist removed migration views"),
                sync.context("Ownership transfer reached the server but Sync failed"),
                final_eviction.context("Cannot persist removed migration views after Sync"),
            ]
            .into_iter()
            .filter_map(|result| result.err().map(|error| format!("{error:#}")))
            .collect::<Vec<_>>();
            ensure!(
                failures.is_empty(),
                "{}. Review before retrying",
                failures.join("; ")
            );
            ensure!(
                inaccessible.is_empty(),
                "Transferred item access was not confirmed; Sync before retrying"
            );
            for (id, deleted, archived) in lifecycle {
                let raw = self
                    .raw
                    .get(&id)
                    .context("Transferred item is unavailable after Sync")?;
                ensure!(
                    raw["organizationId"] == expected.organization_id
                        && raw["partialData"].is_null()
                        && raw["collectionIds"]
                            .as_array()
                            .is_some_and(|rows| rows.contains(&Value::String(collection.into())))
                        && raw["deletedDate"] == deleted
                        && raw["archivedDate"] == archived,
                    "Ownership transfer was not confirmed after Sync; review before retrying"
                );
            }
            if !control.is_session_locked() {
                self.collect_ownership_event(&expected.organization_id)?;
            }
            Ok(())
        })();
        self.clear_item_verification();
        if let Err(error) = operation {
            if control.is_committed() {
                return Err(error.context("Ownership transfer stopped after committed server work; completed changes remain applied. Sync and review before retrying"));
            }
            return Err(error);
        }
        Ok(())
    }

    fn evict_migration_views(&mut self, ids: &BTreeSet<String>) -> Result<()> {
        self.raw.retain(|id, _| !ids.contains(id));
        self.data.items.retain(|item| !ids.contains(&item.id));
        self.clear_item_verification();
        self.persist_cache()
    }
}
