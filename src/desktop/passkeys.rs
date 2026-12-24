use super::*;
use crate::passkey::{self, Passkey, Question};
use crate::vault_transfer;

/// A passkey that was just saved, for [`DesktopVault::undo_passkey`].
pub struct CreatedPasskey(Created);
enum Created {
    /// The new item.
    Local(String),
    Server(server::passkeys::Created),
}

impl DesktopVault {
    /// The passkeys of the open vault, without their keys.
    pub fn passkeys(&self) -> Vec<Passkey> {
        match &self.opened {
            Some(OpenVault::Server(session)) => session.passkeys(),
            Some(OpenVault::Local(opened)) => opened
                .data
                .items
                .iter()
                .filter(|item| !item.trash && !item.archived && !item.decryption_failure)
                .filter_map(|item| {
                    let read = match item.kind {
                        Kind::Passkey => Passkey::from_local(item).map(Some),
                        Kind::Login => vault_transfer::passkey(item),
                        _ => return None,
                    };
                    read.map_err(|error| eprintln!("Skipped an unreadable passkey: {error:#}"))
                        .ok()?
                })
                .collect(),
            None => vec![],
        }
    }

    /// The server logins for this website that can hold a new passkey. The local vault keeps
    /// passkeys as their own items.
    pub fn passkey_logins(&self, site: &str) -> Vec<&Item> {
        let Some(OpenVault::Server(session)) = &self.opened else {
            return vec![];
        };
        let matches = |uri: &str| {
            let host = reqwest::Url::parse(uri)
                .ok()
                .filter(|url| url.has_host())
                .or_else(|| reqwest::Url::parse(&format!("https://{uri}")).ok());
            host.as_ref()
                .and_then(|url| url.host_str())
                .and_then(|host| host.strip_suffix(site))
                .is_some_and(|rest| rest.is_empty() || rest.ends_with('.'))
        };
        session
            .data
            .items
            .iter()
            .filter(|item| {
                session.accepts_passkey(item)
                    && (matches(&item.uri)
                        || item.uris.iter().flatten().any(|row| matches(&row.uri)))
            })
            .collect()
    }

    /// Creates a passkey and saves it before returning the answer for the website. A server
    /// account needs a sync afterwards.
    ///
    /// # Errors
    /// Rejects a locked vault, an invalid request and storage or server failures.
    pub fn create_passkey(
        &mut self,
        question: &Question,
        login: Option<&str>,
    ) -> Result<(Vec<u8>, CreatedPasskey)> {
        if let Some(OpenVault::Server(session)) = &mut self.opened {
            let (answer, created) = session.create_passkey(question, login)?;
            return Ok((answer, CreatedPasskey(Created::Server(created))));
        }
        let mut data = self.data()?;
        let (item, answer) = passkey::create(question)?;
        let created = CreatedPasskey(Created::Local(item.id.clone()));
        data.items.push(item);
        self.commit(data)?;
        Ok((answer, created))
    }

    /// Takes back a passkey that the website never received. Call it before anything else changes
    /// the vault; a server account needs a sync afterwards.
    ///
    /// # Errors
    /// Rejects a locked vault and storage or server failures, which leave the passkey saved.
    pub fn undo_passkey(&mut self, created: &CreatedPasskey) -> Result<()> {
        match (&created.0, &mut self.opened) {
            (Created::Server(created), Some(OpenVault::Server(session))) => {
                session.undo_passkey(created)
            }
            (Created::Local(id), Some(OpenVault::Local(_))) => {
                let mut data = self.data()?;
                data.items.retain(|item| item.id != *id);
                self.commit(data)
            }
            _ => anyhow::bail!("Unlock the vault first"),
        }
    }

    /// Signs in with the passkey of one item, saving its counter first when it uses one.
    ///
    /// # Errors
    /// Rejects a locked vault, an item without a matching passkey and storage or server failures.
    pub fn sign_passkey(&mut self, question: &Question, id: &str) -> Result<Vec<u8>> {
        let opened = match self.opened.as_mut().context("Unlock the vault first")? {
            OpenVault::Server(session) => return session.sign_passkey(question, id),
            OpenVault::Local(opened) => opened,
        };
        let mut data = opened.data.clone();
        let item = data
            .items
            .iter_mut()
            .find(|item| item.id == id && !item.trash && !item.archived)
            .context("The passkey no longer exists")?;
        let (answer, counter) = if item.kind == Kind::Passkey {
            (passkey::sign(item, question)?, item.counter)
        } else {
            vault_transfer::sign_passkey(item, question)?
        };
        if counter != 0 {
            // An ordinary save would restore the old counter of an imported login.
            Self::store_local(&self.path, opened, data)?;
        }
        Ok(answer)
    }
}
