//! Current-record resolution for source-desktop row Copy, independent of the drawer.
use super::*;
use crate::row_copy::Field;

impl Session {
    pub(crate) fn collect_row_copy_event(&mut self, id: &str, action: Field) -> Result<()> {
        let item = self.row_copy_item(id)?;
        let Some(event) = action.event(item.kind) else {
            return Ok(());
        };
        ensure!(
            !self.row_copy_value(id, action)?.is_empty(),
            "Copied field is no longer available"
        );
        self.append_cipher_event(event, id)
    }

    fn row_copy_item(&self, id: &str) -> Result<&Item> {
        ensure!(
            self.item_access(id) != ItemAccess::Denied,
            "Item copy access is restricted"
        );
        self.data
            .items
            .iter()
            .find(|item| item.id == id && !item.trash && !item.archived && !item.decryption_failure)
            .context("An active readable item is required")
    }

    fn row_copy_permitted(&self, id: &str, action: Field) -> bool {
        let Some(raw) = self.raw.get(id) else {
            return false;
        };
        match action {
            Field::Username | Field::SecureNote => true,
            Field::Totp => {
                permission(&raw["viewPassword"])
                    && (self.premium || raw["organizationUseTotp"].as_bool() == Some(true))
            }
            // The same values the item page hides without this permission.
            _ => permission(&raw["viewPassword"]),
        }
    }

    fn row_copy_plaintext(&self, item: &Item, action: Field) -> Result<Zeroizing<String>> {
        if matches!(action, Field::PublicKey | Field::Fingerprint) {
            let raw = self.raw.get(&item.id).context("Item no longer exists")?;
            let key = self.item_key(raw)?;
            return Ok(Zeroizing::new(field(&raw["sshKey"], action.key(), &key)?));
        }
        if action == Field::Address {
            let raw = self.raw.get(&item.id).context("Item no longer exists")?;
            let key = self.item_key(raw)?;
            let names = [
                "address1",
                "address2",
                "address3",
                "city",
                "state",
                "postalCode",
                "country",
            ];
            let mut values = Vec::with_capacity(names.len());
            for name in names {
                values.push(if raw["identity"][name].is_null() {
                    None
                } else {
                    Some(Zeroizing::new(field(&raw["identity"], name, &key)?))
                });
            }
            return Ok(crate::row_copy::identity_address(std::array::from_fn(
                |index| values[index].as_deref().map(String::as_str),
            )));
        }
        Ok(action.value(item))
    }

    pub(crate) fn row_copy_fields(&self, id: &str) -> Result<Vec<Field>> {
        Ok(self
            .row_copy_availability(id)?
            .into_iter()
            .filter(|field| field.present && field.permitted)
            .map(|field| field.field)
            .collect())
    }

    pub(crate) fn row_copy_availability(
        &self,
        id: &str,
    ) -> Result<Vec<crate::row_copy::Availability>> {
        let item = self.row_copy_item(id)?;
        let mut fields = Vec::new();
        for &action in Field::for_kind(item.kind) {
            fields.push(crate::row_copy::Availability {
                field: action,
                present: !self.row_copy_plaintext(item, action)?.is_empty(),
                permitted: self.row_copy_permitted(id, action),
            });
        }
        Ok(fields)
    }

    pub(crate) fn row_copy_value(&self, id: &str, action: Field) -> Result<Zeroizing<String>> {
        let item = self.row_copy_item(id)?;
        ensure!(
            Field::for_kind(item.kind).contains(&action) && self.row_copy_permitted(id, action),
            "Field copy access is restricted"
        );
        let value = self.row_copy_plaintext(item, action)?;
        if !value.is_empty() && action.protected() {
            ensure!(
                self.item_access(id) == ItemAccess::Allowed,
                "Verify your master password before copying this field"
            );
        }
        Ok(value)
    }
}
