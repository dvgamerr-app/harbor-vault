use super::*;
use crate::assignment::{Options, Origin, Target};
use std::collections::BTreeSet;

struct PreparedAssignment {
    target: Target,
    requests: Vec<(Method, String, Value)>,
}

impl Session {
    /// Computes source-based choices without granting submission authority.
    ///
    /// # Errors
    /// Rejects stale, restricted, archived, mixed-organization or unauthorized selections.
    pub fn assignment_options(&self, ids: &[String], origin: &Origin) -> Result<Options> {
        ensure!(
            !ids.is_empty()
                && ids.len() <= MAX_BATCH_ITEMS
                && ids.iter().collect::<BTreeSet<_>>().len() == ids.len(),
            "Select unique items, up to 500"
        );
        ensure!(
            !matches!(origin, Origin::Item) || ids.len() == 1,
            "Select one item"
        );
        let mut ciphers = Vec::with_capacity(ids.len());
        for id in ids {
            validate_identifier(id)?;
            ensure!(
                self.item_access(id) != ItemAccess::Denied,
                "This item is unavailable or restricted"
            );
            let item = self
                .data
                .items
                .iter()
                .find(|item| &item.id == id)
                .context("Selected item no longer exists")?;
            ensure!(
                !item.trash && !item.archived && !item.decryption_failure,
                "Restore or unarchive selected items first"
            );
            let raw = self.raw.get(id).context("Selected item no longer exists")?;
            if !raw["collectionIds"].is_null() {
                for collection in raw["collectionIds"]
                    .as_array()
                    .context("Invalid source collection list")?
                {
                    let _: bitwarden_core::OrganizationId = collection
                        .as_str()
                        .context("Invalid source collection ID")?
                        .parse()
                        .context("Invalid source collection UUID")?;
                }
            }
            ciphers.push(raw);
        }
        let directory = self
            .organization_directory
            .as_ref()
            .context("Sync to load organization permissions")?;
        let owner = ciphers
            .iter()
            .find_map(|cipher| cipher["organizationId"].as_str());
        let edit_all = owner.is_some_and(|owner| directory.assignment_can_edit_all(owner));
        if owner.is_some() {
            ensure!(
                (!matches!(origin, Origin::Item) && edit_all)
                    || ciphers
                        .iter()
                        .all(|cipher| permission(&cipher["edit"])
                            && permission(&cipher["viewPassword"])),
                "Selected items cannot be assigned to collections"
            );
        }
        let options = directory.assignment_options(&self.organization_context, &ciphers, origin)?;
        ensure!(
            !options.organizations.is_empty(),
            "No enabled organization is available"
        );
        Ok(options)
    }

    /// Revalidates a selection and verifies a fresh master-password proof when required.
    ///
    /// # Errors
    /// Rejects changed permissions, unsupported verification policy or an incorrect password.
    pub fn validate_assignment(
        &mut self,
        ids: &[String],
        origin: &Origin,
        password: &str,
    ) -> Result<()> {
        self.clear_item_verification();
        self.assignment_options(ids, origin)?;
        if self.batch_requires_password(ids) {
            self.cache
                .as_ref()
                .context("Master-password verification is unavailable")?
                .verify_password(password)?;
        }
        Ok(())
    }

    fn prepare_assignment(
        &self,
        ids: &[String],
        origin: &Origin,
        target: &Target,
    ) -> Result<PreparedAssignment> {
        let options = self.assignment_options(ids, origin)?;
        let org = target
            .organization_id
            .parse::<bitwarden_core::OrganizationId>()
            .context("Invalid destination organization")?
            .to_string();
        let owner = options
            .organizations
            .iter()
            .find(|owner| owner.id == org)
            .context("The selected organization is no longer available")?;
        ensure!(
            !target.collection_ids.is_empty(),
            "Select at least one collection"
        );
        let mut selected = Vec::new();
        let mut seen = BTreeSet::new();
        for id in &target.collection_ids {
            let id = id
                .parse::<bitwarden_core::OrganizationId>()
                .context("Invalid destination collection")?
                .to_string();
            ensure!(
                seen.insert(id.clone())
                    && owner
                        .collections
                        .iter()
                        .any(|collection| collection.id == id),
                "The selected collection is duplicate, restricted or no longer available"
            );
            selected.push(id);
        }
        ensure!(
            options
                .locked_collections
                .iter()
                .all(|id| selected.contains(id)),
            "View-only collections must be retained"
        );
        let active_id = origin.active_collection()?;
        let active = active_id.as_deref();
        if let Some(active) = active {
            ensure!(
                self.collections()
                    .iter()
                    .any(|collection| collection.id == active && collection.organization_id == org),
                "The active collection changed; reopen assignment"
            );
        }
        let mut personal = Vec::new();
        let mut organization = Vec::new();
        for id in ids {
            let raw = &self.raw[id];
            if raw["organizationId"].is_null() {
                let user = self
                    .subject
                    .as_deref()
                    .or_else(|| {
                        self.organization_keys
                            .as_ref()
                            .and_then(|keys| keys.subject())
                    })
                    .context("Missing authenticated account UUID")?;
                let user_scope = self.organization_context.user_scope()?;
                let scope = self.organization_context.scope(&org)?;
                personal.push(crate::server_blob::transfer(
                    raw,
                    &user_scope,
                    &scope,
                    &org,
                    user,
                )?);
            } else {
                ensure!(
                    raw["organizationId"] == org,
                    "An organization item cannot change owner"
                );
                organization.push(id.clone());
            }
        }
        let mut requests = Vec::new();
        if !personal.is_empty() {
            requests.push((
                Method::PUT,
                "/ciphers/share".into(),
                json!({"ciphers":personal,"collectionIds":selected}),
            ));
        }
        if organization.len() == 1 && options.personal_count == 0 {
            requests.push((
                Method::PUT,
                format!("/ciphers/{}/shared-folders_v2", organization[0]),
                json!({"sharedFolderIds":selected}),
            ));
        } else if !organization.is_empty() {
            requests.push((Method::POST, "/ciphers/bulk-shared-folders".into(),
                json!({"organizationId":org,"cipherIds":organization,"sharedFolderIds":selected,"removeSharedFolders":false})));
            if let Some(active) = active.filter(|active| !selected.iter().any(|id| id == *active)) {
                requests.push((Method::POST, "/ciphers/bulk-shared-folders".into(),
                    json!({"organizationId":org,"cipherIds":organization,"sharedFolderIds":[active],"removeSharedFolders":true})));
            }
        }
        Ok(PreparedAssignment {
            target: Target {
                organization_id: org,
                collection_ids: selected,
            },
            requests,
        })
    }

