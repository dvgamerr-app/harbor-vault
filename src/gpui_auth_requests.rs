//! Source login-request review dialog for an already unlocked server account.
use super::{
    CancelLoginApproval, JobKind, VaultUi, action, detail, primary_action, vault_transfer,
};
use gpui::{Context, IntoElement, Render, Window, div, prelude::*};
use gpui_component::{Disableable, WindowExt};
use harbor_vault::design;
use harbor_vault::locale::tr;
use harbor_vault::look::px;
use harbor_vault::trf;
use std::sync::Arc;

pub(super) struct LoginApprovalBody {
    owner: gpui::WeakEntity<VaultUi>,
}
impl Render for LoginApprovalBody {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let Some(owner) = self.owner.upgrade() else {
            return div().into_any_element();
        };
        owner.update(cx, |this, cx| this.login_approval_view(window, cx))
    }
}
impl VaultUi {
    pub(super) fn load_login_approval(&mut self, cx: &mut Context<Self>) {
        if !self.opened || !self.remote || self.job.is_some() {
            return;
        }
        self.push.approval_reviewed();
        self.start_job(
            JobKind::LoadLoginApproval,
            |backend| backend.load_login_request(),
            cx,
        );
    }
    fn close_login_approval(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.login_approval_review = None;
        if let Some(backend) = &mut self.backend {
            backend.close_login_request();
        }
        if let Some(job) = &self.job
            && matches!(job.kind, JobKind::AnswerLoginApproval)
            && let Some(control) = &job.transfer
        {
            control.cancel();
        }
        if self.login_approval_body.take().is_some() {
            window.close_dialog(cx);
        }
        cx.notify();
    }
    pub(super) fn apply_login_approval_result(
        &mut self,
        kind: JobKind,
        cancelled: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !self.opened || cancelled || matches!(kind, JobKind::AnswerLoginApproval) {
            self.close_login_approval(window, cx);
            return;
        }
        if !matches!(kind, JobKind::LoadLoginApproval) {
            return;
        }
        self.login_approval_review = self
            .backend
            .as_ref()
            .and_then(|backend| backend.login_request().cloned());
        if self.login_approval_review.is_none() {
            return;
        }
        let owner = cx.entity().downgrade();
        let body = cx.new(|_| LoginApprovalBody {
            owner: owner.clone(),
        });
        self.login_approval_body = Some(body.clone());
        window.open_dialog(cx, move |dialog, _, _| {
            let close = owner.clone();
            dialog
                .title(tr("Login request"))
                .w(px(496.))
                .keyboard(false)
                .child(body.clone())
                .on_close(move |_, window, cx| {
                    if let Err(error) = close.update(cx, |this, cx| {
                        this.login_approval_body = None;
                        this.close_login_approval(window, cx);
                    }) {
                        eprintln!("Login request view closed: {error}");
                    }
                })
                .footer(|_, _, _, _| Vec::<gpui::AnyElement>::new())
        });
        self.login_approval_focus.focus(window);
        cx.notify();
    }
    fn answer_login_approval(&mut self, approve: bool, cx: &mut Context<Self>) {
        if self.job.is_some() || self.login_approval_review.is_none() {
            return;
        }
        let control = Arc::new(vault_transfer::TransferControl::default());
        let worker = control.clone();
        self.start_job_result(
            JobKind::AnswerLoginApproval,
            Some(control),
            move |backend| {
                backend.answer_login_request(approve, &worker)?;
                Ok(None)
            },
            cx,
        );
    }
    fn login_approval_view(&mut self, _: &mut Window, cx: &mut Context<Self>) -> gpui::AnyElement {
        let Some(review) = &self.login_approval_review else {
            return div().into_any_element();
        };
        let busy = self.job.is_some();
        div()
            .key_context("HarborLoginApproval")
            .track_focus(&self.login_approval_focus)
            .on_action(cx.listener(|this, _: &CancelLoginApproval, window, cx| {
                this.close_login_approval(window, cx);
                cx.stop_propagation();
            }))
            .flex()
            .flex_col()
            .gap(px(design::SPACE_4))
            .child(trf!("Access requested for {}", review.email()))
            .child(tr(
                "Confirm access only if the fingerprint phrase matches the requesting device.",
            ))
            .child(detail(
                tr("FINGERPRINT PHRASE"),
                review.fingerprint().into(),
            ))
            .child(detail(tr("DEVICE TYPE"), review.device().into()))
            .child(detail(tr("LOCATION"), review.location().into()))
            .child(detail(tr("TIME"), review.created()))
            .child(
                div()
                    .flex()
                    .gap(px(design::SPACE_2))
                    .child(
                        primary_action("approve-login-request", tr("Confirm access"))
                            .disabled(busy)
                            .on_click(
                                cx.listener(|this, _, _, cx| this.answer_login_approval(true, cx)),
                            ),
                    )
                    .child(
                        action("deny-login-request", tr("Deny access"))
                            .disabled(busy)
                            .on_click(
                                cx.listener(|this, _, _, cx| this.answer_login_approval(false, cx)),
                            ),
                    ),
            )
            .child(self.messages())
            .into_any_element()
    }
}
