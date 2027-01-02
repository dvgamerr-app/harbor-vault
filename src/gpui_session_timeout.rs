//! Session timeout settings, system lock/sleep/idle events and what a timeout does.
use super::*;
use harbor_vault::locale::{tr, tr_message};
use harbor_vault::trf;
use harbor_vault::{
    desktop::{Expired, SessionFocus},
    session_timeout::{Effective, Preference, Timeout, TimeoutAction},
    system_events::{self, SystemEvent},
};
use std::sync::mpsc::TryRecvError;

pub(super) struct TimeoutUi {
    /// The open account's effective settings; `None` while nothing is unlocked.
    effective: Option<Effective>,
    account: Option<ActiveAccount>,
    choice: Entity<SelectState<Vec<FormChoice>>>,
    action: Entity<SelectState<Vec<FormChoice>>>,
    hours: Entity<InputState>,
    minutes: Entity<InputState>,
    custom_open: bool,
    /// A choice of Never or Log out awaiting confirmation.
    pending: Option<Preference>,
    /// A system event ended the session, but the lock has to wait.
    event_due: bool,
    monitor: Option<system_events::Monitor>,
    monitor_notice: String,
    settings_notice: String,
    /// Locked accounts still to be signed out once the backend is free.
    sign_out: Vec<server::SavedAccount>,
    _subscriptions: Vec<Subscription>,
}

impl TimeoutUi {
    pub(super) fn new(window: &mut Window, cx: &mut Context<VaultUi>) -> Self {
        let choice = cx.new(|cx| SelectState::new(Vec::<FormChoice>::new(), None, window, cx));
        let action = cx.new(|cx| SelectState::new(Vec::<FormChoice>::new(), None, window, cx));
        let hours = digits_input(window, cx, tr("Hours"));
        let minutes = digits_input(window, cx, tr("Minutes"));
        let mut subscriptions = vec![
            cx.subscribe_in(&choice, window, |this, _, event, window, cx| {
                if let gpui_component::select::SelectEvent::Confirm(Some(value)) = event {
                    this.change_timeout(value, window, cx);
                }
            }),
            cx.subscribe_in(&action, window, |this, _, event, window, cx| {
                if let gpui_component::select::SelectEvent::Confirm(Some(value)) = event {
                    this.change_timeout_action(value, window, cx);
                }
            }),
        ];
        for state in [&hours, &minutes] {
            subscriptions.push(
                cx.subscribe_in(state, window, |this, _, event, window, cx| {
                    if matches!(event, InputEvent::Change) {
                        this.save_custom_timeout(window, cx);
                    }
                }),
            );
        }
        let (monitor, monitor_notice) = match system_events::start() {
            Ok(monitor) => (Some(monitor), String::new()),
            Err(error) => (
                None,
                trf!("System lock, sleep and idle timeouts are unavailable: {error:#}"),
            ),
        };
        Self {
            effective: None,
            account: None,
            choice,
            action,
            hours,
            minutes,
            custom_open: false,
            pending: None,
            event_due: false,
            monitor,
            monitor_notice,
            settings_notice: String::new(),
            sign_out: Vec::new(),
            _subscriptions: subscriptions,
        }
    }

    pub(super) fn notices(&self) -> impl Iterator<Item = &String> {
        [&self.monitor_notice, &self.settings_notice]
            .into_iter()
            .filter(|notice| !notice.is_empty())
    }

    /// Forgets the open account's settings when its view is cleared.
    pub(super) fn reset(&mut self) {
        self.effective = None;
        self.account = None;
        self.custom_open = false;
        self.pending = None;
        self.event_due = false;
        self.settings_notice.clear();
    }

    fn applied(&self) -> Preference {
        self.effective.as_ref().map_or_else(
            || Preference {
                timeout: Timeout::default(),
                action: TimeoutAction::default(),
            },
            |effective| Preference {
                timeout: effective.timeout,
                action: effective.action,
            },
        )
    }
}

fn action_value(action: TimeoutAction) -> &'static str {
    match action {
        TimeoutAction::Lock => "lock",
        TimeoutAction::LogOut => "log-out",
    }
}

