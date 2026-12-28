//! Server push for the open account. A signal only triggers the ordinary authenticated paths.
use super::*;
use harbor_vault::locale::tr;
use harbor_vault::notifications::{Listener, Signal};

#[derive(Default)]
pub(super) struct PushUi {
    listener: Option<Listener>,
    /// The account a listener was started for; a failed start is not retried until it changes.
    account: Option<server::SavedAccount>,
    sync_pending: bool,
    approval_waiting: bool,
    error: String,
}

impl PushUi {
    pub(super) fn notices(&self) -> impl Iterator<Item = String> {
        let approval = self.approval_waiting.then(|| {
            tr("Another device asks for approval. Open Settings > Security > Review login requests.")
                .to_owned()
        });
        approval
            .into_iter()
            .chain((!self.error.is_empty()).then(|| self.error.clone()))
    }

    pub(super) fn approval_reviewed(&mut self) {
        self.approval_waiting = false;
    }
}

impl VaultUi {
    /// Keeps one listener beside the open server session.
    pub(super) fn start_push(&mut self) {
        if !self.opened || !self.remote {
            self.push = PushUi::default();
            return;
        }
        let Some(backend) = &mut self.backend else {
            return;
        };
        let Ok(ActiveAccount::Saved(account)) = backend.active_account() else {
            return;
        };
        let stopped = self
            .push
            .listener
            .as_ref()
            .is_some_and(Listener::is_stopped);
        if self.push.account.as_ref() == Some(&account) && !stopped {
            return;
        }
        self.push = PushUi {
            account: Some(account),
            ..Default::default()
        };
        match backend.start_notifications() {
            Ok(listener) => self.push.listener = Some(listener),
            Err(error) => {
                self.push.error = format!("Live updates from the server are unavailable: {error:#}")
            }
        }
    }

    pub(super) fn poll_push(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let mut log_out = false;
        while let Some(signal) = self.push.listener.as_ref().and_then(Listener::poll) {
            match signal {
                Signal::Sync => self.push.sync_pending = true,
                Signal::LogOut => log_out = true,
                // Approval always goes through the review the user opens.
                Signal::AuthRequest(_) => {
                    self.push.approval_waiting = true;
                    self.notify_folder_dialog(cx);
                    cx.notify();
                }
            }
        }
        if log_out && let Some(account) = self.push.account.clone() {
            self.end_session(
                account,
                tr("The server ended this account's session, so it was signed out on this device."),
                DesktopVault::sign_out,
                window,
                cx,
            );
            return;
        }
        if self.push.sync_pending && !self.sync_blocked(window, cx) {
            self.push.sync_pending = false;
            self.background_sync_checked = Instant::now();
            // The quiet kind: a server push must not count as user activity.
            self.start_job(JobKind::BackgroundSync, DesktopVault::sync, cx);
        }
    }
}
