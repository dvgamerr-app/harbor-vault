//! Native source initial-password form, warning and logout dialogs.
use super::{Ask, CancelSso, INK, JobKind, LINE, MUTED, VaultUi, action, field, primary_action};
use gpui::{Context, IntoElement, Window, div, prelude::*};
use gpui_component::{Disableable, WindowExt, checkbox::Checkbox};
use harbor_vault::locale::tr;
use harbor_vault::look::{px, rgb, surface};
use harbor_vault::trf;
use harbor_vault::{
    design,
    signup::PasswordForm,
    sso::{InitialPasswordKind as Kind, InitialPasswordStep as Step},
    vault_transfer::TransferControl,
};
use std::sync::Arc;
use zeroize::Zeroizing;

impl VaultUi {
    pub(super) fn refresh_initial_password_score(&mut self, cx: &mut Context<Self>) {
        let email = self
            .sso_view
            .as_ref()
            .map(|view| view.email.as_str())
            .unwrap_or_default();
        match harbor_vault::registration::password_strength(
            &Zeroizing::new(self.master.read(cx).value().to_string()),
            email,
        ) {
            Ok(score) => self.signup_score = score,
            Err(error) => {
                self.signup_score = None;
                self.error = format!("Password strength: {error:#}");
            }
        }
    }
    pub(super) fn submit_initial_password(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.job.is_some() {
            return;
        }
        let step = self
            .sso_view
            .as_ref()
            .and_then(|view| view.initial_password.as_ref())
            .map(|view| view.step)
            .unwrap_or(Step::Loading);
        match step {
            Step::Loading => self.start_job(
                JobKind::SsoDeviceCheck,
                |backend| backend.load_sso_initial_password(),
                cx,
            ),
            Step::Form => {
                if self
                    .sso_view
                    .as_ref()
                    .and_then(|view| view.initial_password.as_ref())
                    .is_some_and(|view| view.kind == Kind::Untrusted)
                {
                    return;
                }
                let form = PasswordForm {
                    password: Zeroizing::new(self.master.read(cx).value().to_string()),
                    confirmation: Zeroizing::new(self.confirm.read(cx).value().to_string()),
                    hint: Zeroizing::new(self.signup_hint.read(cx).value().to_string()),
                    check_breaches: self.signup_breaches,
                };
                if let Err(error) = harbor_vault::registration::validate_password_form(
                    &form.password,
                    &form.confirmation,
                    Some(&form.hint),
                ) {
                    self.error = error.to_string();
                    self.master.update(cx, |state, cx| state.focus(window, cx));
                    cx.notify();
                    return;
                }
                let control = Arc::new(TransferControl::default());
                let worker = control.clone();
                self.start_job_result(
                    JobKind::SsoDeviceCheck,
                    Some(control),
                    move |backend| {
                        backend
                            .submit_sso_initial_password(form, &worker)
                            .map(|()| None)
                    },
                    cx,
                );
            }
            Step::Confirm(_) => self.initial_password_warning(window, cx),
            Step::FinishLogout => self.start_job(
                JobKind::SsoDeviceCheck,
                |backend| backend.logout_sso_setup(),
                cx,
            ),
            Step::SignInAgain => self.sso_setup_logout_warning(window, cx),
        }
    }
    pub(super) fn initial_password_warning(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(Step::Confirm(risk)) = self
            .sso_view
            .as_ref()
            .and_then(|view| view.initial_password.as_ref())
            .map(|view| view.step)
        else {
            return;
        };
        if self.job.is_some() {
            return;
        }
        let (title, message) = super::signup_ui::warning(risk);
        let weak = cx.entity().downgrade();
        window.open_dialog(cx, move |dialog, _, _| {
            let yes = weak.clone();
            let no = weak.clone();
            dialog
                .title(title)
                .w(px(520.))
                .child(div().child(message))
                .ask(tr("Yes"), tr("No"), false)
                .on_ok(move |_, _, cx| {
                    if let Err(error) = yes.update(cx, |this, cx| {
                        let control = Arc::new(TransferControl::default());
                        let worker = control.clone();
                        this.start_job_result(
                            JobKind::SsoDeviceCheck,
                            Some(control),
                            move |backend| {
                                backend.confirm_sso_initial_password(&worker).map(|()| None)
                            },
                            cx,
                        );
                    }) {
                        eprintln!("Initial-password view closed: {error}");
                    }
                    true
                })
                .on_cancel(move |_, _, cx| {
                    if let Err(error) = no.update(cx, |this, cx| this.edit_initial_password_ui(cx))
                    {
                        eprintln!("Initial-password view closed: {error}");
                    }
                    true
                })
                .dialog()
        });
    }
    fn edit_initial_password_ui(&mut self, cx: &mut Context<Self>) {
        if let Some(backend) = &mut self.backend {
            if let Err(error) = backend.edit_sso_initial_password() {
                self.error = format!("{error:#}");
            }
            self.sso_view = backend.sso_view();
            cx.notify();
        }
    }
    pub(super) fn sso_setup_logout_warning(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.job.is_some() {
            if self
                .job
                .as_ref()
                .and_then(|job| job.transfer.as_ref())
                .is_some_and(|control| control.is_committed())
            {
                self.error =
                    "Wait for the account encryption update to finish before logging out.".into();
                cx.notify();
            }
            return;
        }
        let weak = cx.entity().downgrade();
        window.open_dialog(cx, move |dialog, _, _| {
            let weak = weak.clone();
            dialog
                .title(tr("Log out"))
                .w(px(496.))
                .child(div().child(tr("Are you sure you want to log out?")))
                .ask(tr("Log out"), tr("Cancel"), false)
                .on_ok(move |_, _, cx| {
                    if let Err(error) = weak.update(cx, |this, cx| {
                        this.start_job(
                            JobKind::SsoDeviceCheck,
                            |backend| backend.logout_sso_setup(),
                            cx,
                        )
                    }) {
                        eprintln!("Initial-password view closed: {error}");
                    }
                    true
                })
                .dialog()
        });
    }
    pub(super) fn initial_password_card(&self, cx: &mut Context<Self>) -> gpui::AnyElement {
        let busy = self.job.is_some();
        let view = self
            .sso_view
            .as_ref()
            .and_then(|view| view.initial_password.as_ref());
        let kind = view.map(|view| view.kind).unwrap_or(Kind::Jit);
        let step = view.map(|view| view.step).unwrap_or(Step::Loading);
        let mut card = div()
            .id("sso-initial-password-card")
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
                    .child(match kind {
                        Kind::Jit => tr("Join organization"),
                        Kind::Untrusted => tr("Unable to complete log in"),
                        _ => tr("Set master password"),
                    }),
            );
        if let Some(view) = &self.sso_view {
            card = card.child(view.email.clone());
        }
        if kind == Kind::Untrusted {
            card=card.child(div().p(px(design::SPACE_3)).bg(rgb(0xfff3cd)).child(tr("You need to log in on a trusted device or ask your administrator to assign you a password.")));
        } else {
            card=card.child(div().text_size(px(design::FONT_BODY)).text_color(rgb(MUTED)).child(match kind{
                Kind::Jit=>tr("Finish joining this organization by setting a master password."),
                Kind::RecoveryPermission=>tr("Your organization permissions were updated, requiring you to set a master password."),
                _=>tr("Your organization has disabled trusted device encryption. Please set a master password to access your vault."),
            }));
            match step {
                Step::Loading => {
                    card = card
                        .child(tr("Loading your organization's password requirements…"))
                        .child(
                            primary_action("retry-initial-password", tr("Try again"))
                                .disabled(busy)
                                .on_click(cx.listener(|this, _, window, cx| {
                                    this.submit_initial_password(window, cx)
                                })),
                        );
                }
                Step::SignInAgain => {
                    card=card.child(tr("Your password was accepted, but setup could not be completed. Log out and sign in again to continue."));
                }
                Step::FinishLogout => {
                    card = card
                        .child(tr(
                            "Your master password was set. Finish signing out before continuing.",
                        ))
                        .child(
                            primary_action(
                                "finish-initial-password-logout",
                                tr("Finish signing out"),
                            )
                            .disabled(busy)
                            .on_click(cx.listener(
                                |this, _, window, cx| this.submit_initial_password(window, cx),
                            )),
                        );
                }
                Step::Confirm(_) => {
                    card = card
                        .child(
                            primary_action(
                                "review-initial-password",
                                tr("Review password warning"),
                            )
                            .disabled(busy)
                            .on_click(cx.listener(
                                |this, _, window, cx| this.initial_password_warning(window, cx),
                            )),
                        )
                        .child(
                            action("edit-initial-password", tr("Choose a different password"))
                                .disabled(busy)
                                .on_click(
                                    cx.listener(|this, _, _, cx| this.edit_initial_password_ui(cx)),
                                ),
                        );
                }
                Step::Form => {
                    if view.is_some_and(|view| view.recovery) {
                        card=card.child(div().p(px(design::SPACE_3)).bg(rgb(0xfff3cd)).child(tr("Automatic enrollment")).child(div().text_size(px(design::FONT_BODY)).child(tr("This organization has an enterprise policy that will automatically enroll you in password reset. Enrollment will allow organization administrators to change your master password."))));
                    }
                    card=card.child(self.auth_password_field(false,cx))
                        .child(div().text_size(px(design::FONT_BODY)).text_color(rgb(MUTED)).child(tr("Use at least 12 characters. Your master password cannot be recovered if you forget it!")))
                        .child(div().text_size(px(design::FONT_BODY)).child(match self.signup_score{Some(0|1)=>tr("Weak"),Some(2)=>tr("Good"),Some(3)=>tr("Strong"),Some(_)=>tr("Very strong"),None=>""}))
                        .child(self.auth_password_field(true,cx)).child(field(tr("Master password hint (optional)"),&self.signup_hint,busy))
                        .child(div().text_size(px(design::FONT_BODY)).text_color(rgb(MUTED)).child(format!("{}/50",self.signup_hint.read(cx).value().encode_utf16().count())));
                    if let Some(view) = view {
                        let policy = view.policy;
                        let mut lines = Vec::new();
                        if policy.min_length > 0 {
                            lines.push(trf!("At least {} characters", policy.min_length));
                        }
                        if policy.min_complexity > 0 {
                            lines.push(trf!(
                                "Password strength score of at least {}",
                                policy.min_complexity
                            ));
                        }
                        for (required, label) in [
                            (policy.require_upper, tr("An uppercase letter")),
                            (policy.require_lower, tr("A lowercase letter")),
                            (policy.require_numbers, tr("A number")),
                            (policy.require_special, tr("A special character: !@#$%^&*")),
                        ] {
                            if required {
                                lines.push(label.into());
                            }
                        }
                        if !lines.is_empty() {
                            card = card.child(
                                div()
                                    .text_size(px(design::FONT_BODY))
                                    .text_color(rgb(MUTED))
                                    .child(tr("Organization password requirements"))
                                    .children(lines.into_iter().map(|line| div().child(line))),
                            );
                        }
                    }
                    card = card
                        .child(
                            Checkbox::new("initial-password-breaches")
                                .min_h(px(32.))
                                .label(tr("Check known data breaches for this password"))
                                .checked(self.signup_breaches)
                                .disabled(busy)
                                .on_click(cx.listener(|this, checked, _, cx| {
                                    this.signup_breaches = *checked;
                                    cx.notify();
                                })),
                        )
                        .child(
                            primary_action(
                                "set-sso-initial-password",
                                if kind == Kind::Offboarding {
                                    tr("Set password")
                                } else {
                                    tr("Create account")
                                },
                            )
                            .loading(busy)
                            .disabled(busy)
                            .on_click(cx.listener(
                                |this, _, window, cx| this.submit_initial_password(window, cx),
                            )),
                        );
                }
            }
        }
        card = card
            .child(
                action("logout-initial-password", tr("Log out"))
                    .disabled(busy)
                    .on_click(
                        cx.listener(|this, _, window, cx| {
                            this.sso_setup_logout_warning(window, cx)
                        }),
                    ),
            )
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
                this.sso_setup_logout_warning(window, cx);
                cx.stop_propagation();
            }))
            .child(self.auth_card(card))
            .into_any_element()
    }
}
