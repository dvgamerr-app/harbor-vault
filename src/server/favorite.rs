//! Favorite follows source item/user-fields routes without inheriting secret proof.
use super::*;

impl Session {
    /// Reports favorite availability without granting secret or item-edit access.
    pub fn permits_favorite(&self, id: &str) -> bool {
        self.item_access(id) != ItemAccess::Denied
            && self.data.items.iter().any(|item| {
                item.id == id && !item.decryption_failure && (!item.archived || self.premium)
            })
    }

    fn prepare_favorite(&self, id: &str) -> Result<(String, Value, bool)> {
        ensure!(
            self.permits_favorite(id),
            "Favorite is unavailable for this item"
        );
        validate_identifier(id)?;
        let raw = self.raw.get(id).context("Item no longer exists")?;
        let item = self
            .data
            .items
            .iter()
            .find(|item| item.id == id)
            .context("Item no longer exists")?;
        let editable = match raw.get("edit") {
            None | Some(Value::Null) => false,
            Some(Value::Bool(value)) => *value,
            _ => anyhow::bail!("Invalid item edit permission"),
        };
        let favorite = !item.favorite;
        if !editable {
            let mut body = json!({"favorite": favorite});
            match raw.get("folderId") {
                None | Some(Value::Null) => {}
                Some(Value::String(id)) if id.is_empty() => {}
                Some(Value::String(id)) => {
                    validate_identifier(id)?;
                    body["folderId"] = id.clone().into();
                }
                _ => anyhow::bail!("Invalid item folder identifier"),
            }
            return Ok((format!("/ciphers/{id}/partial"), body, favorite));
        }
        let mut body = raw.clone();
        body["favorite"] = favorite.into();
        body["lastKnownRevisionDate"] = raw["revisionDate"].clone();
        Ok((
            format!("/ciphers/{id}"),
            self.finish_cipher(body, Some(raw))?,
            favorite,
        ))
    }

    /// Changes the favorite flag and refreshes the authoritative server snapshot.
    ///
    /// # Errors
    /// Reports invalid metadata, refused writes and post-write Sync failures.
    pub fn toggle_favorite(&mut self, id: &str) -> Result<()> {
        let (path, body, favorite) = self.prepare_favorite(id)?;
        self.request(Method::PUT, &path, Some(&body))?;
        self.sync()
            .context("Favorite was updated, but Sync failed; sync before retrying")?;
        ensure!(
            self.data
                .items
                .iter()
                .any(|item| item.id == id && item.favorite == favorite),
            "Favorite update could not be confirmed after Sync"
        );
        Ok(())
    }
}
