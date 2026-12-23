//! Native known-device gate and fingerprint waiting view; approval IO runs in a worker.
use super::{AuthRoute, CancelLogin, INK, JobKind, LINE, MUTED, VaultUi, action};
use gpui::{Context, IntoElement, Window, div, prelude::*, px, rgb};
use gpui_component::scroll::ScrollableElement;
use gpui_component::{Disableable, button::ButtonVariants};
use harbor_vault::{design, login_challenge::LoginControl, server};
use std::sync::{
    Arc,
    mpsc::{self, Receiver, TryRecvError},
};

pub(super) struct KnownLookup {
    account: server::SavedAccount,
    control: Arc<LoginControl>,
    receiver: Receiver<anyhow::Result<bool>>,
}
impl Drop for KnownLookup {
    fn drop(&mut self) {
        self.control.cancel();
    }
}
impl VaultUi {
    fn device_account(&self, cx: &Context<Self>) -> Option<server::SavedAccount> {
        server::Endpoints::new(&self.server_address(cx))
            .and_then(|endpoints| {
                server::SavedAccount::from_endpoints(&endpoints, &self.email.read(cx).value())
            })
            .ok()
    }
    pub(super) fn clear_known_device_lookup(&mut self) {
        self.known_lookup = None;
        self.known_device = None;
    }
    pub(super) fn device_login_available(&self, cx: &Context<Self>) -> bool {
        self.server_mode
            && !self.saved_mode
            && self.auth_route == AuthRoute::Credentials
            && self.login_step.is_none()
            && self
                .known_device
                .as_ref()
                .is_some_and(|account| Some(account) == self.device_account(cx).as_ref())
    }
    pub(super) fn check_known_device(&mut self, cx: &mut Context<Self>) {
        if self.opened
            || !self.server_mode
            || self.saved_mode
            || self.auth_route != AuthRoute::Credentials
            || self.login_step.is_some()
            || self.job.is_some()
        {
            return;
        }
        let Some(account) = self.device_account(cx) else {
            return;
        };
        if self
            .known_lookup
            .as_ref()
            .is_some_and(|lookup| lookup.account == account)
        {
            return;
        }
        self.clear_known_device_lookup();
        let control = Arc::new(LoginControl::default());
        let worker_control = control.clone();
        let worker_account = account.clone();
        let (sender, receiver) = mpsc::sync_channel(1);
        std::thread::spawn(move || {
            let result = server::device_id().and_then(|device| {
                harbor_vault::device_login::known_device(
                    &worker_account.address,
                    &worker_account.email,
                    &device,
                    &worker_control,
                )
            });
            let _ = sender.send(result);
        });
        self.known_lookup = Some(KnownLookup {
            account,
            control,
            receiver,
        });
    }
    pub(super) fn poll_device_login(&mut self, cx: &mut Context<Self>) {
        if let Some(lookup) = &self.known_lookup {
            let result = match lookup.receiver.try_recv() {
                Ok(result) => Some(result),
                Err(TryRecvError::Empty) => None,
                Err(TryRecvError::Disconnected) => Some(Err(anyhow::anyhow!(
                    "Known-device check stopped unexpectedly"
                ))),
            };
            if let Some(result) = result {
                let lookup = self.known_lookup.take().expect("Lookup is present");
                if self.device_account(cx).as_ref() == Some(&lookup.account) {
                    match result {
                        Ok(true) => self.known_device = Some(lookup.account.clone()),
                        Ok(false) => self.known_device = None,
                        Err(error) => {
                            eprintln!("Cannot check login-with-device availability: {error:#}");
                            self.known_device = None;
                        }
                    }
                    cx.notify();
                }
            }
        }
        if self.job.is_some() || self.auth_route != AuthRoute::Device {
            return;
        }
        let Some(backend) = &mut self.backend else {
            return;
        };
        let ready = backend.device_login_ready();
        let view = backend.device_login_view();
        if self.device_view != view {
            self.device_view = view;
            cx.notify();
        }
        if ready {
            self.start_job(
                JobKind::DeviceCheck,
                |backend| backend.poll_device_login(),
                cx,
            );
        }
    }
    pub(super) fn start_device_login_ui(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.opened || self.job.is_some() || !self.device_login_available(cx) {
            return;
        }
        let address = self.server_address(cx);
        let email = self.email.read(cx).value().to_string();
        if let Some(control) = self.login_control.take() {
            control.cancel();
        }
        self.reset_auth_inputs(window, cx);
        self.auth_route = AuthRoute::Device;
        self.restore_pending = false;
        self.saved_mode = false;
        let control = Arc::new(LoginControl::default());
        self.login_control = Some(control.clone());
        self.sso_focus.focus(window);
        self.start_job(
            JobKind::DeviceStart,
            move |backend| backend.start_device_login(&address, &email, control),
            cx,
        );
    }
    fn back_from_device_login(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.job.is_some() {
            return;
        }
        if let Some(backend) = &mut self.backend {
            backend.cancel_login();
        }
        if let Some(control) = self.login_control.take() {
            control.cancel();
        }
        self.reset_auth_inputs(window, cx);
        self.auth_route = AuthRoute::Credentials;
        self.error.clear();
        self.status.clear();
        self.email.update(cx, |state, cx| state.focus(window, cx));
        cx.notify();
    }
    pub(super) fn apply_device_login_result(
        &mut self,
        kind: JobKind,
        cancelled: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let view = self
            .backend
            .as_ref()
            .and_then(|backend| backend.device_login_view());
        if cancelled {
            self.device_view = None;
            return;
        }
        if let Some(view) = view {
            self.auth_route = AuthRoute::Device;
            self.device_view = Some(view);
            self.restore_pending = false;
            self.saved_mode = false;
            return;
        }
        if self.auth_route == AuthRoute::Device {
            self.auth_route = AuthRoute::Credentials;
            self.device_view = None;
            if self.login_step.is_none() {
                self.reset_auth_inputs(window, cx);
                self.email.update(cx, |state, cx| state.focus(window, cx));
            }
        }
        if matches!(kind, JobKind::DeviceStart | JobKind::DeviceCheck) && self.opened {
            self.status = "Vault opened".into();
        }
    }
    pub(super) fn device_login_card(&self, cx: &mut Context<Self>) -> gpui::AnyElement {
        let busy = self.job.is_some();
        let view = self.device_view.as_ref();
        let mut card = div()
            .id("device-login-card")
            .key_context("HarborLoginVerification")
            .track_focus(&self.sso_focus)
            .on_action(cx.listener(|this, _: &CancelLogin, window, cx| {
                this.cancel_pending_login(window, cx)
            }))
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
                    .child("Log in with device"),
            );
        if let Some(view) = view {
            card=card.child(view.email.clone()).child("A notification has been sent to your logged-in devices. Approve this login from another device.")
                .child(div().text_size(px(design::FONT_BODY)).text_color(rgb(MUTED)).child("Verify that this fingerprint phrase matches the phrase shown on your other device."))
                .child(div().p(px(design::SPACE_4)).bg(rgb(design::BACKGROUND)).rounded(px(design::PANEL_RADIUS)).child(view.fingerprint.clone()))
                .child(action("device-management","Manage your devices").link().on_click(cx.listener(|this,_,_,cx| {
                    if let Some(view)=&this.device_view {cx.open_url(&view.device_management_url);}
                })));
            if let Some(error) = &view.connection_error {
                card = card.child(
                    div()
                        .text_size(px(design::FONT_BODY))
                        .text_color(rgb(0xa13333))
                        .child(error.clone()),
                );
            }
        } else {
            card = card.child("Sending login notification…");
        }
        card = card
            .when(view.is_some_and(|view| view.can_resend), |card| {
                card.child(
                    action("resend-device-notification", "Resend notification")
                        .disabled(busy)
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.start_job(
                                JobKind::DeviceResend,
                                |backend| backend.resend_device_notification(),
                                cx,
                            )
                        })),
                )
            })
            .child(
                div()
                    .text_size(px(design::FONT_BODY))
                    .text_color(rgb(MUTED))
                    .child("Need another option?"),
            )
            .child(
                action("device-all-options", "View all log in options")
                    .link()
                    .disabled(busy)
                    .on_click(
                        cx.listener(|this, _, window, cx| this.back_from_device_login(window, cx)),
                    ),
            )
            .child(
                action("cancel-device-login", "Cancel").on_click(
                    cx.listener(|this, _, window, cx| this.cancel_pending_login(window, cx)),
                ),
            )
            .when(!self.error.is_empty(), |card| {
                card.child(
                    div()
                        .text_size(px(design::FONT_BODY))
                        .text_color(rgb(0xa13333))
                        .child(self.error.clone()),
                )
            });
        div()
            .size_full()
            .bg(rgb(design::BACKGROUND))
            .flex()
            .items_center()
            .justify_center()
            .child(card)
            .into_any_element()
    }
}
