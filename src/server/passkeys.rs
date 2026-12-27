use super::*;
use crate::passkey::{self, Passkey, Question};

/// A passkey that was just saved, for taking it back.
pub(crate) struct Created {
    /// The login that got it; `None` for a new item.
    login: Option<String>,
    /// The item as the server returned it.
    saved: Value,
}

impl Session {
    /// The active passkeys that this account may use. Like the reference client, each login offers
    /// its first one.
    pub(crate) fn passkeys(&self) -> Vec<Passkey> {
        self.data
            .items
            .iter()
            .filter(|item| {
                item.kind == Kind::Login
                    && !item.trash
                    && !item.archived
                    && self.item_access(&item.id) != ItemAccess::Denied
            })
            .filter_map(|item| {
                let raw = self.raw.get(&item.id)?;
                let row = raw["login"]["fido2Credentials"].as_array()?.first()?;
                if !permission(&raw["viewPassword"]) {
                    return None;
                }
                let read = self
                    .item_key(raw)
                    .and_then(|key| Passkey::from_login(item, |name| field(row, name, &key)));
                read.map_err(|error| eprintln!("Skipped an unreadable passkey: {error:#}"))
                    .ok()
            })
            .collect()
    }

    /// Whether a passkey may be added to this login; it never replaces an existing one.
    pub(crate) fn accepts_passkey(&self, item: &Item) -> bool {
        item.kind == Kind::Login
            && !item.trash
            && !item.archived
            && self.item_access(&item.id) != ItemAccess::Denied
            && self.edit_permission(&item.id)
            && self.raw.get(&item.id).is_some_and(|raw| {
                permission(&raw["viewPassword"])
                    && raw["login"]["fido2Credentials"]
                        .as_array()
                        .is_none_or(Vec::is_empty)
            })
    }

    /// Saves a new passkey on the server, in `login` or in a new personal login. The caller syncs.
    pub(crate) fn create_passkey(
        &mut self,
        question: &Question,
        login: Option<&str>,
    ) -> Result<(Vec<u8>, Created)> {
        let (row, answer) = passkey::create_login(question)?;
        let (method, path, body) = if let Some(id) = login {
            let item = self
                .data
                .items
                .iter()
                .find(|item| item.id == id)
                .context("Item no longer exists")?;
            ensure!(
                self.accepts_passkey(item),
                "This login cannot hold a new passkey"
            );
            let raw = &self.raw[id];
            let key = self.item_key(raw)?;
            let mut body = raw.clone();
            if item.username.is_empty() {
                body["login"]["username"] = encrypt(question.account.as_bytes(), &key)?.into();
            }
            body["login"]["fido2Credentials"] = json!([sealed(&row.0, &key)?]);
            self.replace_cipher(id, body, &raw["revisionDate"])?
        } else {
            let mut item = Item::new(Kind::Login);
            item.name = if question.site_name.is_empty() {
                question.site.clone()
            } else {
                question.site_name.clone()
            };
            item.username = question.account.clone();
            item.uri = format!("https://{}", question.site);
            self.prepare_create(
                &item,
                &crate::folders::FolderChoice::Keep,
                &crate::creation::Destination::Personal,
                Some(&row.0),
            )?
        };
        let saved = self.request(method, &path, Some(&body))?;
        let login = login.map(str::to_owned);
        Ok((answer, Created { login, saved }))
    }

    /// Deletes a new passkey item, or gives the login its old contents back. The caller must not
    /// have synced since [`Self::create_passkey`], and syncs afterwards.
    pub(crate) fn undo_passkey(&mut self, created: &Created) -> Result<()> {
        if let Some(id) = &created.login {
            let body = self.raw.get(id).context("Item no longer exists")?.clone();
            let (method, path, body) =
                self.replace_cipher(id, body, &created.saved["revisionDate"])?;
            self.request(method, &path, Some(&body))?;
        } else {
            let id = created.saved["id"]
                .as_str()
                .context("The server did not name the new item")?;
            validate_identifier(id)?;
            self.request(Method::DELETE, &format!("/ciphers/{id}"), None)?;
        }
        Ok(())
    }

    /// Signs in, saving the counter first when the passkey uses one.
    pub(crate) fn sign_passkey(&mut self, question: &Question, id: &str) -> Result<Vec<u8>> {
        let stored = self
            .passkeys()
            .into_iter()
            .find(|stored| stored.item == id)
            .context("The passkey no longer exists")?;
        let raw = &self.raw[id];
        let key = self.item_key(raw)?;
        let row = &raw["login"]["fido2Credentials"][0];
        let (answer, counter) =
            passkey::sign_login(question, &stored, |name| field(row, name, &key), true)?;
        if counter != 0 {
            ensure!(
                self.edit_permission(id),
                "This item is read only, so its passkey counter cannot be saved"
            );
            let mut body = raw.clone();
            body["login"]["fido2Credentials"][0]["counter"] =
                encrypt(counter.to_string().as_bytes(), &key)?.into();
            let (method, path, body) = self.replace_cipher(id, body, &raw["revisionDate"])?;
            self.request(method, &path, Some(&body))?;
            self.sync()?;
        }
        Ok(answer)
    }

    /// `revision` is the one that the server has now.
    fn replace_cipher(
        &self,
        id: &str,
        mut body: Value,
        revision: &Value,
    ) -> Result<(Method, String, Value)> {
        let raw = &self.raw[id];
        body["lastKnownRevisionDate"] = revision.clone();
        Ok((
            Method::PUT,
            format!("/ciphers/{id}"),
            self.finish_cipher(body, Some(raw))?,
        ))
    }
}

/// Encrypts a plain passkey row; only its creation date stays readable.
pub(super) fn sealed(row: &Value, key: &[u8]) -> Result<Value> {
    let mut output = json!({});
    for (name, value) in row.as_object().context("Invalid passkey")? {
        output[name] = if name == "creationDate" {
            value.clone()
        } else {
            encrypt(value.as_str().context("Invalid passkey")?.as_bytes(), key)?.into()
        };
    }
    Ok(output)
}
