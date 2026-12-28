//! Source mandatory password-update form for restricted authenticated grants.
use super::{
    Ask, AuthRoute, CancelPasswordChange, INK, JobKind, LINE, MUTED, VaultUi, action, field,
    field_with_input, input, primary_action, text_input, text_link, visibility_button,
};
use gpui::{Context, IntoElement, Window, div, prelude::*};
use gpui_component::{Disableable, WindowExt, checkbox::Checkbox};
use harbor_vault::locale::tr;
use harbor_vault::look::{px, rgb, surface};
use harbor_vault::trf;
use harbor_vault::{
    design,
    password_change::{self, Reason, Step},
    signup::{PasswordForm, Risk},
    vault_transfer::TransferControl,
};
use std::sync::Arc;
use zeroize::Zeroizing;

impl VaultUi {
    pub(super) fn refresh_password_change_score(&mut self, cx: &mut Context<Self>) {
        let result = self.change_view.as_ref().map(|view| {
            harbor_vault::registration::password_strength(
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

    pub(super) fn submit_password_change(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.job.is_some() || self.opened || self.auth_route != AuthRoute::PasswordChange {
            return;
        }
        match self.change_view.as_ref().map(|view| view.step) {
            Some(Step::Form) => {
                let form = password_change::Form {
                    current: Zeroizing::new(self.change_current.read(cx).value().to_string()),
                    new: PasswordForm {
                        password: Zeroizing::new(self.master.read(cx).value().to_string()),
                        confirmation: Zeroizing::new(self.confirm.read(cx).value().to_string()),
                        hint: Zeroizing::new(self.signup_hint.read(cx).value().to_string()),
                        check_breaches: self.signup_breaches,
                    },
                };
                if let Err(error) = password_change::validate_form(&form) {
                    self.error = error.to_string();
                    self.change_current
                        .update(cx, |state, cx| state.focus(window, cx));
                    cx.notify();
                    return;
                }
                let control = Arc::new(TransferControl::default());
                let worker = control.clone();
                self.start_job_result(
                    JobKind::ChangeSubmit,
                    Some(control),
                    move |backend| backend.password_change_submit(form, worker).map(|()| None),
                    cx,
                );
            }
            Some(Step::Confirm(Risk::None)) | Some(Step::Updated) => {
                self.confirm_password_change(cx)
            }
            Some(Step::Confirm(risk)) => self.password_change_warning(risk, window, cx),
            None => {}
        }
    }
    fn confirm_password_change(&mut self, cx: &mut Context<Self>) {
        if self.job.is_some() {
            return;
        }
        let control = Arc::new(TransferControl::default());
        let worker = control.clone();
        self.start_job_result(
            JobKind::ChangeConfirm,
            Some(control),
            move |backend| backend.password_change_confirm(worker).map(|()| None),
            cx,
        );
    }
    fn back_password_change(&mut self, cx: &mut Context<Self>) {
        if self.job.is_none() {
            self.start_job(
                JobKind::ChangeBack,
                |backend| backend.password_change_back(),
                cx,
            );
        }
    }
    fn password_change_warning(&mut self, risk: Risk, window: &mut Window, cx: &mut Context<Self>) {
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
                    if let Err(error) = yes.update(cx, |this, cx| this.confirm_password_change(cx))
                    {
                        eprintln!("Password update view closed: {error}");
                    }
                    true
                })
                .on_cancel(move |_, _, cx| {
                    if let Err(error) = no.update(cx, |this, cx| this.back_password_change(cx)) {
                        eprintln!("Password update view closed: {error}");
                    }
                    true
                })
                .dialog()
        });
    }
    fn logout_password_change_ui(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.job.is_some() {
            return;
        }
        if self
            .change_view
            .as_ref()
            .is_some_and(|view| view.reason == Reason::Voluntary && view.step != Step::Updated)
        {
            self.start_job(
                JobKind::ChangeCancel,
                |backend| {
                    backend.cancel_password_change();
                    Ok(())
                },
                cx,
            );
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
                            JobKind::ChangeLogout,
                            |backend| backend.logout_password_change(),
                            cx,
                        )
                    }) {
                        eprintln!("Password update view closed: {error}");
                    }
                    true
                })
                .dialog()
        });
    }
    pub(super) fn apply_password_change_result(
        &mut self,
        kind: JobKind,
        cancelled: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let view = self
            .backend
            .as_ref()
            .and_then(|backend| backend.password_change_view());
        if cancelled {
            self.change_view = None;
            return;
        }
        let Some(view) = view else {
            if self.auth_route == AuthRoute::PasswordChange {
                self.clear_passwords(window, cx);
                // The saved account is still there after a cancelled change.
                self.restore_pending = matches!(kind, JobKind::ChangeCancel);
                self.saved_mode = false;
                self.email.update(cx, |state, cx| state.focus(window, cx));
            }
            return;
        };
        let entering = self.auth_route != AuthRoute::PasswordChange;
        if entering {
            self.clear_signup_inputs(window, cx);
            self.change_current = input(window, cx, tr("Current master password"), true);
            self.change_current_visible = false;
            self.signup_view = None;
            self.signup_breaches = true;
            self.status.clear();
        }
        self.auth_route = AuthRoute::PasswordChange;
        self.restore_pending = false;
        self.saved_mode = false;
        self.server_mode = true;
        self.email.update(cx, |state, cx| {
            state.set_value(view.email.clone(), window, cx)
        });
        self.change_view = Some(view.clone());
        if entering {
            self.bind_auth_inputs(window, cx);
        }
        match view.step {
            Step::Form => {
                self.refresh_password_change_score(cx);
                if entering || self.error.contains("Invalid current master password") {
                    self.change_current
                        .update(cx, |state, cx| state.focus(window, cx));
                } else {
                    self.master.update(cx, |state, cx| state.focus(window, cx));
                }
            }
            Step::Confirm(risk)
                if risk != Risk::None
                    && matches!(kind, JobKind::ChangeSubmit)
                    && self.error.is_empty() =>
            {
                self.password_change_warning(risk, window, cx)
            }
            Step::Updated => {
                self.clear_signup_inputs(window, cx);
                self.change_current = input(window, cx, tr("Current master password"), true);
                self.change_current_visible = false;
                self.bind_auth_inputs(window, cx);
            }
            _ => {}
        }
    }

    pub(super) fn password_change_card(&self, cx: &mut Context<Self>) -> gpui::AnyElement {
        let Some(view) = &self.change_view else {
            return div()
                .child(tr("Sign in to update your master password."))
                .into_any_element();
        };
        let busy = self.job.is_some();
        let updated = view.step == Step::Updated;
        let mut card=div().id("password-change").w(px(496.)).min_h_0().track_scroll(&self.auth_scroll).overflow_y_scroll().p(px(design::SPACE_8)).bg(surface()).border_1().border_color(rgb(LINE)).rounded(px(design::PANEL_RADIUS)).flex().flex_col().gap(px(design::SPACE_4))
            .child(div().text_size(px(design::FONT_TITLE)).font_weight(gpui::FontWeight::SEMIBOLD).text_color(rgb(INK)).child(tr("Harbor Vault")))
            .child(div().text_size(px(design::FONT_SUBHEADING)).font_weight(gpui::FontWeight::SEMIBOLD).child(if view.reason==Reason::Voluntary{tr("Change master password")}else{tr("Update master password")}))
            .child(div().text_size(px(design::FONT_BODY)).text_color(rgb(MUTED)).child(match view.reason{Reason::Administrator=>tr("Change your master password to complete account recovery."),Reason::Policy=>tr("Your master password does not meet this organization’s requirements. Change your master password to continue."),Reason::Voluntary=>tr("Your vault is locked while you change its master password.")}))
            .child(view.email.clone());
        if updated {
            card = card
                .child(tr(
                    "Your master password was updated. Finish signing out before continuing.",
                ))
                .child(
                    primary_action("finish-password-signout", tr("Finish signing out"))
                        .disabled(busy)
                        .on_click(cx.listener(|this, _, window, cx| {
                            this.submit_password_change(window, cx)
                        })),
                );
        } else if let Step::Confirm(risk) = view.step {
            card = card
                .child(super::signup_ui::warning(risk).1)
                .child(
                    primary_action("review-password-update", tr("Review password warning"))
                        .disabled(busy)
                        .on_click(cx.listener(|this, _, window, cx| {
                            this.submit_password_change(window, cx)
                        })),
                )
                .child(
                    action("edit-password-update", tr("Choose a different password"))
                        .disabled(busy)
                        .on_click(cx.listener(|this, _, _, cx| this.back_password_change(cx))),
                );
        } else {
            if view.reason != Reason::Administrator {
                card=card.child(div().text_size(px(design::FONT_BODY)).text_color(rgb(MUTED)).child(tr("After changing your password, you will need to log in with your new password. Active sessions on other devices will be logged out within one hour.")));
            }
            card=card.child(field_with_input(tr("Current master password"),&self.change_current,text_input(&self.change_current).disabled(busy).suffix(visibility_button("toggle-current-master-password".into(),self.change_current_visible,busy,tr("Toggle current master password visibility").into()).on_click(cx.listener(|this,_,window,cx|{if this.job.is_none(){this.change_current_visible = !this.change_current_visible;this.change_current.update(cx,|state,cx|state.set_masked(!this.change_current_visible,window,cx));cx.notify();}})))))
                .child(self.auth_password_field(false,cx))
                .child(div().text_size(px(design::FONT_BODY)).text_color(rgb(MUTED)).child(tr("Use at least 12 characters. Your master password cannot be recovered if you forget it!")))
                .child(div().text_size(px(design::FONT_BODY)).child(match self.signup_score{Some(0|1)=>tr("Weak"),Some(2)=>tr("Good"),Some(3)=>tr("Strong"),Some(_)=>tr("Very strong"),None=>""}))
                .child(self.auth_password_field(true,cx)).child(field(tr("Master password hint (optional)"),&self.signup_hint,busy))
                .child(div().text_size(px(design::FONT_BODY)).text_color(rgb(MUTED)).child(format!("{}/50",self.signup_hint.read(cx).value().encode_utf16().count())));
            let policy = view.policy;
            let mut requirements = Vec::new();
            if policy.min_length > 0 {
                requirements.push(trf!("At least {} characters", policy.min_length));
            }
            if policy.min_complexity > 0 {
                requirements.push(trf!(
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
                    requirements.push(label.into());
                }
            }
            if !requirements.is_empty() {
                card = card.child(
                    div()
                        .text_size(px(design::FONT_BODY))
                        .text_color(rgb(MUTED))
                        .child(tr("Organization password requirements"))
                        .children(requirements.into_iter().map(|text| div().child(text))),
                );
            }
            card = card
                .child(
                    Checkbox::new("change-password-breaches")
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
                    primary_action("change-master-password", tr("Change master password"))
                        .loading(busy)
                        .disabled(busy)
                        .on_click(cx.listener(|this, _, window, cx| {
                            this.submit_password_change(window, cx)
                        })),
                );
        }
        card = card
            .child(
                text_link(
                    "logout-password-change",
                    if view.reason == Reason::Voluntary && !updated {
                        tr("Cancel")
                    } else {
                        tr("Log out")
                    },
                )
                .disabled(busy)
                .on_click(
                    cx.listener(|this, _, window, cx| this.logout_password_change_ui(window, cx)),
                ),
            )
            .child(self.messages());
        div()
            .size_full()
            .key_context("HarborPasswordChange")
            .on_action(cx.listener(|this, _: &CancelPasswordChange, window, cx| {
                if !window.has_active_dialog(cx) {
                    this.logout_password_change_ui(window, cx);
                }
            }))
            .bg(rgb(design::BACKGROUND))
            .flex()
            .items_center()
            .justify_center()
            .child(self.auth_card(card))
            .into_any_element()
    }
}
