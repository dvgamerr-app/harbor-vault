//! The approval page for passkey requests that Windows passes to this application.
use super::*;
#[cfg(target_os = "windows")]
use harbor_vault::{
    passkey::{Operation, Passkey},
    passkey_provider::{self, Approval, Reply},
    server::ItemAccess,
    window_placement,
};

/// Where a new passkey goes, or which one signs in.
#[cfg(target_os = "windows")]
struct Choice {
    /// `None` saves the passkey in a new item.
    item: Option<String>,
    name: String,
    account: String,
}
#[cfg(target_os = "windows")]
#[derive(Clone, Copy, PartialEq, Eq)]
enum Stage {
    Asking,
    /// Approved, but the item also asks for Windows Hello.
    Verify,
    /// Windows Hello is open.
    Confirming,
    Confirmed,
}

#[cfg(target_os = "windows")]
pub(super) struct State {
    requests: tokio::sync::mpsc::Receiver<Approval>,
    pending: Option<Approval>,
    stage: Stage,
    choices: Vec<Choice>,
    chosen: usize,
    /// The approval page shows `pending`.
    open: bool,
    unlocked: std::sync::Arc<std::sync::atomic::AtomicBool>,
    /// The list that Windows offers, and the thread that sends it.
    published: Option<Vec<Passkey>>,
    publisher: mpsc::Sender<Vec<Passkey>>,
}
#[cfg(target_os = "windows")]
impl State {
    pub(super) fn start() -> Self {
        let (sender, requests) = tokio::sync::mpsc::channel(1);
        let unlocked = std::sync::Arc::default();
        passkey_provider::spawn(std::sync::Arc::clone(&unlocked), sender);
        let (publisher, lists) = mpsc::channel::<Vec<Passkey>>();
        std::thread::spawn(move || {
            for list in lists {
                if let Err(error) = passkey_provider::publish(&list) {
                    eprintln!("Cannot update the passkeys that Windows offers: {error:#}");
                }
            }
        });
        Self {
            requests,
            pending: None,
            stage: Stage::Asking,
            choices: vec![],
            chosen: 0,
            open: false,
            unlocked,
            published: None,
            publisher,
        }
    }
    pub(super) fn is_open(&self) -> bool {
        self.open
    }
    pub(super) fn leave(&mut self) {
        self.open = false;
    }
}

impl VaultUi {
    #[cfg(not(target_os = "windows"))]
    pub(super) fn passkey_page(&self, _cx: &mut Context<Self>) -> Option<gpui::AnyElement> {
        None
    }
}

#[cfg(target_os = "windows")]
impl VaultUi {
    pub(super) fn poll_passkey(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.passkey
            .unlocked
            .store(self.opened, std::sync::atomic::Ordering::Relaxed);
        if self.capture.confirming {
            return;
        }
        let asking = self.passkey.stage == Stage::Asking;
        if let Some(pending) = &mut self.passkey.pending {
            if self.passkey.stage == Stage::Confirming && pending.verified() {
                self.passkey.stage = Stage::Confirmed;
            }
            // Dropping the request declines it.
            if !pending.waiting() || (!asking && !self.opened) {
                self.passkey.pending = None;
                self.status =
                    "The website stopped waiting for a passkey. Start again on the website.".into();
                cx.notify();
            }
        }
        // Locking the vault puts the request back in line until the next unlock.
        if self.passkey.open && (self.passkey.pending.is_none() || !self.opened) {
            self.leave_approval(window, cx);
        }
        if self.passkey.pending.is_none()
            && let Ok(request) = self.passkey.requests.try_recv()
            && request.waiting()
        {
            self.passkey.pending = Some(request);
            self.passkey.stage = Stage::Asking;
            self.error.clear();
            if !self.opened {
                self.tray.reveal_hidden();
                window.activate_window();
                self.status =
                    "Windows is asking for a passkey. Unlock your vault to continue.".into();
            }
            cx.notify();
        }
        // A running job holds the vault.
        if !self.opened || self.backend.is_none() || self.passkey.pending.is_none() {
            return;
        }
        match self.passkey.stage {
            Stage::Asking => {
                if self.ssh_dialog_open {
                    return;
                }
                if self.approval_blocked(window, cx) {
                    self.tray.reveal_hidden();
                } else if self.find_passkey_choices(cx) {
                    self.passkey.open = true;
                    self.open_approval(window, cx);
                }
            }
            Stage::Verify => self.verify_passkey(window, cx),
            Stage::Confirming => {}
            Stage::Confirmed => self.finish_passkey(cx),
        }
    }

