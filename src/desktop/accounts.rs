//! Owned inactive sessions; persistence never contains a decrypted session or key.
use super::{DesktopVault, OpenVault};
use crate::{
    account_state::{self, ActiveAccount},
    server,
    session_timeout::Timeout,
};
use anyhow::{Result, ensure};
use std::{
    fmt,
    sync::{Arc, Mutex},
    time::Instant,
};

/// Numeric idle timers retain the desktop's existing focus rule.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SessionFocus {
    Focused,
    Unfocused,
}
/// Selecting a target does not authenticate or perform a network request.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AccountSwitch {
    Unlocked,
    Locked,
    LoggedOut,
}
/// Activity transferred with a parked session; navigation does not reset its deadline.
#[derive(Clone, Copy)]
pub struct SessionActivity {
    pub idle_since: Instant,
    pub suppressed_until: Option<Instant>,
}
struct Inactive {
    identity: ActiveAccount,
    vault: OpenVault,
    online_account: Option<server::SavedAccount>,
    idle_since: Instant,
    timeout: Timeout,
    suppressed_until: Option<Instant>,
}
/// A cloneable metadata/expiry capability; it never exposes session keys or contents.
#[derive(Clone, Default)]
pub struct AccountSessions(Arc<Mutex<Vec<Inactive>>>);
impl fmt::Debug for AccountSessions {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("AccountSessions").finish_non_exhaustive()
    }
}
impl AccountSessions {
    /// Returns identities of inactive unlocked accounts, most recently left first.
    pub fn inactive_unlocked(&self) -> Vec<ActiveAccount> {
        self.0
            .lock()
            .expect("inactive session store poisoned")
            .iter()
            .map(|entry| entry.identity.clone())
            .collect()
    }
    /// Drops expired inactive sessions and returns their non-secret identities.
    pub fn expire(&self, now: Instant, focus: SessionFocus) -> Vec<ActiveAccount> {
        let mut entries = self.0.lock().expect("inactive session store poisoned");
        let mut expired = Vec::new();
        entries.retain(|entry| {
            if entry.suppressed_until.is_none_or(|until| now >= until)
                && entry.timeout.expired(
                    now.saturating_duration_since(entry.idle_since),
                    focus == SessionFocus::Focused,
                )
            {
                expired.push(entry.identity.clone());
                false
            } else {
                true
            }
        });
        expired
    }
    pub(super) fn contains(&self, identity: &ActiveAccount) -> bool {
        self.0
            .lock()
            .expect("inactive session store poisoned")
            .iter()
            .any(|entry| &entry.identity == identity)
    }
    #[cfg(target_os = "windows")]
    pub(super) fn insert_remote(
        &self,
        session: Box<server::Session>,
        online_account: Option<server::SavedAccount>,
    ) -> Result<()> {
        let identity = ActiveAccount::Saved(session.saved_account()?);
        let mut entries = self.0.lock().expect("inactive session store poisoned");
        ensure!(
            !entries.iter().any(|entry| entry.identity == identity),
            "An inactive session already exists; its key was retained"
        );
        entries.insert(
            0,
            Inactive {
                identity,
                vault: OpenVault::Server(session),
                online_account,
                idle_since: Instant::now(),
                timeout: Timeout::default(),
                suppressed_until: None,
            },
        );
        Ok(())
    }
    fn take(&self, identity: &ActiveAccount) -> Option<Inactive> {
        let mut entries = self.0.lock().expect("inactive session store poisoned");
        let at = entries
            .iter()
            .position(|entry| &entry.identity == identity)?;
        Some(entries.remove(at))
    }
    fn clear(&self) {
        self.0
            .lock()
            .expect("inactive session store poisoned")
            .clear();
    }
    #[cfg(target_os = "windows")]
    pub(super) fn check_remote_identity(
        &self,
        account: &server::SavedAccount,
        subject: &str,
    ) -> Result<bool> {
        let entries = self.0.lock().expect("inactive session store poisoned");
        let Some(entry) = entries
            .iter()
            .find(|entry| entry.identity == ActiveAccount::Saved(account.clone()))
        else {
            return Ok(false);
        };
        let OpenVault::Server(session) = &entry.vault else {
            anyhow::bail!("Inactive account has inconsistent vault identity")
        };
        ensure!(
            session.shared_subject().is_none_or(|id| id == subject),
            "Shared action belongs to another inactive account UUID"
        );
        Ok(true)
    }
    #[cfg(target_os = "windows")]
    pub(super) fn matches_remote_key(
        &self,
        account: &server::SavedAccount,
        key: &[u8],
    ) -> Result<bool> {
        let entries = self.0.lock().expect("inactive session store poisoned");
        let Some(entry) = entries
            .iter()
            .find(|entry| entry.identity == ActiveAccount::Saved(account.clone()))
        else {
            return Ok(false);
        };
        let OpenVault::Server(session) = &entry.vault else {
            anyhow::bail!("Inactive account has inconsistent vault identity")
        };
        ensure!(
            session.matches_shared_key(key),
            "Shared key differs from the inactive session; lock first"
        );
        Ok(true)
    }
    #[cfg(target_os = "windows")]
    pub(super) fn lock_remote(&self, account: &server::SavedAccount) -> bool {
        self.take(&ActiveAccount::Saved(account.clone())).is_some()
    }
    #[cfg(target_os = "windows")]
    pub(super) fn suppress_remote(&self, account: &server::SavedAccount, until: Instant) -> bool {
        let mut entries = self.0.lock().expect("inactive session store poisoned");
        let Some(entry) = entries
            .iter_mut()
            .find(|entry| entry.identity == ActiveAccount::Saved(account.clone()))
        else {
            return false;
        };
        entry.suppressed_until = Some(entry.suppressed_until.map_or(until, |old| old.max(until)));
        true
    }
}

