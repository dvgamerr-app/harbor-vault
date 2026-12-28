//! Native SSO browser handoff, OTP verification and authenticated account unlock.
use super::{
    Ask, AuthRoute, CancelSso, INK, JobKind, LINE, MUTED, VaultUi, action, field, icon_button,
    input, primary_action, text_link,
};
use gpui::{Context, IntoElement, Window, div, prelude::*};
use gpui_component::{Disableable, StyledExt, WindowExt, checkbox::Checkbox};
use harbor_vault::locale::{tr, tr_message};
use harbor_vault::look::{px, rgb, surface};
use harbor_vault::trf;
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
                    .bg(surface())
                    .border_1()
                    .border_color(rgb(LINE))
                    .rounded(px(design::PANEL_RADIUS))
                    .flex()
                    .flex_col()
                    .gap(px(design::SPACE_4))
                    .child(self.unlock_identity(cx))
                    .children(self.quick_unlock_controls(cx))
                    .child(div().text_color(rgb(MUTED)).child(tr(
                        "Connect to your organization to unlock. Network access is required.",
                    )))
                    .child(
                        primary_action("reconnect-key-connector", tr("Unlock"))
                            .disabled(busy)
                            .on_click(cx.listener(move |this, _, window, cx| {
                                this.choose_saved(&account, window, cx);
                                this.online_account = Some(account.clone());
                                cx.notify();
                            })),
                    )
                    .child(
                        action("connector-another-account", tr("Use another account"))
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
    pub(super) fn start_passkey_login(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.opened || self.job.is_some() {
            return;
        }
        let address = self.server_address(cx);
        self.clear_passwords(window, cx);
        self.restore_pending = false;
        self.saved_mode = false;
        let control = Arc::new(LoginControl::default());
        self.login_control = Some(control.clone());
        let commit = Arc::new(harbor_vault::vault_transfer::TransferControl::default());
        let worker = commit.clone();
        self.start_job_result(
            JobKind::PasskeyLogin,
            Some(commit),
            move |backend| {
                backend
                    .login_with_passkey(&address, control, &worker)
                    .map(|()| None)
            },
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
                dialog.title(tr("Leave organization")).w(px(496.))
                    .child(div().child(tr("If you don't verify your organization, your access to the organization will be revoked.")))
.ask(tr("Leave now"), tr("Cancel"), true)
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
                    }).dialog()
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
                self.status.clear();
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
                tr("Verification code"),
                view.step == Step::Verification(LoginStep::Yubikey),
            );
            self.login_remember = false;
            self.master = input(window, cx, tr("Master password"), true);
            self.master_visible = false;
            if view.step == Step::SetMasterPassword {
                self.confirm = input(window, cx, tr("Confirm master password"), true);
                self.signup_hint = input(window, cx, tr("Master password hint (optional)"), false);
                self.signup_breaches = true;
                self.signup_score = None;
            }
            self.bind_auth_inputs(window, cx);
            match view.step {
                Step::Verification(step) if !step.takes_code() => self.sso_focus.focus(window),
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
            .min_h_0()
            .track_scroll(&self.auth_scroll)
            .overflow_y_scroll()
            .p(px(design::SPACE_8))
            .bg(surface())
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
                    .child(tr("Harbor Vault")),
            )
            .child(
                div()
                    .text_size(px(design::FONT_SUBHEADING))
                    .font_weight(gpui::FontWeight::SEMIBOLD)
                    .child(match step {
                        Step::ConnectorMigration => tr("Verify your organization to log in"),
                        Step::MasterPassword => tr("Unlock your vault"),
                        Step::DeviceApproval => tr("Device approval required"),
                        Step::TdeRegistration => tr("Logged in!"),
                        Step::WaitingForDevice
                            if self
                                .sso_view
                                .as_ref()
                                .is_some_and(|view| view.admin_request) =>
                        {
                            tr("Admin approval requested")
                        }
                        Step::WaitingForDevice => tr("Log in with device"),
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
                                tr("Verify your organization to log in")
                            } else {
                                tr("Verify your domain to log in")
                            }
                        }
                        _ => tr("Log in with SSO"),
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
                    card = card.child(tr("Restoring your authenticated account…"));
                } else {
                    card=card.child(div().text_size(px(design::FONT_BODY)).text_color(rgb(MUTED)).child(tr("Continue logging in in your web browser. Return here after authentication.")))
                .child(action("reopen-sso",tr("Open browser again")).disabled(self.sso_view.is_none()).on_click(cx.listener(|this,_,_,cx|this.reopen_sso(cx))));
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
                                .map(|hint| trf!("Enter the verification code sent to {hint}."))
                                .unwrap_or_else(|| {
                                    tr("Enter the verification code sent to your email.").into()
                                }),
                            LoginStep::Yubikey => {
                                tr("Insert your YubiKey, then touch its button to enter the code.")
                                    .into()
                            }
                            LoginStep::WebAuthn => {
                                tr("Choose Continue, then use your security key in the Windows dialog.")
                                    .into()
                            }
                            LoginStep::Duo | LoginStep::OrganizationDuo => if busy {
                                tr("Complete Duo two-step login in your browser, then return here.")
                            } else {
                                tr("Duo two-step login is required for your account. Choose Continue to open Duo in your browser.")
                            }
                            .into(),
                            _ => tr("Enter the verification code from your authenticator app.").into(),
                        }),
                    )
                    .when(method.takes_code(), |card| {
                        card.child(field(tr("Verification code"), &self.otp, busy))
                    })
                    .child(
                        Checkbox::new("sso-remember")
                            .label(tr("Don't ask again on this device"))
                            .checked(self.login_remember)
                            .disabled(busy)
                            .on_click(cx.listener(|this, checked, _, cx| {
                                this.login_remember = *checked;
                                cx.notify();
                            })),
                    )
                    .child(
                        primary_action("complete-sso", tr("Continue logging in"))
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
                            LoginStep::Email => tr("Email"),
                            LoginStep::Yubikey => tr("YubiKey OTP"),
                            LoginStep::WebAuthn => tr("Security key (WebAuthn)"),
                            LoginStep::Duo => tr("Duo"),
                            LoginStep::OrganizationDuo => tr("Duo (organization)"),
                            _ => tr("Authenticator app"),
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
                    card = card.child(
                        action("resend-sso", tr("Resend code"))
                            .disabled(busy)
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.start_job(
                                    JobKind::SsoResend,
                                    |backend| backend.resend_sso(),
                                    cx,
                                );
                            })),
                    );
                }
            }
            Step::MasterPassword => {
                card = card
                    .child(
                        div()
                            .text_size(px(design::FONT_BODY))
                            .text_color(rgb(MUTED))
                            .child(tr("Enter your master password to unlock your vault.")),
                    )
                    .child(self.auth_password_field(false, cx))
                    .child(
                        primary_action("unlock-sso", tr("Unlock"))
                            .disabled(busy)
                            .on_click(
                                cx.listener(|this, _, window, cx| this.submit_sso(window, cx)),
                            ),
                    );
            }
            Step::DeviceApproval => {
                card = card.child(tr("Select an approval option below."));
                if let Some(view) = &self.sso_view {
                    card = card
                        .child(
                            Checkbox::new("remember-sso-device")
                                .label(tr("Remember this device"))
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
                                .child(tr("Uncheck if this is a public device.")),
                        );
                    if view.can_approve_from_device {
                        card = card.child(
                            primary_action(
                                "sso-approve-other-device",
                                tr("Approve from your other device"),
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
                            action("sso-request-admin", tr("Request admin approval"))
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
                        action("sso-use-master-password", tr("Use master password"))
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
                card = card.child(tr("Remember this device to make future logins seamless."));
                match view
                    .tde_registration
                    .unwrap_or(TdeRegistrationStep::Loading)
                {
                    TdeRegistrationStep::Loading => {
                        card = card.child(tr("Loading organization…")).child(
                            primary_action("retry-tde-setup", tr("Retry"))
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
                                    .label(tr("Remember this device"))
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
                                    .child(tr("Uncheck if this is a public device.")),
                            )
                            .child(
                                primary_action("continue-tde-setup", tr("Continue"))
                                    .disabled(busy)
                                    .on_click(cx.listener(|this, _, window, cx| {
                                        this.submit_sso(window, cx)
                                    })),
                            );
                    }
                    TdeRegistrationStep::SignInAgain => {
                        card=card.child(tr("Your account keys were accepted. Sign in again to finish setup; continuing here cannot replace those keys."));
                    }
                }
            }
            Step::WaitingForDevice => {
                if let Some(view) = &self.sso_view {
                    if let Some(request) = &view.device_request {
                        card=card.child(if view.admin_request {tr("You will be notified once the request is approved")}else{tr("A notification has been sent to your logged-in devices. Verify this fingerprint before approving.")})
                            .child(div().font_semibold().child(tr("Fingerprint phrase")))
                            .child(div().p(px(design::SPACE_4)).bg(rgb(design::BACKGROUND)).rounded(px(design::PANEL_RADIUS)).child(request.fingerprint.clone()));
                        if let Some(error) = &request.connection_error {
                            card = card.child(
                                div()
                                    .text_size(px(design::FONT_BODY))
                                    .text_color(rgb(0xa13333))
                                    .child(tr_message(error)),
                            );
                        }
                        if request.can_resend {
                            card = card.child(
                                action("resend-sso-device", tr("Resend notification"))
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
                            primary_action("retry-sso-device-unlock", tr("Continue unlocking"))
                                .disabled(busy)
                                .on_click(cx.listener(|this, _, _, cx| this.check_sso_device(cx))),
                        );
                    }
                }
                card = card.child(
                    text_link("back-sso-device", tr("View all log in options"))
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
                        card = card.child(tr("Your organization departure was accepted. Finish syncing to continue."))
                            .child(migration.organization.clone())
                            .child(primary_action("finish-key-connector-leave-sync", tr("Finish syncing")).disabled(busy).on_click(cx.listener(|this,_,window,cx| this.submit_sso(window,cx))));
                    } else {
                        card = card.child(tr("Your organization is no longer using master passwords to log into Bitwarden. To continue, verify the organization and domain."))
                            .child(div().font_weight(gpui::FontWeight::BOLD).child(tr("Organization")))
                            .child(migration.organization.clone())
                            .child(div().flex().items_center().gap(px(design::SPACE_1))
                                .child(div().font_weight(gpui::FontWeight::BOLD).child(tr("Domain")))
                                .child(icon_button("migration-domain-info", "icons/info.svg", tr("This domain will store your account encryption keys, so make sure you trust it. If you're not sure, check with your admin."))))
                            .child(div().font_family("monospace").child(migration.domain.clone()))
                            .child(primary_action("migrate-key-connector",tr("Continue with log in")).disabled(busy).on_click(cx.listener(|this,_,window,cx|this.submit_sso(window,cx))))
                            .child(action("decline-key-connector-migration",tr("Do not continue")).disabled(busy).on_click(cx.listener(|this,_,window,cx|this.migration_leave_warning(true,window,cx))));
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
                            .child(tr(
                                "To continue with log in, verify the organization and domain.",
                            ))
                            .child(
                                div()
                                    .font_weight(gpui::FontWeight::BOLD)
                                    .child(tr("Organization")),
                            )
                            .child(name.clone());
                    } else {
                        card = card.child(tr("To continue with log in, verify this domain."));
                    }
                    card=card.child(div().flex().items_center().gap(px(design::SPACE_1))
                        .child(div().font_weight(gpui::FontWeight::BOLD).child(tr("Domain")))
                        .child(icon_button("key-connector-domain-info", "icons/info.svg", tr("This domain will store your account encryption keys, so make sure you trust it. If you're not sure, check with your admin."))))
                        .child(div().font_family("monospace").child(confirmation.domain.clone()))
                        .child(primary_action("confirm-key-connector-domain",tr("Continue with log in")).disabled(busy).on_click(cx.listener(|this,_,window,cx|this.submit_sso(window,cx))));
                } else {
                    card = card.child(tr("Connect to your organization's Key Connector to unlock this account. Network access is required."))
                    .child(primary_action("unlock-sso-key-connector",tr("Continue unlocking")).disabled(busy).on_click(cx.listener(|this,_,window,cx|this.submit_sso(window,cx))))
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
                            tr("Log out")
                        } else if self
                            .sso_view
                            .as_ref()
                            .is_some_and(|view| view.connector_confirmation.is_some())
                        {
                            tr("Do not continue")
                        } else {
                            tr("Cancel")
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
            .child(self.auth_card(card))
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