    /// Answers a request that the vault cannot serve, and returns whether to ask the user.
    fn find_passkey_choices(&mut self, cx: &mut Context<Self>) -> bool {
        let (Some(backend), Some(pending)) = (&self.backend, &self.passkey.pending) else {
            return false;
        };
        let question = &pending.question;
        let stored = backend.passkeys();
        let refusal = match question.operation {
            Operation::Create => {
                self.passkey.choices = std::iter::once(Choice {
                    item: None,
                    name: "New item".into(),
                    account: question.account.clone(),
                })
                .chain(
                    backend
                        .passkey_logins(&question.site)
                        .into_iter()
                        .map(|item| Choice {
                            item: Some(item.id.clone()),
                            name: item.name.clone(),
                            account: item.username.clone(),
                        }),
                )
                .collect();
                stored
                    .iter()
                    .any(|passkey| {
                        passkey.site == question.site
                            && question.credentials.contains(&passkey.credential)
                    })
                    .then_some((
                        Reply::Excluded,
                        "This vault already has a passkey for that account.",
                    ))
            }
            Operation::SignIn => {
                self.passkey.choices = stored
                    .into_iter()
                    .filter(|passkey| passkey.answers(question))
                    .map(|passkey| Choice {
                        item: Some(passkey.item),
                        name: passkey.item_name,
                        account: passkey.account,
                    })
                    .collect();
                self.passkey.choices.is_empty().then_some((
                    Reply::NotFound,
                    "This vault has no passkey for that website. To create one, register on the website.",
                ))
            }
        };
        self.passkey.chosen = 0;
        let Some((reply, message)) = refusal else {
            return true;
        };
        pending.reply(reply);
        self.passkey.pending = None;
        self.error = message.into();
        cx.notify();
        false
    }

    pub(super) fn answer_passkey(
        &mut self,
        approve: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.leave_approval(window, cx);
        if !approve || !self.opened || self.passkey.pending.is_none() {
            self.passkey.pending = None;
            self.status = "Passkey request declined.".into();
            return;
        }
        self.passkey.stage = if self.passkey_reprompts() {
            Stage::Verify
        } else {
            Stage::Confirmed
        };
    }

    /// Unlocking the vault verified the user, unless the chosen item asks for more.
    fn passkey_reprompts(&self) -> bool {
        self.passkey
            .choices
            .get(self.passkey.chosen)
            .and_then(|choice| choice.item.as_ref())
            .is_some_and(|item| {
                self.backend
                    .as_ref()
                    .is_none_or(|backend| backend.item_access(item) != ItemAccess::Allowed)
            })
    }

    /// Has Windows Hello confirm the user above the vault window.
    fn verify_passkey(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(request) = &self.passkey.pending else {
            return;
        };
        self.tray.reveal_hidden();
        match window_placement::native_handle(window) {
            Ok(handle) => {
                // A request that ended meanwhile is reported by the next poll.
                request.reply(Reply::Verify {
                    window: handle as usize,
                    account: self.passkey.choices[self.passkey.chosen].account.clone(),
                });
                self.passkey.stage = Stage::Confirming;
                self.status = "Confirm with Windows Hello to continue.".into();
            }
            Err(error) => {
                self.passkey.pending = None;
                self.error = format!("{error:#}");
            }
        }
        cx.notify();
    }