impl DesktopVault {
    /// Provides inactive-account metadata and expiry without exposing decrypted contents.
    pub fn account_sessions(&self) -> AccountSessions {
        self.sessions.clone()
    }

    pub(super) fn check_inactive_account(&self, account: &ActiveAccount) -> Result<()> {
        ensure!(
            !self.sessions.contains(account),
            "This account is already unlocked; switch to its existing session"
        );
        if let ActiveAccount::Saved(account) = account {
            self.check_account_capacity(Some(account))?;
        }
        Ok(())
    }
    pub(super) fn check_account_capacity(
        &self,
        account: Option<&server::SavedAccount>,
    ) -> Result<()> {
        let catalog = Self::account_catalog(&self.path)?;
        let mut known = catalog.accounts;
        for identity in self.sessions.inactive_unlocked().into_iter().chain(
            self.opened
                .as_ref()
                .and_then(|_| self.active_account().ok()),
        ) {
            if let ActiveAccount::Saved(identity) = identity
                && !known.contains(&identity)
            {
                known.push(identity);
            }
        }
        ensure!(
            account.is_some_and(|account| known.contains(account))
                || (catalog.errors.is_empty() && known.len() < super::MAX_SERVER_ACCOUNTS),
            "Cannot add another account: account limit reached or saved accounts could not be validated"
        );
        Ok(())
    }
    pub(super) fn set_opened(&mut self, opened: OpenVault) -> Result<()> {
        let identity = match &opened {
            OpenVault::Local(_) => ActiveAccount::Local {},
            OpenVault::Server(session) => ActiveAccount::Saved(session.saved_account()?),
        };
        self.check_inactive_account(&identity)?;
        self.selected = Some(identity);
        self.opened = Some(opened);
        Ok(())
    }
    pub(super) fn select_saved_account(&mut self, account: server::SavedAccount) -> Result<()> {
        let identity = ActiveAccount::Saved(account);
        self.check_inactive_account(&identity)?;
        self.selected = Some(identity);
        Ok(())
    }
    /// Moves the active session into memory and selects an existing unlocked target if available.
    /// # Errors
    /// Rejects invalid identity/settings or ambiguous saved metadata before moving the active key.
    pub fn switch_account(
        &mut self,
        target: Option<&ActiveAccount>,
        idle_since: Instant,
    ) -> Result<AccountSwitch> {
        self.switch_account_with_activity(
            target,
            SessionActivity {
                idle_since,
                suppressed_until: None,
            },
        )
    }
    /// Selects a route while retaining the old session's idle and suppression deadlines.
    /// # Errors
    /// Reports the same identity/settings preflight failures as [`Self::switch_account`].
    pub fn switch_account_with_activity(
        &mut self,
        target: Option<&ActiveAccount>,
        activity: SessionActivity,
    ) -> Result<AccountSwitch> {
        let target = target.map(account_state::normalize).transpose()?;
        if self.opened.is_some() && target.as_ref() == Some(&self.active_account()?) {
            return Ok(AccountSwitch::Unlocked);
        }
        let status = match &target {
            Some(identity) if self.sessions.contains(identity) => AccountSwitch::Unlocked,
            Some(ActiveAccount::Local {}) if self.path.try_exists()? => AccountSwitch::Locked,
            Some(ActiveAccount::Saved(account)) => {
                let catalog = Self::known_accounts(&self.path)?;
                let known = catalog.accounts.contains(account);
                #[cfg(target_os = "windows")]
                let known = known
                    || crate::shared_unlock_account::load(
                        &self.path,
                        account,
                        &server::device_id()?,
                    )?
                    .is_some();
                if known {
                    AccountSwitch::Locked
                } else {
                    ensure!(
                        catalog.errors.is_empty(),
                        "Saved account metadata could not be validated; existing sessions were retained"
                    );
                    AccountSwitch::LoggedOut
                }
            }
            _ => AccountSwitch::LoggedOut,
        };
        let parked = if self.opened.is_some() {
            let identity = self.active_account()?;
            self.check_inactive_account(&identity)?;
            let timeout = match &identity {
                ActiveAccount::Local {} => crate::session_timeout::load(&self.path, &identity)?,
                ActiveAccount::Saved(_) => Timeout::default(),
            };
            Some((identity, timeout))
        } else {
            None
        };
        self.cancel_signup();
        self.cancel_password_change();
        self.cancel_login();
        self.select_item(None);
        self.clear_search_cache();
        if let Some((identity, timeout)) = parked {
            let vault = self
                .opened
                .take()
                .expect("active session checked before moving");
            let online_account = self.online_account.take();
            self.sessions
                .0
                .lock()
                .expect("inactive session store poisoned")
                .insert(
                    0,
                    Inactive {
                        identity,
                        vault,
                        online_account,
                        idle_since: activity.idle_since,
                        timeout,
                        suppressed_until: activity.suppressed_until,
                    },
                );
        } else {
            self.online_account = None;
        }
        if let Some(target) = &target
            && let Some(mut entry) = self.sessions.take(target)
        {
            if let OpenVault::Server(session) = &mut entry.vault {
                session.select_item(None);
            }
            self.opened = Some(entry.vault);
            self.online_account = entry.online_account;
            self.remember_opened();
            return Ok(AccountSwitch::Unlocked);
        }
        self.store_active(target);
        // Expiry may remove the target while preflight reads its settings.
        Ok(if status == AccountSwitch::Unlocked {
            AccountSwitch::Locked
        } else {
            status
        })
    }
}

impl Drop for DesktopVault {
    fn drop(&mut self) {
        self.sessions.clear();
    }
}
