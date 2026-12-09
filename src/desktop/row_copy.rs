//! Row Copy resolves current backend records instead of cached UI values.
use super::*;
use crate::row_copy::Field;
use zeroize::Zeroizing;

fn local_item<'a>(opened: &'a Unlocked, id: &str) -> Result<&'a Item> {
    opened
        .data
        .items
        .iter()
        .find(|item| item.id == id && !item.trash && !item.archived && !item.decryption_failure)
        .context("An active readable item is required")
}

fn local_value(item: &Item, action: Field) -> Result<Zeroizing<String>> {
    if matches!(action, Field::PublicKey | Field::Fingerprint) {
        return crate::vault_transfer::row_copy_ssh(item, action.key());
    }
    if action == Field::Address {
        return crate::vault_transfer::row_copy_address(item);
    }
    Ok(action.value(item))
}

impl DesktopVault {
    /// Launch reads current Login metadata independently of secret-field verification.
    pub fn row_launch_uri(&self, id: &str) -> Result<Option<Zeroizing<String>>> {
        let data = match self.opened.as_ref().context("Unlock the vault first")? {
            OpenVault::Server(session) => &session.data,
            OpenVault::Local(opened) => &opened.data,
        };
        let item = data
            .items
            .iter()
            .find(|item| item.id == id)
            .context("Item no longer exists")?;
        Ok(crate::uri_launch::first(item))
    }

    /// Availability exposes only field metadata; resolution rechecks authority on click.
    pub fn row_copy_availability(&self, id: &str) -> Result<Vec<crate::row_copy::Availability>> {
        match self.opened.as_ref().context("Unlock the vault first")? {
            OpenVault::Server(session) => session.row_copy_availability(id),
            OpenVault::Local(opened) => {
                let item = local_item(opened, id)?;
                Field::for_kind(item.kind)
                    .iter()
                    .map(|&field| {
                        Ok(crate::row_copy::Availability {
                            field,
                            present: !local_value(item, field)?.is_empty(),
                            permitted: true,
                        })
                    })
                    .collect()
            }
        }
    }

    /// Records an action only through the same field authority used by row Copy.
    pub fn collect_row_copy_event(&mut self, id: &str, action: Field) -> Result<()> {
        match self.opened.as_mut().context("Unlock the vault first")? {
            OpenVault::Server(session) => session.collect_row_copy_event(id, action),
            OpenVault::Local(opened) => {
                local_item(opened, id)?;
                Ok(())
            }
        }
    }

    /// Returns field names only; availability never authorizes the subsequent copy.
    pub fn row_copy_fields(&self, id: &str) -> Result<Vec<Field>> {
        match self.opened.as_ref().context("Unlock the vault first")? {
            OpenVault::Server(session) => session.row_copy_fields(id),
            OpenVault::Local(opened) => {
                let item = local_item(opened, id)?;
                let mut fields = Vec::new();
                for &action in Field::for_kind(item.kind) {
                    if !local_value(item, action)?.is_empty() {
                        fields.push(action);
                    }
                }
                Ok(fields)
            }
        }
    }

    /// Checks current lifecycle, permission and proof, then generates TOTP at the supplied time.
    pub fn row_copy_value(
        &self,
        id: &str,
        action: Field,
        unix_seconds: u64,
    ) -> Result<Zeroizing<String>> {
        let value = match self.opened.as_ref().context("Unlock the vault first")? {
            OpenVault::Server(session) => session.row_copy_value(id, action)?,
            OpenVault::Local(opened) => {
                let item = local_item(opened, id)?;
                ensure!(
                    Field::for_kind(item.kind).contains(&action),
                    "Field does not belong to this item type"
                );
                local_value(item, action)?
            }
        };
        if action == Field::Totp && !value.is_empty() {
            return Ok(crate::totp::generate(&value, unix_seconds)?.value);
        }
        Ok(value)
    }
}