    /// Creates the passkey or signs in, now that the user is confirmed.
    fn finish_passkey(&mut self, cx: &mut Context<Self>) {
        let Some(request) = self.passkey.pending.take() else {
            return;
        };
        let item = self
            .passkey
            .choices
            .get(self.passkey.chosen)
            .and_then(|choice| choice.item.clone());
        self.start_job(
            JobKind::Passkey,
            move |backend| {
                let question = &request.question;
                let answer = match question.operation {
                    Operation::Create => backend.create_passkey(question, item.as_deref()),
                    Operation::SignIn => {
                        backend.sign_passkey(question, item.as_deref().unwrap_or_default())
                    }
                };
                let answer = match answer {
                    Ok(answer) => answer,
                    Err(error) => {
                        request.reply(Reply::Failed);
                        return Err(error);
                    }
                };
                let delivered = request.reply(Reply::Done(answer));
                if question.operation == Operation::Create && backend.is_remote() {
                    backend
                        .sync()
                        .context("The passkey was saved, but the vault did not sync")?;
                }
                anyhow::ensure!(
                    delivered,
                    "Windows ended the request before the passkey was ready"
                );
                Ok(())
            },
            cx,
        );
    }

    /// Tells Windows which passkeys to offer after a change. Locking keeps them, so that Windows
    /// can still ask to unlock the vault.
    pub(super) fn publish_passkeys(&mut self, signed_out: bool) {
        let passkeys = match &self.backend {
            Some(backend) if self.opened => backend.passkeys(),
            _ if signed_out => vec![],
            _ => return,
        };
        if self.passkey.published.as_ref() != Some(&passkeys) {
            // The thread lives as long as this window.
            let _ = self.passkey.publisher.send(passkeys.clone());
            self.passkey.published = Some(passkeys);
        }
    }

    pub(super) fn passkey_page(&self, cx: &mut Context<Self>) -> Option<gpui::AnyElement> {
        let request = self
            .passkey
            .pending
            .as_ref()
            .filter(|_| self.passkey.open)?;
        let question = &request.question;
        let mut details = vec![("Website", question.site.clone())];
        let (title, heading, account) = match question.operation {
            Operation::Create => ("Create a passkey?", "Save in", &question.account),
            Operation::SignIn => (
                "Sign in with a passkey?",
                "Passkey",
                &self.passkey.choices.first()?.account,
            ),
        };
        let choose = self.passkey.choices.len() > 1;
        if !account.is_empty() && (!choose || question.operation == Operation::Create) {
            details.push(("Account", account.clone()));
        }
        let choices = choose.then(|| self.passkey_choices(heading, cx).into_any_element());
        Some(
            self.approval_page(
                gpui_component::Icon::default().path("icons/row-key.svg"),
                title,
                "Requested through Windows".into(),
                details,
                choices,
                if self.passkey_reprompts() {
                    "This item also asks for Windows Hello. Decline if you did not just start this."
                } else {
                    "Decline if you did not just start this."
                }
                .into(),
                Self::answer_passkey,
                cx,
            )
            .into_any_element(),
        )
    }

    fn passkey_choices(&self, heading: &'static str, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .flex()
            .flex_col()
            .gap(px(design::SPACE_2))
            .child(
                div()
                    .text_size(px(design::FONT_CAPTION))
                    .text_color(rgb(MUTED))
                    .child(heading),
            )
            .child(
                div()
                    .id("passkey-choices")
                    .max_h(px(200.))
                    .overflow_y_scroll()
                    .flex()
                    .flex_col()
                    .gap(px(design::SPACE_3))
                    .children(
                        self.passkey
                            .choices
                            .iter()
                            .enumerate()
                            .map(|(index, choice)| {
                                let label = if choice.item.is_none()
                                    || choice.name.contains(&choice.account)
                                {
                                    choice.name.clone()
                                } else {
                                    format!("{} · {}", choice.name, choice.account)
                                };
                                Radio::new(("passkey-choice", index))
                                    .label(label)
                                    .checked(index == self.passkey.chosen)
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.passkey.chosen = index;
                                        cx.notify();
                                    }))
                            }),
                    ),
            )
    }
}