    /// Sets the collections of the organization items in a bulk request one by one. Adds the
    /// items this account can no longer open to `hidden`.
    fn assign_each(
        &mut self,
        body: &Value,
        target: &Target,
        active: Option<&str>,
        hidden: &mut BTreeSet<String>,
    ) -> Result<()> {
        let ids: Vec<String> = serde_json::from_value(body["cipherIds"].clone())?;
        // These requests replace the whole list, so it must be the current one.
        self.sync()?;
        for (assigned, id) in ids.iter().enumerate() {
            let mut collections: BTreeSet<String> = serde_json::from_value(
                self.raw.get(id).context("Selected item no longer exists")?["collectionIds"]
                    .clone(),
            )
            .context("Missing item collections")?;
            if let Some(active) = active {
                collections.remove(active);
            }
            collections.extend(target.collection_ids.iter().cloned());
            let response = self
                .request(
                    Method::PUT,
                    &format!("/ciphers/{id}/shared-folders_v2"),
                    Some(&json!({"sharedFolderIds":collections})),
                )
                .with_context(|| format!("Assigned {assigned} of {} items", ids.len()))?;
            if response["cipher"].is_null() || !response["cipher"]["partialData"].is_null() {
                hidden.insert(id.clone());
            }
        }
        Ok(())
    }

    fn evict_assignment_views(&mut self, ids: &BTreeSet<String>) -> Result<()> {
        self.raw.retain(|id, _| !ids.contains(id));
        self.data.items.retain(|item| !ids.contains(&item.id));
        self.clear_item_verification();
        self.persist_cache()
    }

    /// Transfers personal items and updates organization collections using source endpoints.
    ///
    /// # Errors
    /// Reports preflight, HTTP, Sync or unconfirmed-state failures; completed server writes remain applied.
    pub fn assign_collections(
        &mut self,
        ids: &[String],
        origin: &Origin,
        target: &Target,
        password: &str,
    ) -> Result<()> {
        self.validate_assignment(ids, origin, password)?;
        let PreparedAssignment { target, requests } =
            self.prepare_assignment(ids, origin, target)?;
        let active_id = origin.active_collection()?;
        let mut inaccessible = BTreeSet::new();
        for (method, path, body) in requests {
            let result = if path == "/ciphers/bulk-shared-folders" {
                match self.optional_request(method, &path, &body) {
                    // Vaultwarden has no such request. Each item gets its final list
                    // instead, which also covers the removal that may come next.
                    Ok(None) => self
                        .assign_each(&body, &target, active_id.as_deref(), &mut inaccessible)
                        .map(|()| None),
                    other => other,
                }
            } else {
                self.request(method, &path, Some(&body)).map(Some)
            };
            let response = match result {
                Ok(Some(response)) => response,
                Ok(None) => break,
                Err(error) => {
                    let sync = self.sync();
                    if !inaccessible.is_empty() {
                        self.evict_assignment_views(&inaccessible)?;
                    }
                    return match sync {
                        Ok(()) => Err(error.context("Assignment failed; completed server changes were synced. Review the selection before retrying")),
                        Err(sync) => Err(anyhow::anyhow!("Assignment failed: {error:#}; Sync failed: {sync:#}. Sync before retrying")),
                    };
                }
            };
            if path.ends_with("/shared-folders_v2")
                && (response["cipher"].is_null() || !response["cipher"]["partialData"].is_null())
            {
                inaccessible.insert(ids[0].clone());
                self.evict_assignment_views(&inaccessible)?;
            }
            if path == "/ciphers/share" {
                for cipher in response["data"].as_array().into_iter().flatten() {
                    if !cipher["partialData"].is_null()
                        && let Some(id) = cipher["id"]
                            .as_str()
                            .filter(|id| ids.iter().any(|selected| selected == *id))
                    {
                        inaccessible.insert(id.into());
                    }
                }
                if !inaccessible.is_empty() {
                    self.evict_assignment_views(&inaccessible)?;
                }
            }
        }
        let sync = self.sync();
        if !inaccessible.is_empty() {
            self.evict_assignment_views(&inaccessible)?;
        }
        sync?;
        for id in ids {
            if let Some(raw) = self.raw.get(id) {
                ensure!(
                    raw["organizationId"] == target.organization_id
                        && target.collection_ids.iter().all(|id| raw["collectionIds"]
                            .as_array()
                            .is_some_and(|rows| rows.contains(&Value::String(id.clone())))),
                    "Collection assignment was not confirmed after Sync; review before retrying"
                );
                if let Some(active) = &active_id
                    && !target.collection_ids.contains(active)
                {
                    ensure!(
                        raw["collectionIds"]
                            .as_array()
                            .is_some_and(|rows| !rows.contains(&Value::String(active.clone()))),
                        "The previous collection was not removed after Sync; review before retrying"
                    );
                }
            }
        }
        Ok(())
    }
}
