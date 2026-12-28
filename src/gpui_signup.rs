//! Native personal account creation cards and worker handoff.
use super::{
    Ask, AuthRoute, CancelSignup, INK, JobKind, LINE, MUTED, VaultUi, action, field, input,
    primary_action, text_link,
};
use gpui::{Context, IntoElement, Window, div, prelude::*};
use gpui_component::{Disableable, WindowExt, checkbox::Checkbox};
use harbor_vault::locale::tr;
use harbor_vault::look::{px, rgb, surface};
use harbor_vault::{
    design,
    login_challenge::LoginControl,
    registration::{self, MarketingConsent},
    signup::{PasswordForm, Risk, Step},
};
use std::sync::Arc;
use zeroize::Zeroizing;

impl VaultUi {
    pub(super) fn open_signup_handoff(
        &mut self,
        handoff: harbor_vault::launch::SignupLaunch,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.opened || self.job.is_some() || self.login_step.is_some() {
            self.error =
                "Finish or cancel the current session before opening a signup link.".into();
            cx.notify();
            return;
        }
        self.clear_passwords(window, cx);
        self.restore_pending = false;
        self.saved_mode = false;
        self.server_mode = true;
        self.auth_route = AuthRoute::Signup;
        self.server_choice = match handoff.address() {
            "Bitwarden US" => "Bitwarden US",
            "Bitwarden EU" => "Bitwarden EU",
            _ => "Self-hosted",
        };
        self.address.update(cx, |state, cx| {
            state.set_value(
                if self.server_choice == "Self-hosted" {
                    handoff.address().to_owned()
                } else {
                    String::new()
                },
                window,
                cx,
            )
        });
        self.signup_marketing = self.server_choice == "Bitwarden US";
        self.signup_breaches = true;
        let link = handoff.into_verification();
        self.start_job(
            JobKind::SignupVerify,
            move |backend| backend.open_signup_link(link),
            cx,
        );
    }
    pub(super) fn show_signup(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.opened || self.job.is_some() || self.login_step.is_some() {
            return;
        }
        self.clear_passwords(window, cx);
        self.restore_pending = false;
        self.saved_mode = false;
        self.server_mode = true;
        self.auth_route = AuthRoute::Signup;
        self.signup_marketing = self.server_choice == "Bitwarden US";
        self.signup_breaches = true;
        let address = self.server_address(cx);
        self.start_job(
            JobKind::SignupLoad,
            move |backend| backend.open_signup(&address),
            cx,
        );
    }

    fn cancel_signup_ui(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.lock(window, cx);
        self.restore_pending = false;
        if self.job.is_none() {
            self.status.clear();
        }
        self.email.update(cx, |state, cx| state.focus(window, cx));
        cx.notify();
    }

    pub(super) fn refresh_signup_score(&mut self, cx: &mut Context<Self>) {
        if self.auth_route == AuthRoute::PasswordChange {
            self.refresh_password_change_score(cx);
            return;
        }
        let result = self
            .signup_view
            .as_ref()
            .filter(|view| matches!(view.step, Step::Password | Step::Confirm(_)))
            .map(|view| {
                registration::password_strength(
                    &Zeroizing::new(self.master.read(cx).value().to_string()),
                    &view.email,
                )
            });
        match result {
            Some(Ok(score)) => self.signup_score = score,
            Some(Err(error)) => {
                self.signup_score = None;
                self.error = format!("Password strength: {error:#}");
            }
            None => self.signup_score = None,
        }
    }

    fn back_signup(&mut self, cx: &mut Context<Self>) {
        if self.job.is_none() {
            self.start_job(JobKind::SignupBack, |backend| backend.signup_back(), cx);
        }
    }

    fn confirm_signup(&mut self, cx: &mut Context<Self>) {
        if self.job.is_some() {
            return;
        }
        let control = Arc::new(LoginControl::default());
        self.login_control = Some(control.clone());
        self.start_job(
            JobKind::SignupConfirm,
            move |backend| backend.signup_confirm(control),
            cx,
        );
    }