fn choice_of(value: impl Into<SharedString>, label: impl Into<SharedString>) -> FormChoice {
    FormChoice {
        value: value.into(),
        label: label.into(),
    }
}

impl VaultUi {
    /// Re-reads the open account's settings; organization policy can change with any Sync.
    pub(super) fn refresh_timeout(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(backend) = &self.backend else {
            return;
        };
        let account = backend.active_account().ok();
        let effective = match backend.session_timeout() {
            Ok(effective) => {
                self.timeout.settings_notice.clear();
                Some(effective)
            }
            Err(error) => {
                self.timeout.settings_notice = format!(
                    "Session settings could not be loaded; locking after 5 minutes: {error:#}"
                );
                None
            }
        };
        if account == self.timeout.account && effective == self.timeout.effective {
            return;
        }
        if account != self.timeout.account {
            self.timeout.custom_open = false;
        }
        self.timeout.account = account;
        self.timeout.effective = effective;
        self.reset_timeout_controls(window, cx);
    }

    /// Shows what currently applies, discarding any unconfirmed choice.
    pub(super) fn reset_timeout_controls(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.timeout.pending = None;
        let Some(effective) = self.timeout.effective.clone() else {
            return;
        };
        let mut timeouts = effective.timeouts.clone();
        // An older "Immediately" choice is no longer offered but is kept.
        if effective.timeout == Timeout::Minutes(0) {
            timeouts.insert(0, effective.timeout);
        }
        let custom = self.timeout.custom_open || !timeouts.contains(&effective.timeout);
        self.timeout.custom_open = custom && effective.custom_allowed;
        let mut choices = timeouts
            .iter()
            .map(|timeout| choice_of(timeout.label(), tr_message(&timeout.label())))
            .collect::<Vec<_>>();
        if effective.custom_allowed {
            choices.push(choice_of("custom", tr("Custom")));
        }
        let selected = SharedString::from(if self.timeout.custom_open {
            "custom".into()
        } else {
            effective.timeout.label()
        });
        self.timeout.choice.update(cx, |state, cx| {
            state.set_items(choices, window, cx);
            state.set_selected_value(&selected, window, cx);
        });
        let actions = effective
            .actions
            .iter()
            .map(|action| {
                choice_of(
                    action_value(*action),
                    match action {
                        TimeoutAction::Lock => tr("Lock"),
                        TimeoutAction::LogOut => tr("Log out"),
                    },
                )
            })
            .collect::<Vec<_>>();
        self.timeout.action.update(cx, |state, cx| {
            state.set_items(actions, window, cx);
            state.set_selected_value(
                &SharedString::from(action_value(effective.action)),
                window,
                cx,
            );
        });
        // Rewriting the fields while they are being typed in would change the entry.
        let typed = Timeout::custom(
            self.timeout.hours.read(cx).value().as_ref(),
            self.timeout.minutes.read(cx).value().as_ref(),
        );
        if typed.ok() != Some(effective.timeout) {
            self.fill_custom_timeout(effective.timeout, window, cx);
        }
        self.notify_folder_dialog(cx);
        cx.notify();
    }

    fn fill_custom_timeout(
        &mut self,
        timeout: Timeout,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        // Zero is not a valid entry, so a choice without minutes starts from the usual five.
        let (hours, minutes) = match timeout {
            Timeout::Minutes(_) => timeout,
            _ => Timeout::Minutes(
                self.timeout
                    .effective
                    .as_ref()
                    .and_then(|effective| effective.custom_max_minutes)
                    .map_or(5, |max| max.clamp(1, 5)),
            ),
        }
        .parts();
        self.timeout.hours.update(cx, |state, cx| {
            state.set_value(hours.to_string(), window, cx)
        });
        self.timeout.minutes.update(cx, |state, cx| {
            state.set_value(minutes.to_string(), window, cx)
        });
    }

