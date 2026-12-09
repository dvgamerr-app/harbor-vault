use super::*;
use crate::row_actions::Action;

impl Session {
    /// Checks the source attachment-dialog entitlement after item proof.
    ///
    /// # Errors
    /// Reports missing proof or stale organization storage metadata.
    pub fn attachment_dialog_entitled(&self, id: &str) -> Result<bool> {
        ensure!(
            self.item_access(id) == ItemAccess::Allowed,
            "Verify this item before opening attachments"
        );
        let raw = self.raw.get(id).context("Item no longer exists")?;
        match &raw["organizationId"] {
            Value::Null => Ok(self.premium),
            Value::String(id) => self
                .organization_directory
                .as_ref()
                .context("Sync to check organization attachment storage")?
                .attachment_storage_entitled(id),
            _ => anyhow::bail!("Invalid item organization"),
        }
    }

    /// Lists metadata actions without granting item-password or secret access.
    ///
    /// # Errors
    /// Reports a missing item or malformed identifier.
    pub fn row_actions(&self, id: &str) -> Result<Vec<Action>> {
        validate_identifier(id)?;
        let item = self
            .data
            .items
            .iter()
            .find(|item| item.id == id)
            .context("Item no longer exists")?;
        let raw = self.raw.get(id).context("Item no longer exists")?;
        let ids = [id.to_owned()];
        let delete = if item.trash {
            Action::Delete
        } else {
            Action::Trash
        };
        let lifecycle = if item.trash {
            BatchLifecycle::Delete
        } else {
            BatchLifecycle::Trash
        };
        if item.decryption_failure {
            let manages = raw["organizationId"].is_null()
                || self.collections().iter().any(|collection| {
                    collection.manage
                        && raw["collectionIds"]
                            .as_array()
                            .is_some_and(|ids| ids.contains(&json!(collection.id)))
                });
            return Ok(if manages && self.can_lifecycle_batch(&ids, lifecycle) {
                vec![delete]
            } else {
                Vec::new()
            });
        }
        if self.item_access(id) == ItemAccess::Denied {
            return Ok(Vec::new());
        }
        let editable = self.edit_permission(id) && item.kind != Kind::Passkey;
        let mut actions = Vec::new();
        if self.permits_favorite(id) {
            actions.push(Action::Favorite);
        }
        if editable {
            actions.push(Action::Edit);
        }
        if (!item.archived || self.premium)
            && (editable
                || raw["attachments"]
                    .as_array()
                    .is_some_and(|rows| !rows.is_empty()))
        {
            actions.push(Action::Attachments);
        }
        if self.clone_permission(id) {
            actions.push(Action::Clone);
        }
        if self
            .assignment_options(&ids, &crate::assignment::Origin::Item)
            .is_ok()
        {
            actions.push(Action::AssignCollections);
        }
        if !item.trash {
            actions.push(if item.archived {
                Action::Unarchive
            } else {
                Action::Archive
            });
        }
        if item.trash && self.can_lifecycle_batch(&ids, BatchLifecycle::Restore) {
            actions.push(Action::Restore);
        }
        if self.can_lifecycle_batch(&ids, lifecycle) {
            actions.push(delete);
        }
        Ok(actions)
    }
}
