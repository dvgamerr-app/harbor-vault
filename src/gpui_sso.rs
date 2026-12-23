//! Native SSO browser handoff, OTP verification and authenticated account unlock.
use super::{
    AuthRoute, CancelSso, INK, JobKind, LINE, MUTED, VaultUi, action, field, input, primary_action,
};
use gpui::{Context, IntoElement, Window, div, prelude::*, px, rgb};
use gpui_component::scroll::ScrollableElement;
use gpui_component::{
    Disableable, StyledExt, WindowExt, button::ButtonVariants, checkbox::Checkbox,
    dialog::DialogButtonProps,
};
use harbor_vault::{
    design,
    login_challenge::{LoginControl, LoginStep, RememberChoice},
    sso::Step,
};
use std::sync::Arc;
use zeroize::Zeroizing;

impl VaultUi {
    pub(super) fn online_lock_card(
        &self,
        account: harbor_vault::server::SavedAccount,
        cx: &mut Context<Self>,
    ) -> gpui::AnyElement {
        let busy = self.job.is_some();
        div()
            .size_full()
            .bg(rgb(design::BACKGROUND))
            .flex()
            .items_center()
            .justify_center()
            .child(
                div()
                    .id("key-connector-lock")
                    .w(px(496.))
                    .p(px(design::SPACE_8))
                    .bg(rgb(0xffffff))
                    .border_1()
                    .border_color(rgb(LINE))
                    .rounded(px(design::PANEL_RADIUS))
                    .flex()
                    .flex_col()
                    .gap(px(design::SPACE_4))
                    .child(
                        div()
                            .text_size(px(design::FONT_TITLE))
                            .font_weight(gpui::FontWeight::SEMIBOLD)
                            .child("Harbor Vault"),
                    )
                    .child(
                        div()
                            .text_size(px(design::FONT_SUBHEADING))
                            .font_weight(gpui::FontWeight::SEMIBOLD)
                            .child("Unlock your vault"),
                    )
                    .child(account.email.clone())
                    .child("Connect to your organization to unlock. Network access is required.")
                    .child(self.quick_unlock_controls(cx))
                    .child(
                        primary_action("reconnect-key-connector", "Unlock")
                            .disabled(busy)
                            .on_click(cx.listener(move |this, _, window, cx| {
                                this.choose_saved(&account, window, cx);
                                this.online_account = Some(account.clone());
                                cx.notify();
                            })),
                    )
                    .child(
                        action("connector-another-account", "Use another account")
                            .disabled(busy)
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.clear_passwords(window, cx);
                                this.saved_mode = false;
                                this.restore_pending = false;
                                this.email.update(cx, |state, cx| {
                                    state.set_value("", window, cx);
                                    state.focus(window, cx)
                                });
                                cx.notify();
                            })),
                    )
                    .child(self.messages()),
            )
            .into_any_element()
    }
    pub(super) fn start_sso_ui(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.opened || self.job.is_some() {
            return;
        }
        let email = self.email.read(cx).value().to_string();
        let address = self.server_address(cx);
        if let Err(error) = harbor_vault::auth_help::validate_hint_email(&email)
            .and_then(|()| harbor_vault::server::Endpoints::new(&address).map(|_| ()))
        {
            self.error = error.to_string();
            self.email.update(cx, |state, cx| state.focus(window, cx));
            cx.notify();
            return;
        }
        self.clear_passwords(window, cx);
        self.restore_pending = false;
        self.saved_mode = false;
        self.server_mode = true;
        self.auth_route = AuthRoute::Sso;
        self.sso_focus.focus(window);
        let control = Arc::new(LoginControl::default());
        self.login_control = Some(control.clone());
        self.start_job(
            JobKind::SsoStart,
            move |backend| backend.start_sso(&address, &email, "", control),
            cx,
        );
    }
    pub(super) fn submit_sso(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.job.is_some() {
            return;
        }
        match self.sso_view.as_ref().map(|view| view.step) {
            Some(Step::Verification(_)) => {
                let code = Zeroizing::new(self.otp.read(cx).value().to_string());
                let remember = if self.login_remember {
                    RememberChoice::ThisDevice
                } else {
                    RememberChoice::No
                };
                let commit = Arc::new(harbor_vault::vault_transfer::TransferControl::default());
                let worker = commit.clone();
                self.start_job_result(
                    JobKind::SsoComplete,
                    Some(commit),
                    move |backend| {
                        backend
                            .complete_sso_controlled(&code, remember, &worker)
                            .map(|()| None)
                    },
                    cx,
                );
            }
            Some(Step::MasterPassword) => {
                let password = Zeroizing::new(self.master.read(cx).value().to_string());
                let commit = Arc::new(harbor_vault::vault_transfer::TransferControl::default());
                let worker = commit.clone();
                self.start_job_result(
                    JobKind::SsoUnlock,
                    Some(commit),
                    move |backend| {
                        backend
                            .unlock_sso_controlled(&password, &worker)
                            .map(|()| None)
                    },
                    cx,
                );
            }
            Some(Step::Browser) => self.reopen_sso(cx),
            Some(Step::SetMasterPassword) => self.submit_initial_password(window, cx),
            Some(Step::TdeRegistration) => {
                match self
                    .sso_view
                    .as_ref()
                    .and_then(|view| view.tde_registration)
                {
                    Some(harbor_vault::sso::TdeRegistrationStep::Loading) => self.start_job(
                        JobKind::SsoDeviceCheck,
                        |backend| backend.load_sso_tde_registration(),
                        cx,
                    ),
                    Some(harbor_vault::sso::TdeRegistrationStep::Ready) => {
                        let commit =
                            Arc::new(harbor_vault::vault_transfer::TransferControl::default());
                        let worker = commit.clone();
                        self.start_job_result(
                            JobKind::SsoDeviceCheck,
                            Some(commit),
                            move |backend| backend.register_sso_tde(&worker).map(|()| None),
                            cx,
                        );
                    }
                    _ => self.sso_setup_logout_warning(window, cx),
                }
            }
            Some(Step::ConnectorMigration) => {
                let leave = self
                    .sso_view
                    .as_ref()
                    .and_then(|view| view.connector_migration.as_ref())
                    .is_some_and(|view| view.confirm_leave);
                let commit = Arc::new(harbor_vault::vault_transfer::TransferControl::default());
                let worker = commit.clone();
                self.start_job_result(
                    JobKind::SsoDeviceCheck,
                    Some(commit),
                    move |backend| {
                        if leave {
                            backend.leave_sso_key_connector_organization(&worker)
                        } else {
                            backend.migrate_sso_key_connector(&worker)
                        }
                        .map(|()| None)
                    },
                    cx,
                );
            }
            Some(Step::KeyConnector) => {
                let enroll = self
                    .sso_view
                    .as_ref()
                    .is_some_and(|view| view.connector_confirmation.is_some());
                let commit = Arc::new(harbor_vault::vault_transfer::TransferControl::default());
                let worker = commit.clone();
                self.start_job_result(
                    JobKind::SsoDeviceCheck,
                    Some(commit),
                    move |backend| {
                        if enroll {
                            backend.confirm_sso_key_connector(&worker)
                        } else {
                            backend.unlock_sso_key_connector(&worker)
                        }
                        .map(|()| None)
                    },
                    cx,
                );
            }
            Some(Step::WaitingForDevice)
                if self
                    .sso_view
                    .as_ref()
                    .is_some_and(|view| view.can_retry_device_unlock) =>
            {
                self.check_sso_device(cx)
            }
            _ => {}
        }
        let _ = window;
    }
    fn reopen_sso(&self, cx: &mut Context<Self>) {
        if let Some(url) = self.sso_view.as_ref().and_then(|view| view.browser_url()) {
            cx.open_url(url);
        }
    }
    fn cancel_sso_ui(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self
            .job
            .as_ref()
            .and_then(|job| job.transfer.as_ref())
            .is_some_and(|control| !control.cancel())
        {
            self.error =
                "Wait for the account encryption update to finish before canceling.".into();
            cx.notify();
            return;
        }
        if self.job.is_none()
            && self
                .sso_view
                .as_ref()
                .is_some_and(|view| view.step == Step::TdeRegistration)
        {
            self.sso_setup_logout_warning(window, cx);
            return;
        }
        if self.job.is_none()
            && self
                .sso_view
                .as_ref()
                .and_then(|view| view.connector_migration.as_ref())
                .is_some_and(|view| view.confirm_leave && !view.leave_needs_sync)
        {
            self.migration_leave_warning(false, window, cx);
            return;
        }
        self.lock(window, cx);
        self.restore_pending = false;
        self.email.update(cx, |state, cx| state.focus(window, cx));
        cx.notify();
    }
    fn migration_leave_warning(&mut self, show: bool, window: &mut Window, cx: &mut Context<Self>) {
        if self.job.is_some() {
            return;
        }
        if let Some(backend) = &mut self.backend {
            match backend.set_sso_migration_leave(show) {
                Ok(()) => self.sso_view = backend.sso_view(),
                Err(error) => {
                    self.error = format!("{error:#}");
                    cx.notify();
                    return;
                }
            }
        }
        if show {
            let weak = cx.entity().downgrade();
            window.open_dialog(cx, move |dialog, _, _| {
                let yes = weak.clone(); let no = weak.clone();
                dialog.title("Leave organization").confirm().w(px(496.))
                    .button_props(DialogButtonProps::default().ok_text("Leave now").cancel_text("Cancel"))
                    .child(div().child("If you don't verify your organization, your access to the organization will be revoked."))
                    .on_ok(move |_,window,cx| {
                        match yes.update(cx, |this,cx|this.submit_sso(window,cx)) {
                            Ok(()) => true,
                            Err(error) => {eprintln!("Organization leave view closed: {error}"); false}
                        }
                    })
                    .on_cancel(move |_,window,cx| {
                        if let Err(error)=no.update(cx,|this,cx| {
                            if let Some(backend)=&mut this.backend {
                                if let Err(error)=backend.set_sso_migration_leave(false) {this.error=format!("{error:#}");}
                                this.sso_view=backend.sso_view();
                            }
                            this.sso_focus.focus(window);cx.notify();
                        }) {eprintln!("Organization leave view closed: {error}");}
                        true
                    })
            });
        } else {
            window.close_dialog(cx);
            self.sso_focus.focus(window);
        }
        cx.notify();
    }
    pub(super) fn apply_sso_result(
        &mut self,
        kind: JobKind,
        cancelled: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let view = self.backend.as_ref().and_then(|backend| backend.sso_view());
        let Some(view) = view else {
            self.sso_view = None;
            if self.opened {
                self.saved_mode = false;
                if self.auth_route == AuthRoute::Sso {
                    self.reset_auth_inputs(window, cx);
                    self.auth_route = AuthRoute::Credentials;
                    self.status = "Vault opened".into();
                }
                return;
            }
            if matches!(kind, JobKind::SsoResume) && !self.error.is_empty() {
                self.saved_mode = false;
            } else if matches!(kind, JobKind::SsoResume) && self.saved_mode {
                self.auth_route = AuthRoute::Credentials;
                self.status="Enter this saved account's master password. Unlock does not connect to the server.".into();
                self.master.update(cx, |state, cx| state.focus(window, cx));
                return;
            }
            if self.auth_route == AuthRoute::Sso {
                self.clear_passwords(window, cx);
                self.restore_pending = false;
                self.saved_mode = false;
                self.email.update(cx, |state, cx| state.focus(window, cx));
            }
            return;
        };
        if cancelled {
            return;
        }
        let previous = self.sso_view.as_ref().map(|view| view.step);
        if self.auth_route != AuthRoute::Sso || previous.is_none() {
            self.clear_signup_inputs(window, cx);
        }
        self.auth_route = AuthRoute::Sso;
        self.restore_pending = false;
        self.saved_mode = false;
        self.server_mode = true;
        self.email.update(cx, |state, cx| {
            state.set_value(view.email.clone(), window, cx)
        });
        if previous != Some(view.step) {
            self.otp = input(
                window,
                cx,
                "Verification code",
                view.step == Step::Verification(LoginStep::Yubikey),
            );
            self.login_remember = false;
            self.master = input(window, cx, "Master password", true);
            self.master_visible = false;
            if view.step == Step::SetMasterPassword {
                self.confirm = input(window, cx, "Confirm master password", true);
                self.signup_hint = input(window, cx, "Master password hint (optional)", false);
                self.signup_breaches = true;
                self.signup_score = None;
            }
            self.bind_auth_inputs(window, cx);
            match view.step {
                Step::Verification(LoginStep::WebAuthn) => self.sso_focus.focus(window),
                Step::Verification(_) => self.otp.update(cx, |state, cx| state.focus(window, cx)),
                Step::MasterPassword => self.master.update(cx, |state, cx| state.focus(window, cx)),
                Step::SetMasterPassword
                    if view.initial_password.as_ref().is_some_and(|view| {
                        view.step == harbor_vault::sso::InitialPasswordStep::Form
                            && view.kind != harbor_vault::sso::InitialPasswordKind::Untrusted
                    }) =>
                {
                    self.master.update(cx, |state, cx| state.focus(window, cx))
                }
                _ => self.sso_focus.focus(window),
            }
        }
        self.sso_view = Some(view);
        if self.error.is_empty()
            && self
                .sso_view
                .as_ref()
                .and_then(|view| view.initial_password.as_ref())
                .is_some_and(|view| {
                    matches!(
                        view.step,
                        harbor_vault::sso::InitialPasswordStep::Confirm(_)
                    )
                })
        {
            self.initial_password_warning(window, cx);
        }
        if matches!(kind, JobKind::SsoStart) && self.error.is_empty() {
            self.reopen_sso(cx);
            let commit = Arc::new(harbor_vault::vault_transfer::TransferControl::default());
            let worker = commit.clone();
            self.start_job_result(
                JobKind::SsoWait,
                Some(commit),
                move |backend| backend.wait_sso_controlled(&worker).map(|()| None),
                cx,
            );
        }
    }
    pub(super) fn sso_card(&self, cx: &mut Context<Self>) -> gpui::AnyElement {
        let busy = self.job.is_some();
        let step = self
            .sso_view
            .as_ref()
            .map(|view| view.step)
            .unwrap_or(Step::Browser);
        let mut card = div()
            .id("sso-login-card")
            .w(px(496.))
            .max_h_full()
            .relative()
            .track_scroll(&self.auth_scroll)
            .overflow_y_scroll()
            .vertical_scrollbar(&self.auth_scroll)
            .p(px(design::SPACE_8))
            .bg(rgb(0xffffff))
            .border_1()
            .border_color(rgb(LINE))
            .rounded(px(design::PANEL_RADIUS))
            .flex()
            .flex_col()
            .gap(px(design::SPACE_4))
            .child(
                div()
                    .text_size(px(design::FONT_TITLE))
                    .font_weight(gpui::FontWeight::SEMIBOLD)
                    .text_color(rgb(INK))
                    .child("Harbor Vault"),
            )
            .child(
                div()
                    .text_size(px(design::FONT_SUBHEADING))
                    .font_weight(gpui::FontWeight::SEMIBOLD)
                    .child(match step {
                        Step::ConnectorMigration => "Verify your organization to log in",
                        Step::MasterPassword => "Unlock your vault",
                        Step::DeviceApproval => "Device approval required",
                        Step::TdeRegistration => "Logged in!",
                        Step::WaitingForDevice
                            if self
                                .sso_view
                                .as_ref()
                                .is_some_and(|view| view.admin_request) =>
                        {
                            "Admin approval requested"
                        }
                        Step::WaitingForDevice => "Log in with device",
                        Step::KeyConnector
                            if self
                                .sso_view
                                .as_ref()
                                .is_some_and(|view| view.connector_confirmation.is_some()) =>
                        {
                            if self
                                .sso_view
                                .as_ref()
                                .and_then(|view| view.connector_confirmation.as_ref())
                                .is_some_and(|confirmation| {
                                    confirmation.organization_name.is_some()
                                })
                            {
                                "Verify your organization to log in"
                            } else {
                                "Verify your domain to log in"
                            }
                        }
                        _ => "Log in with SSO",
                    }),
            )
            .child(self.email.read(cx).value().to_string());
        match step {
            Step::Browser => {
                if self
                    .job
                    .as_ref()
                    .is_some_and(|job| matches!(job.kind, JobKind::SsoResume))
                {
                    card = card.child("Restoring your authenticated account…");
                } else {
                    card=card.child(div().text_size(px(design::FONT_BODY)).text_color(rgb(MUTED)).child("Continue logging in in your web browser. Return here after authentication."))
                .child(action("reopen-sso","Open browser again").disabled(self.sso_view.is_none()).on_click(cx.listener(|this,_,_,cx|this.reopen_sso(cx))));
                }
            }
            Step::Verification(method) => {
                card = card
                    .child(
                        div().text_size(px(design::FONT_BODY)).child(match method {
                            LoginStep::Email => self
                                .sso_view
                                .as_ref()
                                .and_then(|v| v.email_hint.as_ref())
                                .map(|hint| format!("Enter the verification code sent to {hint}."))
                                .unwrap_or_else(|| {
                                    "Enter the verification code sent to your email.".into()
                                }),
                            LoginStep::Yubikey => {
                                "Insert your YubiKey, then touch its button to enter the code."
                                    .into()
                            }
                            LoginStep::WebAuthn => {
                                "Choose Continue, then use your security key in the Windows dialog."
                                    .into()
                            }
                            _ => "Enter the verification code from your authenticator app.".into(),
                        }),
                    )
                    .when(method != LoginStep::WebAuthn, |card| {
                        card.child(field("Verification code", &self.otp, busy))
                    })
                    .child(
                        Checkbox::new("sso-remember")
                            .label("Don't ask again on this device")
                            .checked(self.login_remember)
                            .disabled(busy)
                            .on_click(cx.listener(|this, checked, _, cx| {
                                this.login_remember = *checked;
                                cx.notify();
                            })),
                    )
                    .child(
                        primary_action("complete-sso", "Continue logging in")
                            .disabled(busy)
                            .on_click(
                                cx.listener(|this, _, window, cx| this.submit_sso(window, cx)),
                            ),
                    );
                if let Some(view) = &self.sso_view {
                    for alternative in &view.methods {
                        if *alternative == method {
                            continue;
                        }
                        let alternative = *alternative;
                        let label = match alternative {
                            LoginStep::Email => "Email",
                            LoginStep::Yubikey => "YubiKey OTP",
                            LoginStep::WebAuthn => "Security key (WebAuthn)",
                            _ => "Authenticator app",
                        };
                        card = card.child(action(label, label).disabled(busy).on_click(
                            cx.listener(move |this, _, _, cx| {
                                this.start_job(
                                    JobKind::SsoSelect,
                                    move |backend| backend.select_sso_method(alternative),
                                    cx,
                                );
                            }),
                        ));
                    }
                }
                if method == LoginStep::Email {
                    card = card.child(action("resend-sso", "Resend code").disabled(busy).on_click(
                        cx.listener(|this, _, _, cx| {
                            this.start_job(JobKind::SsoResend, |backend| backend.resend_sso(), cx);
                        }),
                    ));
                }
            }
            Step::MasterPassword => {
                card = card
                    .child(
                        div()
                            .text_size(px(design::FONT_BODY))
                            .text_color(rgb(MUTED))
                            .child("Enter your master password to unlock your vault."),
                    )
                    .child(self.auth_password_field(false, cx))
                    .child(
                        primary_action("unlock-sso", "Unlock")
                            .disabled(busy)
                            .on_click(
                                cx.listener(|this, _, window, cx| this.submit_sso(window, cx)),
                            ),
                    );
            }
            Step::DeviceApproval => {
                card = card.child("Select an approval option below.");
                if let Some(view) = &self.sso_view {
                    card = card
                        .child(
                            Checkbox::new("remember-sso-device")
                                .label("Remember this device")
                                .checked(
                                    view.remember_device
                                        == harbor_vault::sso::DeviceTrustChoice::ThisDevice,
                                )
                                .disabled(busy)
                                .on_click(cx.listener(|this, checked, _, cx| {
                                    let choice = if *checked {
                                        harbor_vault::sso::DeviceTrustChoice::ThisDevice
                                    } else {
                                        harbor_vault::sso::DeviceTrustChoice::NotThisDevice
                                    };
                                    this.start_job(
                                        JobKind::SsoTrustChoice,
                                        move |backend| backend.set_sso_device_trust(choice),
                                        cx,
                                    );
                                })),
                        )
                        .child(
                            div()
                                .text_size(px(design::FONT_BODY))
                                .text_color(rgb(MUTED))
                                .child("Uncheck if this is a public device."),
                        );
                    if view.can_approve_from_device {
                        card = card.child(
                            primary_action(
                                "sso-approve-other-device",
                                "Approve from your other device",
                            )
                            .disabled(busy)
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.start_job(
                                    JobKind::SsoDeviceStart,
                                    |backend| backend.start_sso_device_approval(),
                                    cx,
                                )
                            })),
                        );
                    }
                    if view.can_request_admin {
                        card = card.child(
                            action("sso-request-admin", "Request admin approval")
                                .disabled(busy)
                                .on_click(cx.listener(|this, _, _, cx| {
                                    let commit = Arc::new(
                                        harbor_vault::vault_transfer::TransferControl::default(),
                                    );
                                    let worker = commit.clone();
                                    this.start_job_result(
                                        JobKind::SsoDeviceCheck,
                                        Some(commit),
                                        move |backend| {
                                            backend.start_sso_admin_approval(&worker).map(|()| None)
                                        },
                                        cx,
                                    );
                                })),
                        );
                    }
                }
                if self
                    .sso_view
                    .as_ref()
                    .is_some_and(|view| view.can_use_master_password)
                {
                    card = card.child(
                        action("sso-use-master-password", "Use master password")
                            .disabled(busy)
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.start_job(
                                    JobKind::SsoUseMasterPassword,
                                    |backend| backend.use_sso_master_password(),
                                    cx,
                                );
                            })),
                    );
                }
            }
            Step::TdeRegistration => {
                use harbor_vault::sso::TdeRegistrationStep;
                let view = self.sso_view.as_ref().expect("TDE setup has an SSO view");
                card = card.child("Remember this device to make future logins seamless.");
                match view
                    .tde_registration
                    .unwrap_or(TdeRegistrationStep::Loading)
                {
                    TdeRegistrationStep::Loading => {
                        card = card.child("Loading organization…").child(
                            primary_action("retry-tde-setup", "Retry")
                                .disabled(busy)
                                .on_click(
                                    cx.listener(|this, _, window, cx| this.submit_sso(window, cx)),
                                ),
                        );
                    }
                    TdeRegistrationStep::Ready => {
                        card = card
                            .child(
                                Checkbox::new("remember-tde-new-device")
                                    .label("Remember this device")
                                    .checked(
                                        view.remember_device
                                            == harbor_vault::sso::DeviceTrustChoice::ThisDevice,
                                    )
                                    .disabled(busy)
                                    .on_click(cx.listener(|this, checked, _, cx| {
                                        let choice = if *checked {
                                            harbor_vault::sso::DeviceTrustChoice::ThisDevice
                                        } else {
                                            harbor_vault::sso::DeviceTrustChoice::NotThisDevice
                                        };
                                        this.start_job(
                                            JobKind::SsoTrustChoice,
                                            move |backend| backend.set_sso_device_trust(choice),
                                            cx,
                                        );
                                    })),
                            )
                            .child(
                                div()
                                    .text_size(px(design::FONT_BODY))
                                    .text_color(rgb(MUTED))
                                    .child("Uncheck if this is a public device."),
                            )
                            .child(
                                primary_action("continue-tde-setup", "Continue")
                                    .disabled(busy)
                                    .on_click(cx.listener(|this, _, window, cx| {
                                        this.submit_sso(window, cx)
                                    })),
                            );
                    }
                    TdeRegistrationStep::SignInAgain => {
                        card=card.child("Your account keys were accepted. Sign in again to finish setup; continuing here cannot replace those keys.");
                    }
                }
            }
            Step::WaitingForDevice => {
                if let Some(view) = &self.sso_view {
                    if let Some(request) = &view.device_request {
                        card=card.child(if view.admin_request {"You will be notified once the request is approved"}else{"A notification has been sent to your logged-in devices. Verify this fingerprint before approving."})
                            .child(div().font_semibold().child("Fingerprint phrase"))
                            .child(div().p(px(design::SPACE_4)).bg(rgb(design::BACKGROUND)).rounded(px(design::PANEL_RADIUS)).child(request.fingerprint.clone()));
                        if let Some(error) = &request.connection_error {
                            card = card.child(
                                div()
                                    .text_size(px(design::FONT_BODY))
                                    .text_color(rgb(0xa13333))
                                    .child(error.clone()),
                            );
                        }
                        if request.can_resend {
                            card = card.child(
                                action("resend-sso-device", "Resend notification")
                                    .disabled(busy)
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.start_job(
                                            JobKind::SsoDeviceResend,
                                            |backend| backend.resend_sso_device_approval(),
                                            cx,
                                        )
                                    })),
                            );
                        }
                    }
                    if view.can_retry_device_unlock {
                        card = card.child(
                            primary_action("retry-sso-device-unlock", "Continue unlocking")
                                .disabled(busy)
                                .on_click(cx.listener(|this, _, _, cx| this.check_sso_device(cx))),
                        );
                    }
                }
                card = card.child(
                    action("back-sso-device", "View all log in options")
                        .link()
                        .disabled(busy)
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.start_job(
                                JobKind::SsoDeviceBack,
                                |backend| backend.back_sso_device_approval(),
                                cx,
                            )
                        })),
                );
            }
            Step::ConnectorMigration => {
                if let Some(migration) = self
                    .sso_view
                    .as_ref()
                    .and_then(|view| view.connector_migration.as_ref())
                {
                    if migration.leave_needs_sync {
                        card = card.child("Your organization departure was accepted. Finish syncing to continue.")
                            .child(migration.organization.clone())
                            .child(primary_action("finish-key-connector-leave-sync", "Finish syncing").disabled(busy).on_click(cx.listener(|this,_,window,cx| this.submit_sso(window,cx))));
                    } else {
                        card = card.child("Your organization is no longer using master passwords to log into Bitwarden. To continue, verify the organization and domain.")
                            .child(div().font_weight(gpui::FontWeight::BOLD).child("Organization"))
                            .child(migration.organization.clone())
                            .child(div().flex().items_center().gap(px(design::SPACE_1))
                                .child(div().font_weight(gpui::FontWeight::BOLD).child("Domain"))
                                .child(gpui_component::button::Button::new("migration-domain-info").ghost().w(px(24.)).h(px(24.)).icon(gpui_component::IconName::Info)
                                    .tooltip("This domain will store your account encryption keys, so make sure you trust it. If you're not sure, check with your admin.")))
                            .child(div().font_family("monospace").child(migration.domain.clone()))
                            .child(primary_action("migrate-key-connector","Continue with log in").disabled(busy).on_click(cx.listener(|this,_,window,cx|this.submit_sso(window,cx))))
                            .child(action("decline-key-connector-migration","Do not continue").disabled(busy).on_click(cx.listener(|this,_,window,cx|this.migration_leave_warning(true,window,cx))));
                    }
                }
            }
            Step::KeyConnector => {
                if let Some(confirmation) = self
                    .sso_view
                    .as_ref()
                    .and_then(|view| view.connector_confirmation.as_ref())
                {
                    if let Some(name) = &confirmation.organization_name {
                        card = card
                            .child("To continue with log in, verify the organization and domain.")
                            .child(
                                div()
                                    .font_weight(gpui::FontWeight::BOLD)
                                    .child("Organization"),
                            )
                            .child(name.clone());
                    } else {
                        card = card.child("To continue with log in, verify this domain.");
                    }
                    card=card.child(div().flex().items_center().gap(px(design::SPACE_1))
                        .child(div().font_weight(gpui::FontWeight::BOLD).child("Domain"))
                        .child(gpui_component::button::Button::new("key-connector-domain-info").ghost().w(px(24.)).h(px(24.)).icon(gpui_component::IconName::Info)
                            .tooltip("This domain will store your account encryption keys, so make sure you trust it. If you're not sure, check with your admin.")))
                        .child(div().font_family("monospace").child(confirmation.domain.clone()))
                        .child(primary_action("confirm-key-connector-domain","Continue with log in").disabled(busy).on_click(cx.listener(|this,_,window,cx|this.submit_sso(window,cx))));
                } else {
                    card = card.child("Connect to your organization's Key Connector to unlock this account. Network access is required.")
                    .child(primary_action("unlock-sso-key-connector","Continue unlocking").disabled(busy).on_click(cx.listener(|this,_,window,cx|this.submit_sso(window,cx))))
                }
            }
            Step::SetMasterPassword => {
                return self.initial_password_card(cx);
            }
        }
        card = card
            .when(
                self.sso_view
                    .as_ref()
                    .and_then(|view| view.device_notice.as_ref())
                    .is_some(),
                |card| {
                    card.child(
                        div()
                            .text_size(px(design::FONT_BODY))
                            .text_color(rgb(MUTED))
                            .child(
                                self.sso_view
                                    .as_ref()
                                    .and_then(|view| view.device_notice.clone())
                                    .unwrap_or_default(),
                            ),
                    )
                },
            )
            .when(step != Step::ConnectorMigration, |card| {
                card.child(
                    action(
                        "cancel-sso",
                        if step == Step::TdeRegistration {
                            "Log out"
                        } else if self
                            .sso_view
                            .as_ref()
                            .is_some_and(|view| view.connector_confirmation.is_some())
                        {
                            "Do not continue"
                        } else {
                            "Cancel"
                        },
                    )
                    .on_click(cx.listener(|this, _, window, cx| this.cancel_sso_ui(window, cx))),
                )
            })
            .child(self.messages());
        div()
            .size_full()
            .bg(rgb(design::BACKGROUND))
            .flex()
            .items_center()
            .justify_center()
            .key_context("HarborSso")
            .track_focus(&self.sso_focus)
            .on_action(cx.listener(|this, _: &CancelSso, window, cx| {
                this.cancel_sso_ui(window, cx);
                cx.stop_propagation();
            }))
            .child(card)
            .into_any_element()
    }
    fn check_sso_device(&mut self, cx: &mut Context<Self>) {
        if self.job.is_some() {
            return;
        }
        let commit = Arc::new(harbor_vault::vault_transfer::TransferControl::default());
        let worker = commit.clone();
        self.start_job_result(
            JobKind::SsoDeviceCheck,
            Some(commit),
            move |backend| backend.poll_sso_device_approval(&worker).map(|()| None),
            cx,
        );
    }
    pub(super) fn poll_sso_device(&mut self, cx: &mut Context<Self>) {
        if self.job.is_some() || self.auth_route != AuthRoute::Sso {
            return;
        }
        let Some(backend) = &mut self.backend else {
            return;
        };
        let ready = backend.sso_device_approval_ready();
        let view = backend.sso_view();
        if self.sso_view != view {
            self.sso_view = view;
            cx.notify();
        }
        if ready {
            self.check_sso_device(cx);
        }
    }
}