    fn change_timeout(
        &mut self,
        value: &SharedString,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !self.opened || self.job.is_some() {
            return;
        }
        let applied = self.timeout.applied();
        if value.as_ref() == "custom" {
            self.timeout.custom_open = true;
            self.timeout.pending = None;
            self.fill_custom_timeout(applied.timeout, window, cx);
        } else if let Some(timeout) = self.timeout.effective.as_ref().and_then(|effective| {
            std::iter::once(&effective.timeout)
                .chain(&effective.timeouts)
                .find(|timeout| timeout.label() == value.as_ref())
                .copied()
        }) {
            self.timeout.custom_open = false;
            self.request_timeout(Preference { timeout, ..applied }, window, cx);
        }
        self.notify_folder_dialog(cx);
        cx.notify();
    }

    fn change_timeout_action(
        &mut self,
        value: &SharedString,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !self.opened || self.job.is_some() {
            return;
        }
        let action = if value.as_ref() == action_value(TimeoutAction::LogOut) {
            TimeoutAction::LogOut
        } else {
            TimeoutAction::Lock
        };
        let applied = self.timeout.applied();
        self.request_timeout(Preference { action, ..applied }, window, cx);
    }

    fn save_custom_timeout(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.timeout.custom_open || !self.opened || self.job.is_some() {
            return;
        }
        self.last_input = Instant::now();
        match Timeout::custom(
            self.timeout.hours.read(cx).value().as_ref(),
            self.timeout.minutes.read(cx).value().as_ref(),
        ) {
            Ok(timeout) => {
                let applied = self.timeout.applied();
                self.request_timeout(Preference { timeout, ..applied }, window, cx);
            }
            Err(error) => {
                self.error = format!("Session timeout not changed: {error}");
                self.status.clear();
                self.notify_folder_dialog(cx);
                cx.notify();
            }
        }
    }

    fn request_timeout(&mut self, choice: Preference, window: &mut Window, cx: &mut Context<Self>) {
        let applied = self.timeout.applied();
        self.timeout.pending = None;
        if choice == applied {
            if self.error.starts_with("Session timeout") {
                self.error.clear();
            }
        } else if (choice.timeout == Timeout::Never && applied.timeout != Timeout::Never)
            || (choice.action == TimeoutAction::LogOut && applied.action != TimeoutAction::LogOut)
        {
            self.timeout.pending = Some(choice);
        } else {
            self.commit_timeout(choice, window, cx);
        }
        self.notify_folder_dialog(cx);
        cx.notify();
    }

    fn commit_timeout(&mut self, choice: Preference, window: &mut Window, cx: &mut Context<Self>) {
        let result = (|| -> Result<Effective> {
            anyhow::ensure!(
                self.opened && self.job.is_none(),
                "Unlock the vault before changing it"
            );
            let backend = self.backend.as_ref().context("Vault is unavailable")?;
            if choice.timeout != Timeout::Minutes(0) {
                return backend.save_session_timeout(choice);
            }
            // "Immediately" is not offered, so only the action can change while it is kept.
            anyhow::ensure!(
                backend.session_timeout()?.actions.contains(&choice.action),
                "This session timeout action is not allowed for this account"
            );
            harbor_vault::session_timeout::save_preference(
                &self.path,
                &backend.active_account()?,
                choice,
            )?;
            backend.session_timeout()
        })();
        match result {
            Ok(effective) => {
                self.timeout.effective = Some(effective);
                self.last_input = Instant::now();
                self.error.clear();
                self.status = "Session timeout saved on this device.".into();
                self.reset_timeout_controls(window, cx);
            }
            Err(error) => {
                self.status.clear();
                let limit = self
                    .timeout
                    .effective
                    .as_ref()
                    .and_then(|effective| effective.custom_max_minutes)
                    .map(|max| trf!(" (your organization allows at most {max} minutes)"))
                    .unwrap_or_default();
                self.error = format!("Session timeout was not saved: {error:#}{limit}");
                if !self.timeout.custom_open {
                    self.reset_timeout_controls(window, cx);
                }
            }
        }
    }