    pub(super) fn submit_signup(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.auth_route != AuthRoute::Signup || self.job.is_some() || self.opened {
            return;
        }
        let address = self.server_address(cx);
        let view = self
            .signup_view
            .as_ref()
            .filter(|view| view.address == address);
        match view.map_or(Step::Start, |view| view.step) {
            Step::Start => {
                let email = self.email.read(cx).value().to_string();
                if let Err(error) = registration::validate_email(&email) {
                    self.error = error.to_string();
                    self.email.update(cx, |state, cx| state.focus(window, cx));
                    cx.notify();
                    return;
                }
                let name = self.signup_name.read(cx).value().to_string();
                let marketing = if self.signup_marketing {
                    MarketingConsent::Granted
                } else {
                    MarketingConsent::Declined
                };
                self.start_job(
                    JobKind::SignupStart,
                    move |backend| backend.signup_start(&address, &email, &name, marketing),
                    cx,
                );
            }
            Step::CheckEmail => {
                let link = Zeroizing::new(self.signup_link.read(cx).value().to_string());
                self.start_job(
                    JobKind::SignupVerify,
                    move |backend| backend.signup_verify(&link),
                    cx,
                );
            }
            Step::Password => {
                let form = PasswordForm {
                    password: Zeroizing::new(self.master.read(cx).value().to_string()),
                    confirmation: Zeroizing::new(self.confirm.read(cx).value().to_string()),
                    hint: Zeroizing::new(self.signup_hint.read(cx).value().to_string()),
                    check_breaches: self.signup_breaches,
                };
                if let Err(error) = registration::validate_password_form(
                    &form.password,
                    &form.confirmation,
                    Some(&form.hint),
                ) {
                    self.error = error.to_string();
                    self.master.update(cx, |state, cx| state.focus(window, cx));
                    cx.notify();
                    return;
                }
                let control = Arc::new(LoginControl::default());
                self.login_control = Some(control.clone());
                self.start_job(
                    JobKind::SignupSubmit,
                    move |backend| backend.signup_submit(form, control),
                    cx,
                );
            }
            Step::Confirm(Risk::None) => self.confirm_signup(cx),
            Step::Confirm(risk) => self.signup_warning(risk, window, cx),
            Step::Expired => self.back_signup(cx),
            Step::Created => self.cancel_signup_ui(window, cx),
        }
    }

    fn signup_warning(&mut self, risk: Risk, window: &mut Window, cx: &mut Context<Self>) {
        if self.job.is_some() {
            return;
        }
        let (title, message) = warning(risk);
        let weak = cx.entity().downgrade();
        window.open_dialog(cx, move |dialog, _, _| {
            let accept = weak.clone();
            let cancel = weak.clone();
            dialog
                .title(title)
                .w(px(520.))
                .child(div().child(message))
                .ask(tr("Yes"), tr("No"), false)
                .on_ok(move |_, _, cx| {
                    if let Err(error) = accept.update(cx, |this, cx| this.confirm_signup(cx)) {
                        eprintln!("Signup view closed: {error}");
                    }
                    true
                })
                .on_cancel(move |_, _, cx| {
                    if let Err(error) = cancel.update(cx, |this, cx| this.back_signup(cx)) {
                        eprintln!("Signup view closed: {error}");
                    }
                    true
                })
                .dialog()
        });
    }

    pub(super) fn clear_signup_inputs(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.master_visible = false;
        self.confirm_visible = false;
        self.master = input(window, cx, tr("Master password"), true);
        self.confirm = input(window, cx, tr("Confirm master password"), true);
        self.signup_hint = input(window, cx, tr("Master password hint (optional)"), false);
        self.signup_link = input(window, cx, tr("Paste your email verification link"), true);
        self.signup_score = None;
        self.bind_auth_inputs(window, cx);
    }

    pub(super) fn apply_signup_result(
        &mut self,
        kind: JobKind,
        cancelled: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !matches!(
            kind,
            JobKind::SignupLoad
                | JobKind::SignupStart
                | JobKind::SignupVerify
                | JobKind::SignupSubmit
                | JobKind::SignupConfirm
                | JobKind::SignupBack
        ) {
            return;
        }
        if cancelled {
            self.signup_view = None;
            return;
        }
        self.signup_view = self
            .backend
            .as_ref()
            .and_then(|backend| backend.signup_view());
        if self.opened || self.login_step.is_some() {
            self.auth_route = AuthRoute::Credentials;
            self.clear_signup_inputs(window, cx);
            self.signup_view = None;
            if self.login_step.is_some() {
                self.otp.update(cx, |state, cx| state.focus(window, cx));
            }
            return;
        }
        let Some(view) = self.signup_view.clone() else {
            return;
        };
        if !view.email.is_empty() {
            self.email
                .update(cx, |state, cx| state.set_value(view.email, window, cx));
        }
        match view.step {
            Step::Start => {
                self.clear_signup_inputs(window, cx);
                self.email.update(cx, |state, cx| state.focus(window, cx));
            }
            Step::CheckEmail => {
                self.signup_link
                    .update(cx, |state, cx| state.focus(window, cx));
            }
            Step::Password => {
                self.signup_link =
                    input(window, cx, tr("Paste your email verification link"), true);
                self.bind_auth_inputs(window, cx);
                self.refresh_signup_score(cx);
                self.master.update(cx, |state, cx| state.focus(window, cx));
            }
            Step::Confirm(risk) if risk != Risk::None && self.error.is_empty() => {
                self.signup_warning(risk, window, cx)
            }
            Step::Expired | Step::Created => {
                self.clear_signup_inputs(window, cx);
                self.sso_focus.focus(window);
            }
            Step::Confirm(_) => {}
        }
    }

