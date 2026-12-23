//! PIN and Windows Hello unlock of saved server accounts: settings and lock screen.
use super::*;
use harbor_vault::{
    biometric_unlock,
    pin_unlock::{MIN_PIN_LENGTH, UnlockMode, UnlockStatus},
};

type Status = std::result::Result<UnlockStatus, String>;

pub(super) struct QuickUnlockUi {
    /// The account the two statuses describe; `None` forces a fresh read.
    account: Option<server::SavedAccount>,
    pin: Status,
    hello: Status,
    /// `None` until Windows answers.
    hello_available: Option<bool>,
    availability: Option<Receiver<Result<bool>>>,
    unlock_pin: Entity<InputState>,
    new_pin: Entity<InputState>,
    confirm_pin: Entity<InputState>,
    pin_after_restart_needs_master: bool,
    hello_after_restart_needs_master: bool,
    _subscription: Subscription,
}

fn pin_input(
    label: &'static str,
    window: &mut Window,
    cx: &mut Context<VaultUi>,
) -> Entity<InputState> {
    input(window, cx, label, true)
}

fn unlock_input(
    window: &mut Window,
    cx: &mut Context<VaultUi>,
) -> (Entity<InputState>, Subscription) {
    let state = pin_input("PIN", window, cx);
    let subscription = cx.subscribe_in(&state, window, |this, _, event, window, cx| {
        if matches!(event, InputEvent::PressEnter { .. }) {
            this.unlock_with_pin(window, cx);
        }
    });
    (state, subscription)
}

impl QuickUnlockUi {
    pub(super) fn new(window: &mut Window, cx: &mut Context<VaultUi>) -> Self {
        let (sender, availability) = mpsc::channel();
        std::thread::spawn(move || {
            // A closed window no longer needs the answer.
            let _ = sender.send(biometric_unlock::hello_available());
        });
        let (unlock_pin, subscription) = unlock_input(window, cx);
        Self {
            account: None,
            pin: Ok(UnlockStatus::Disabled),
            hello: Ok(UnlockStatus::Disabled),
            hello_available: None,
            availability: Some(availability),
            unlock_pin,
            new_pin: pin_input("New PIN", window, cx),
            confirm_pin: pin_input("Confirm PIN", window, cx),
            pin_after_restart_needs_master: true,
            hello_after_restart_needs_master: true,
            _subscription: subscription,
        }
    }

    /// Replaces the fields so undo cannot restore a PIN.
    pub(super) fn clear_inputs(&mut self, window: &mut Window, cx: &mut Context<VaultUi>) {
        (self.unlock_pin, self._subscription) = unlock_input(window, cx);
        self.new_pin = pin_input("New PIN", window, cx);
        self.confirm_pin = pin_input("Confirm PIN", window, cx);
    }

    pub(super) fn invalidate(&mut self) {
        self.account = None;
    }
}

fn mode(require_master_password: bool) -> UnlockMode {
    if require_master_password {
        UnlockMode::RequireMasterPasswordAfterRestart
    } else {
        UnlockMode::Persistent
    }
}

fn note(text: impl Into<SharedString>) -> gpui::Div {
    div()
        .text_size(px(design::FONT_BODY))
        .text_color(rgb(MUTED))
        .child(text.into())
}

fn warning(text: impl Into<SharedString>) -> gpui::Div {
    div()
        .text_size(px(design::FONT_BODY))
        .text_color(rgb(0xa13333))
        .child(text.into())
}

impl VaultUi {
    /// The open server account, or the saved account the lock screen is asking for.
    fn quick_unlock_target(&self, cx: &App) -> Option<server::SavedAccount> {
        if self.opened {
            return match self.backend.as_ref()?.active_account() {
                Ok(ActiveAccount::Saved(account)) => Some(account),
                _ => None,
            };
        }
        if !self.server_mode
            || self.auth_route != AuthRoute::Credentials
            || self.login_step.is_some()
        {
            return None;
        }
        let endpoints = server::Endpoints::new(&self.server_address(cx)).ok()?;
        let account =
            server::SavedAccount::from_endpoints(&endpoints, self.email.read(cx).value().trim())
                .ok()?;
        (self.saved_mode || self.saved_accounts.contains(&account)).then_some(account)
    }