    pub(super) fn timeout_settings(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let busy = self.job.is_some();
        let effective = self.timeout.effective.as_ref();
        let choice = self.timeout.choice.clone();
        let action_state = self.timeout.action.clone();
        div()
            .flex()
            .flex_col()
            .gap(px(design::SPACE_4))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(design::SPACE_2))
                    .child(field_label(tr("Session timeout")).on_mouse_down(
                        gpui::MouseButton::Left,
                        move |_, window, cx| {
                            choice.update(cx, |state, cx| state.focus(window, cx))
                        },
                    ))
                    .child(
                        select_input(&self.timeout.choice)
                            .w_full()
                            .disabled(busy || effective.is_none()),
                    ),
            )
            .when(self.timeout.custom_open, |view| {
                view.child(
                    div()
                        .flex()
                        .gap(px(design::SPACE_4))
                        .child(div().flex_1().min_w_0().flex().flex_col().child(number_field(
                            tr("Hours"),
                            &self.timeout.hours,
                            0,
                            0..=9999,
                            busy,
                        )))
                        .child(div().flex_1().min_w_0().flex().flex_col().child(number_field(
                            tr("Minutes"),
                            &self.timeout.minutes,
                            0,
                            0..=59,
                            busy,
                        ))),
                )
            })
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(design::SPACE_2))
                    .child(field_label(tr("Session timeout action")).on_mouse_down(
                        gpui::MouseButton::Left,
                        move |_, window, cx| {
                            action_state.update(cx, |state, cx| state.focus(window, cx))
                        },
                    ))
                    .child(
                        select_input(&self.timeout.action).w_full().disabled(
                            busy || effective.is_none_or(|effective| effective.actions.len() < 2),
                        ),
                    ),
            )
            .when_some(self.timeout.pending, |view, pending| {
                let warning = if pending.action == TimeoutAction::LogOut {
                    tr("Log out removes this account's saved data from this device when the session times out. You must then sign in online again.")
                } else {
                    tr("Never keeps the vault unlocked until you lock it or close the application.")
                };
                view.child(
                    div()
                        .text_size(px(design::FONT_BODY))
                        .text_color(rgb(0xa13333))
                        .child(warning),
                )
                .child(
                    div()
                        .flex()
                        .gap(px(design::SPACE_2))
                        .child(
                            danger_action("confirm-timeout", tr("Confirm"))
                                .disabled(busy)
                                .on_click(cx.listener(|this, _, window, cx| {
                                    if let Some(choice) = this.timeout.pending.take() {
                                        this.commit_timeout(choice, window, cx);
                                        this.notify_folder_dialog(cx);
                                        cx.notify();
                                    }
                                })),
                        )
                        .child(action("cancel-timeout", tr("Keep current")).on_click(cx.listener(
                            |this, _, window, cx| {
                                this.timeout.custom_open = false;
                                this.reset_timeout_controls(window, cx);
                            },
                        ))),
                )
            })
            .when(effective.is_some_and(|effective| effective.managed), |view| {
                view.child(
                    div()
                        .text_size(px(design::FONT_BODY))
                        .text_color(rgb(MUTED))
                        .child(tr("Session timeout is managed by your organization.")),
                )
            })
            .child(
                div()
                    .text_size(px(design::FONT_BODY))
                    .text_color(rgb(MUTED))
                    .child(tr("Ctrl / Cmd + L locks immediately. A timeout in minutes waits until the application is no longer focused. On system idle locks after 5 minutes without keyboard or mouse input on this computer.")),
            )
    }

    /// Times out the open and the inactive accounts, from the idle timer and system events.
    pub(super) fn poll_timeout(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        #[cfg(target_os = "windows")]
        let shared_waiting = self
            .job
            .as_ref()
            .is_some_and(|job| matches!(job.kind, JobKind::SharedApply));
        #[cfg(not(target_os = "windows"))]
        let shared_waiting = false;
        let mut events = Vec::<SystemEvent>::new();
        // Events stay queued while a shared unlock is being applied.
        if !shared_waiting && let Some(monitor) = &self.timeout.monitor {
            loop {
                match monitor.events().try_recv() {
                    Ok(event) => events.push(event),
                    Err(TryRecvError::Empty) => break,
                    Err(TryRecvError::Disconnected) => {
                        self.timeout.monitor_notice =
                            "System lock, sleep and idle detection stopped.".into();
                        self.timeout.monitor = None;
                        cx.notify();
                        break;
                    }
                }
            }
        }
        let mut applied = self.timeout.applied();
        if self.timeout.monitor.is_none()
            && matches!(
                applied.timeout,
                Timeout::OnIdle | Timeout::OnSleep | Timeout::OnLocked
            )
        {
            // Without system events these would never lock.
            applied.timeout = Timeout::default();
        }
        if events
            .iter()
            .any(|&event| applied.timeout.triggered_by(event))
        {
            self.timeout.event_due = true;
        }
        let returned = applied.timeout == Timeout::OnIdle
            && system_events::idle_duration().is_ok_and(|idle| idle < system_events::IDLE_AFTER);
        if returned || !self.opened && self.job.is_none() {
            self.timeout.event_due = false;
        }
        let due = applied
            .timeout
            .expired(self.last_input.elapsed(), window.is_window_active())
            || self.timeout.event_due;
        if due
            && !shared_waiting
            && self
                .sharing_suppressed_until
                .is_none_or(|until| until <= Instant::now())
            && (self.opened || self.job.as_ref().is_some_and(|job| !job.cancelled))
        {
            self.timeout.event_due = false;
            match (applied.action, self.timeout.account.clone()) {
                (TimeoutAction::LogOut, Some(ActiveAccount::Saved(account))) => self.end_session(
                    account,
                    tr("Signed out because the session timed out."),
                    |backend| backend.run_timeout_action().map(drop),
                    window,
                    cx,
                ),
                _ => self.lock(window, cx),
            }
        }
        let now = Instant::now();
        let focus = if window.is_window_active() {
            SessionFocus::Focused
        } else {
            SessionFocus::Unfocused
        };
        let mut expired = self.account_sessions.expire_sessions(now, focus);
        for event in events {
            expired.extend(self.account_sessions.expire_on(event, now));
        }
        self.expire_inactive(expired, cx);
        self.run_queued_sign_outs(cx);
    }

    pub(super) fn expire_inactive(&mut self, expired: Vec<Expired>, cx: &mut Context<Self>) {
        if expired.is_empty() {
            return;
        }
        for Expired { account, action } in expired {
            let ActiveAccount::Saved(saved) = &account else {
                continue;
            };
            #[cfg(target_os = "windows")]
            if let Some(runtime) = &self.sharing
                && let Err(error) = runtime.control().expired(saved)
            {
                self.sharing_notice = format!("Cannot announce expired account Lock: {error:#}");
            }
            if action == TimeoutAction::LogOut {
                self.timeout.sign_out.push(saved.clone());
            }
        }
        self.refresh_accounts();
        cx.notify();
    }

    /// Signs the open account out: on a worker when the backend is free, and otherwise by
    /// locking now and removing its saved data as soon as the running worker returns it.
    pub(super) fn end_session(
        &mut self,
        account: server::SavedAccount,
        notice: &str,
        operation: impl FnOnce(&mut DesktopVault) -> Result<()> + Send + 'static,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.job.is_none() && self.opened && self.backend.is_some() {
            // Hides the vault without locking the backend, which still has to sign out.
            self.reset_session_view(SessionReset::Navigation, window, cx);
            self.start_job(JobKind::SignOut, operation, cx);
        } else {
            self.lock(window, cx);
            self.timeout.sign_out.push(account);
        }
        self.session_notice = notice.into();
        cx.notify();
    }

    fn run_queued_sign_outs(&mut self, cx: &mut Context<Self>) {
        if self.job.is_some() {
            return;
        }
        let Some(backend) = &mut self.backend else {
            return;
        };
        let Some(account) = self.timeout.sign_out.pop() else {
            return;
        };
        let selected = backend.selected_account() == Some(ActiveAccount::Saved(account.clone()));
        match backend.sign_out_inactive(&account) {
            Ok(()) => {
                if let Some(notice) = backend.take_preference_notice() {
                    self.preference_notice = notice;
                }
                if selected && !self.opened {
                    self.restore_pending = true;
                    self.saved_mode = false;
                    self.forget_agent_keys();
                }
            }
            Err(error) => {
                self.session_notice = format!(
                    "{} was locked but could not be signed out: {error:#}",
                    account.email
                );
            }
        }
        self.refresh_accounts();
        cx.notify();
    }
}