    pub(super) fn signup_card(&self, cx: &mut Context<Self>) -> gpui::AnyElement {
        let busy = self.job.is_some();
        let address = self.server_address(cx);
        let view = self
            .signup_view
            .as_ref()
            .filter(|view| view.address == address);
        let step = view.map_or(Step::Start, |view| view.step);
        let disabled = view.is_some_and(|view| view.settings.disabled);
        let title = match step {
            Step::Start => tr("Create account"),
            Step::CheckEmail => tr("Check your email"),
            Step::Expired => tr("Link expired"),
            Step::Created => tr("Account created"),
            _ => tr("Set your master password"),
        };
        let mut card = div()
            .id("signup")
            .track_focus(&self.sso_focus)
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
                    .child(tr("Harbor Vault")),
            )
            .child(
                div()
                    .text_size(px(design::FONT_SUBHEADING))
                    .font_weight(gpui::FontWeight::SEMIBOLD)
                    .text_color(rgb(INK))
                    .child(title),
            );
        match step {
            Step::Start => {
                card = card.child(self.server_environment_controls(cx));
                if disabled {
                    card = card.child(tr("Account registration is disabled on this server."));
                } else {
                    card = card
                        .child(field(tr("Email"), &self.email, busy))
                        .child(field(tr("Name (optional)"), &self.signup_name, busy));
                    if self.server_choice != "Self-hosted" {
                        card = card.child(
                            Checkbox::new("signup-marketing")
                                .min_h(px(32.))
                                .label(tr("Receive product updates, tips, and special offers"))
                                .checked(self.signup_marketing)
                                .disabled(busy)
                                .on_click(cx.listener(|this, checked, _, cx| {
                                    this.signup_marketing = *checked;
                                    cx.notify();
                                })),
                        );
                    }
                    card = card
                        .child(
                            primary_action("signup-continue", tr("Continue"))
                                .disabled(busy)
                                .on_click(cx.listener(|this, _, window, cx| {
                                    this.submit_signup(window, cx)
                                })),
                        )
                        .child(div().text_size(px(design::FONT_BODY)).text_color(rgb(MUTED)).child(
                            tr("By continuing, you agree to the Terms of Service and Privacy Policy."),
                        ))
                        .child(
                            div()
                                .flex()
                                .gap(px(design::SPACE_2))
                                .child(text_link("signup-terms", tr("Terms of Service")).on_click(
                                    |_, _, cx| cx.open_url("https://bitwarden.com/terms/"),
                                ))
                                .child(text_link("signup-privacy", tr("Privacy Policy")).on_click(
                                    |_, _, cx| cx.open_url("https://bitwarden.com/privacy/"),
                                )),
                        );
                }
            }
            Step::CheckEmail => {
                card = card
                    .child(tr("Follow the link in the email sent to"))
                    .child(view.map_or(String::new(), |view| view.email.clone()))
                    .child(field(
                        tr("Email verification link"),
                        &self.signup_link,
                        busy,
                    ))
                    .child(
                        primary_action("signup-verify", tr("Verify link"))
                            .disabled(busy)
                            .on_click(
                                cx.listener(|this, _, window, cx| this.submit_signup(window, cx)),
                            ),
                    )
                    .child(
                        action("signup-edit-email", tr("Go back"))
                            .disabled(busy)
                            .on_click(cx.listener(|this, _, _, cx| this.back_signup(cx))),
                    );
            }
            Step::Password => {
                let score = self.signup_score;
                let strength = match score {
                    Some(0 | 1) => tr("Weak"),
                    Some(2) => tr("Good"),
                    Some(3) => tr("Strong"),
                    Some(_) => tr("Very strong"),
                    None => "",
                };
                card = card.child(view.map_or(String::new(), |view| view.email.clone()))
                    .child(self.auth_password_field(false, cx))
                    .child(div().text_size(px(design::FONT_BODY)).text_color(rgb(MUTED)).child(tr("Use at least 12 characters. Your master password cannot be recovered if you forget it!")))
                    .child(div().flex().gap(px(design::SPACE_1)).children((0..4).map(|index| div().flex_1().h(px(4.)).rounded(px(design::SPACE_1)).bg(rgb(if score.is_some_and(|score| index < score.max(1)) { if score.unwrap_or(0) < 3 { 0xb45309 } else { 0x16803c } } else { LINE })))))
                    .child(div().text_size(px(design::FONT_BODY)).child(strength))
                    .child(self.auth_password_field(true, cx))
                    .child(field(tr("Master password hint (optional)"), &self.signup_hint, busy))
                    .child(div().text_size(px(design::FONT_BODY)).text_color(rgb(MUTED)).child(format!("{}/50", self.signup_hint.read(cx).value().encode_utf16().count())))
                    .child(Checkbox::new("signup-breaches").min_h(px(32.)).label(tr("Check known data breaches for this password")).checked(self.signup_breaches).disabled(busy)
                        .on_click(cx.listener(|this, checked, _, cx| { this.signup_breaches = *checked; cx.notify(); })))
                    .child(primary_action("signup-create", tr("Create account")).loading(busy)
                        .disabled(busy).on_click(cx.listener(|this, _, window, cx| this.submit_signup(window, cx))));
            }
            Step::Confirm(risk) => {
                card = card
                    .child(warning(risk).1)
                    .child(
                        primary_action(
                            "signup-review",
                            if risk == Risk::None {
                                tr("Retry create account")
                            } else {
                                tr("Review password warning")
                            },
                        )
                        .disabled(busy)
                        .on_click(
                            cx.listener(|this, _, window, cx| this.submit_signup(window, cx)),
                        ),
                    )
                    .child(
                        action("signup-change-password", tr("Choose a different password"))
                            .disabled(busy)
                            .on_click(cx.listener(|this, _, _, cx| this.back_signup(cx))),
                    );
            }
            Step::Expired => {
                card = card
                    .child(tr(
                        "This verification link has expired. Request a new email.",
                    ))
                    .child(
                        primary_action("signup-restart", tr("Request a new email"))
                            .disabled(busy)
                            .on_click(cx.listener(|this, _, _, cx| this.back_signup(cx))),
                    );
            }
            Step::Created => {
                card = card.child(tr("Your account was created. Sign in to continue."));
            }
        }
        card = card
            .child(
                action(
                    "signup-cancel",
                    if step == Step::Created {
                        tr("Go to login")
                    } else if busy {
                        tr("Cancel")
                    } else {
                        tr("Back to login")
                    },
                )
                .on_click(cx.listener(|this, _, window, cx| this.cancel_signup_ui(window, cx))),
            )
            .child(self.messages());
        div()
            .size_full()
            .key_context("HarborSignup")
            .on_action(
                cx.listener(|this, _: &CancelSignup, window, cx| this.cancel_signup_ui(window, cx)),
            )
            .bg(rgb(design::BACKGROUND))
            .flex()
            .items_center()
            .justify_center()
            .child(self.auth_card(card))
            .into_any_element()
    }
}

pub(super) fn warning(risk: Risk) -> (&'static str, &'static str) {
    match risk {
        Risk::Weak => (
            tr("Weak Master Password"),
            tr(
                "The master password you have chosen is weak. You should use a strong master password (or a passphrase) to properly protect your Bitwarden account. Are you sure you want to use this master password?",
            ),
        ),
        Risk::Exposed => (
            tr("Exposed Master Password"),
            tr(
                "Password found in a data breach. Use a unique password to protect your account. Are you sure you want to use an exposed password?",
            ),
        ),
        Risk::WeakAndExposed => (
            tr("Weak and Exposed Master Password"),
            tr(
                "Weak password identified and found in a data breach. Use a strong and unique password to protect your account. Are you sure you want to use this password?",
            ),
        ),
        Risk::None => (
            tr("Create account"),
            tr("Your password is ready. Retry creating your account."),
        ),
    }
}