    pub(super) fn poll_quick_unlock(&mut self, cx: &mut Context<Self>) {
        if let Some(receiver) = &self.quick.availability {
            match receiver.try_recv() {
                Ok(result) => {
                    // A failed query hides Windows Hello, the same as an unsupported device.
                    self.quick.hello_available = Some(result.unwrap_or_else(|error| {
                        eprintln!("{error:#}");
                        false
                    }));
                    self.quick.availability = None;
                    self.notify_folder_dialog(cx);
                    cx.notify();
                }
                Err(TryRecvError::Empty) => {}
                Err(TryRecvError::Disconnected) => self.quick.availability = None,
            }
        }
        if self.job.is_some() || self.backend.is_none() {
            return;
        }
        let target = self.quick_unlock_target(cx);
        if target == self.quick.account {
            return;
        }
        if let (Some(account), Some(backend)) = (&target, &self.backend) {
            let text = |error: anyhow::Error| format!("{error:#}");
            self.quick.pin = backend
                .pin_status(&account.address, &account.email)
                .map_err(text);
            self.quick.hello = backend
                .hello_status(&account.address, &account.email)
                .map_err(text);
        }
        self.quick.account = target;
        self.notify_folder_dialog(cx);
        cx.notify();
    }

    fn start_quick_unlock(
        &mut self,
        operation: impl FnOnce(&mut DesktopVault, &server::SavedAccount) -> Result<()> + Send + 'static,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.job.is_some() || self.opened {
            return;
        }
        let Some(account) = self
            .quick_unlock_target(cx)
            .filter(|account| self.quick.account.as_ref() == Some(account))
        else {
            return;
        };
        self.restore_pending = false;
        self.clear_passwords(window, cx);
        self.saved_mode = true;
        // The same job kind as a master password unlock of the saved vault runs the same
        // follow-up: shared unlock, agent, notifications and session settings.
        self.start_job(
            JobKind::UnlockSaved,
            move |backend| operation(backend, &account),
            cx,
        );
    }

    fn unlock_with_pin(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !matches!(self.quick.pin, Ok(UnlockStatus::Available(_))) {
            return;
        }
        let pin = Zeroizing::new(self.quick.unlock_pin.read(cx).value().to_string());
        if pin.is_empty() {
            self.error = "Enter your PIN.".into();
            cx.notify();
            return;
        }
        self.start_quick_unlock(
            move |backend, account| backend.unlock_with_pin(&account.address, &account.email, &pin),
            window,
            cx,
        );
    }

    fn unlock_with_hello(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !matches!(self.quick.hello, Ok(UnlockStatus::Available(_))) {
            return;
        }
        self.start_quick_unlock(
            |backend, account| backend.unlock_with_hello(&account.address, &account.email),
            window,
            cx,
        );
    }

    /// Lock screen controls; the master password field stays beside them.
    pub(super) fn quick_unlock_controls(&self, cx: &mut Context<Self>) -> Option<gpui::Div> {
        let view = div().flex().flex_col().gap(px(design::SPACE_2));
        if self.quick.account.is_none() || self.quick.account != self.quick_unlock_target(cx) {
            return None;
        }
        let busy = self.job.is_some();
        let hello = self.quick.hello_available == Some(true);
        let needs_master =
            |status: &Status| matches!(status, Ok(UnlockStatus::NeedsMasterPassword(_)));
        let unreadable = |name: &str, status: &Status| {
            status.as_ref().err().map(|error| {
                warning(format!(
                    "{name} unlock is unavailable: {error}. Unlock with your master password, then turn it off in Settings > Security."
                ))
            })
        };
        Some(
            view.when(
                matches!(self.quick.pin, Ok(UnlockStatus::Available(_))),
                |view| {
                    view.child(field("PIN", &self.quick.unlock_pin, busy))
                        .child(
                            action("unlock-pin", "Unlock with PIN")
                                .disabled(busy)
                                .on_click(cx.listener(|this, _, window, cx| {
                                    this.unlock_with_pin(window, cx)
                                })),
                        )
                },
            )
            .when(
                hello && matches!(self.quick.hello, Ok(UnlockStatus::Available(_))),
                |view| {
                    view.child(
                        action("unlock-hello", "Unlock with Windows Hello")
                            .disabled(busy)
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.unlock_with_hello(window, cx)
                            })),
                    )
                },
            )
            .when(needs_master(&self.quick.pin), |view| {
                view.child(note(
                    "Enter your master password once to use your PIN again after the restart.",
                ))
            })
            .when(hello && needs_master(&self.quick.hello), |view| {
                view.child(note(
                    "Enter your master password once to use Windows Hello again after the restart.",
                ))
            })
            .children(unreadable("PIN", &self.quick.pin))
            .children(unreadable("Windows Hello", &self.quick.hello)),
        )
    }

    fn enable_pin(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.opened || self.job.is_some() {
            return;
        }
        let pin = Zeroizing::new(self.quick.new_pin.read(cx).value().to_string());
        let confirmation = Zeroizing::new(self.quick.confirm_pin.read(cx).value().to_string());
        let problem = if pin.chars().count() < MIN_PIN_LENGTH {
            Some(format!(
                "Use at least {MIN_PIN_LENGTH} characters for your PIN."
            ))
        } else if *pin != *confirmation {
            Some("PINs do not match.".into())
        } else {
            None
        };
        if let Some(problem) = problem {
            self.error = problem;
            self.status.clear();
            self.notify_folder_dialog(cx);
            cx.notify();
            return;
        }
        self.quick.clear_inputs(window, cx);
        let mode = mode(self.quick.pin_after_restart_needs_master);
        self.start_job(
            JobKind::QuickUnlockSetup,
            move |backend| backend.enable_pin(&pin, mode),
            cx,
        );
    }

    fn change_quick_unlock(
        &mut self,
        operation: impl FnOnce(&mut DesktopVault) -> Result<()> + Send + 'static,
        cx: &mut Context<Self>,
    ) {
        if !self.opened || self.job.is_some() {
            return;
        }
        self.start_job(JobKind::QuickUnlockSetup, operation, cx);
    }

    /// Settings > Security for the open server account.
    pub(super) fn quick_unlock_settings(&self, cx: &mut Context<Self>) -> gpui::Div {
        let view = div().flex().flex_col().gap(px(design::SPACE_2));
        if self.quick.account.is_none() {
            return view;
        }
        let busy = self.job.is_some();
        let heading = |text: &'static str| {
            div()
                .text_size(px(design::FONT_SECTION))
                .font_weight(gpui::FontWeight::SEMIBOLD)
                .child(text)
        };
        let restart = |id: &'static str, checked: bool| {
            Checkbox::new(id)
                .min_h(px(32.))
                .items_center()
                .label("Require master password after restart")
                .checked(checked)
                .disabled(busy)
        };
        let turn_off_pin = || {
            action("disable-pin", "Turn off PIN unlock")
                .disabled(busy)
                .on_click(cx.listener(|this, _, _, cx| {
                    this.change_quick_unlock(|backend| backend.disable_pin(), cx)
                }))
        };
        let view = view.child(heading("Unlock with PIN"));
        let view = match &self.quick.pin {
            Ok(UnlockStatus::Disabled) => view
                .child(field("New PIN", &self.quick.new_pin, busy))
                .child(field("Confirm PIN", &self.quick.confirm_pin, busy))
                .child(
                    restart("pin-restart", self.quick.pin_after_restart_needs_master).on_click(
                        cx.listener(|this, checked, _, cx| {
                            this.quick.pin_after_restart_needs_master = *checked;
                            this.notify_folder_dialog(cx);
                            cx.notify();
                        }),
                    ),
                )
                .when(!self.quick.pin_after_restart_needs_master, |view| {
                    view.child(warning(
                        "Someone with access to this Windows account can copy the saved PIN data and guess a short PIN offline.",
                    ))
                })
                .child(
                    action("enable-pin", "Turn on PIN unlock")
                        .disabled(busy)
                        .on_click(
                            cx.listener(|this, _, window, cx| this.enable_pin(window, cx)),
                        ),
                ),
            Ok(UnlockStatus::BlockedByPolicy) => view
                .child(action("enable-pin", "Turn on PIN unlock").disabled(true))
                .child(note("Your organization does not allow unlocking with a PIN.")),
            Ok(_) => view.child(note("PIN unlock is on.")).child(turn_off_pin()),
            Err(error) => view.child(warning(error.clone())).child(turn_off_pin()),
        };
        let available = self.quick.hello_available == Some(true);
        // Without Windows Hello there is nothing to offer, but saved data can still be removed.
        if !available && matches!(self.quick.hello, Ok(UnlockStatus::Disabled)) {
            return view;
        }
        let turn_off_hello = || {
            action("disable-hello", "Turn off Windows Hello unlock")
                .disabled(busy)
                .on_click(cx.listener(|this, _, _, cx| {
                    this.change_quick_unlock(|backend| backend.disable_hello(), cx)
                }))
        };
        let view = view.child(heading("Unlock with Windows Hello"));
        match &self.quick.hello {
            Ok(UnlockStatus::Disabled) => view
                .child(
                    restart("hello-restart", self.quick.hello_after_restart_needs_master).on_click(
                        cx.listener(|this, checked, _, cx| {
                            this.quick.hello_after_restart_needs_master = *checked;
                            this.notify_folder_dialog(cx);
                            cx.notify();
                        }),
                    ),
                )
                .child(
                    action("enable-hello", "Turn on Windows Hello unlock")
                        .disabled(busy)
                        .on_click(cx.listener(|this, _, _, cx| {
                            let mode = mode(this.quick.hello_after_restart_needs_master);
                            this.change_quick_unlock(move |backend| backend.enable_hello(mode), cx)
                        })),
                ),
            Ok(UnlockStatus::BlockedByPolicy) => view
                .child(action("enable-hello", "Turn on Windows Hello unlock").disabled(true))
                .child(note("Your organization does not allow this unlock method.")),
            Ok(_) => view
                .child(note("Windows Hello unlock is on."))
                .child(turn_off_hello()),
            Err(error) => view.child(warning(error.clone())).child(turn_off_hello()),
        }
    }
}
