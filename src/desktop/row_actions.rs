use super::*;
use crate::row_actions::Action;

impl DesktopVault {
    /// Checks whether the current server item can open the attachment dialog.
    ///
    /// # Errors
    /// Rejects local/locked vaults and stale item or storage authorization.
    pub fn attachment_dialog_entitled(&self, id: &str) -> Result<bool> {
        match &self.opened {
            Some(OpenVault::Server(session)) => session.attachment_dialog_entitled(id),
            _ => anyhow::bail!("Attachments require an unlocked server account"),
        }
    }

    /// Resolves current row commands independently of secret proof.
    ///
    /// # Errors
    /// Rejects locked vaults and missing items.
    pub fn row_actions(&self, id: &str) -> Result<Vec<Action>> {
        match &self.opened {
            Some(OpenVault::Server(session)) => session.row_actions(id),
            Some(OpenVault::Local(opened)) => {
                let item = opened
                    .data
                    .items
                    .iter()
                    .find(|item| item.id == id)
                    .context("Item no longer exists")?;
                if item.decryption_failure {
                    return Ok(vec![if item.trash {
                        Action::Delete
                    } else {
                        Action::Trash
                    }]);
                }
                let mut actions = vec![Action::Favorite];
                if item.kind != Kind::Passkey {
                    actions.push(Action::Edit);
                }
                if self.can_clone(id) {
                    actions.push(Action::Clone);
                }
                if !item.trash {
                    actions.push(if item.archived {
                        Action::Unarchive
                    } else {
                        Action::Archive
                    });
                }
                if item.trash {
                    actions.push(Action::Restore);
                }
                actions.push(if item.trash {
                    Action::Delete
                } else {
                    Action::Trash
                });
                Ok(actions)
            }
            None => anyhow::bail!("Unlock the vault first"),
        }
    }
}
