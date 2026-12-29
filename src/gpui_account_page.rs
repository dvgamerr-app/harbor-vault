//! Account settings: fingerprint phrase, devices, master password and account deletion.
use super::*;
use harbor_vault::account_page::AccountPage;
use harbor_vault::locale::tr;
use harbor_vault::trf;

#[derive(Default)]
pub(super) struct AccountPageUi {
    page: Option<AccountPage>,
    /// The password or emailed code that confirms the deletion.
    secret: Option<Entity<InputState>>,
}

impl VaultUi {
    pub(super) fn apply_account_page(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let page = self
            .backend
            .as_ref()
            .and_then(|backend| backend.account_page().cloned());
        self.account_page.secret = match &page {
            Some(AccountPage::Delete { has_password, .. }) => {
                self.account_page.secret.take().or_else(|| {
                    let label = if *has_password {
                        tr("Master password")
                    } else {
                        tr("Verification code")
                    };
                    Some(input(window, cx, label, true))
                })
            }
            _ => None,
        };
        self.account_page.page = page;
    }

    pub(super) fn close_account_page(&mut self, cx: &mut Context<Self>) {
        self.account_page = AccountPageUi::default();
        if let Some(backend) = &mut self.backend {
            backend.close_account_page();
        }
        cx.notify();
    }

    /// Forgets a typed password or code when its form is left.
    pub(super) fn leave_account_deletion(&mut self, cx: &mut Context<Self>) {
        if self.account_page.secret.is_some() {
            self.close_account_page(cx);
        }
    }

    fn start_password_change(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.opened || !self.remote || self.job.is_some() || !self.navigate(cx) {
            return;
        }
        #[cfg(target_os = "windows")]
        if let Some(runtime) = &self.sharing
            && let Err(error) = runtime.control().locked(None)
        {
            self.sharing_notice = format!("Shared unlock: {error:#}");
        }
        // Hides the vault without locking the backend, which still has to ask the server.
        self.reset_session_view(SessionReset::Navigation, window, cx);
        self.start_job(
            JobKind::ChangeStart,
            |backend| backend.start_password_change(),
            cx,
        );
    }

    fn delete_account(&mut self, cx: &mut Context<Self>) {
        let Some(secret) = self.account_page.secret.clone() else {
            return;
        };
        if !self.opened || self.job.is_some() {
            return;
        }
        let secret = Zeroizing::new(secret.read(cx).value().to_string());
        self.start_job(
            JobKind::DeleteAccount,
            move |backend| backend.delete_account(&secret),
            cx,
        );
    }

    pub(super) fn account_settings(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let busy = self.job.is_some();
        let load =
            |id: &'static str, label: &'static str, load: fn(&mut DesktopVault) -> Result<()>| {
                action(id, label)
                    .disabled(busy)
                    .on_click(cx.listener(move |this, _, _, cx| {
                        if this.opened && this.remote && this.job.is_none() {
                            this.start_job(JobKind::AccountPage, load, cx);
                        }
                    }))
            };
        div()
            .flex()
            .flex_col()
            .gap(px(design::SPACE_3))
            .child(
                div()
                    .text_size(px(design::FONT_SECTION))
                    .font_weight(gpui::FontWeight::SEMIBOLD)
                    .child(tr("Account")),
            )
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .gap(px(design::SPACE_2))
                    .child(
                        action("change-password", tr("Change master password"))
                            .disabled(busy)
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.start_password_change(window, cx)
                            })),
                    )
                    .child(load(
                        "show-fingerprint",
                        tr("Fingerprint phrase"),
                        DesktopVault::load_fingerprint,
                    ))
                    .child(load(
                        "show-devices",
                        tr("Devices"),
                        DesktopVault::load_devices,
                    ))
                    .child(
                        danger_outline("delete-account", tr("Delete account"))
                            .disabled(busy)
                            .on_click(cx.listener(|this, _, _, cx| {
                                if this.opened && this.remote && this.job.is_none() {
                                    this.start_job(
                                        JobKind::AccountPage,
                                        DesktopVault::prepare_account_deletion,
                                        cx,
                                    );
                                }
                            })),
                    ),
            )
            .children(self.account_page.page.as_ref().map(|page| {
                let close = action("close-account-page", tr("Close"))
                    .disabled(busy)
                    .on_click(cx.listener(|this, _, _, cx| this.close_account_page(cx)));
                match page {
                    AccountPage::Fingerprint(phrase) => div()
                        .flex()
                        .flex_col()
                        .items_start()
                        .gap(px(design::SPACE_2))
                        .child(div().w_full().child(detail(
                            tr("YOUR ACCOUNT'S FINGERPRINT PHRASE"),
                            phrase.clone(),
                        )))
                        .child(close),
                    AccountPage::Devices(devices) => self.device_list(devices, cx).child(close),
                    AccountPage::Delete {
                        owns_organizations,
                        has_password,
                    } => self
                        .deletion_form(*owns_organizations, *has_password, cx)
                        .child(close),
                }
            }))
    }

    fn device_list(
        &self,
        devices: &[harbor_vault::account_page::Device],
        cx: &mut Context<Self>,
    ) -> gpui::Div {
        div()
            .flex()
            .flex_col()
            .items_start()
            .gap(px(design::SPACE_2))
            .children(devices.iter().enumerate().map(|(index, device)| {
                let state = if device.current {
                    Some(tr("Current session"))
                } else if device.pending {
                    Some(tr("Request pending"))
                } else {
                    None
                };
                let mut notes: Vec<String> = Vec::new();
                notes.extend(device.trusted.then(|| tr("Trusted").to_owned()));
                if !device.current
                    && let Some(activity) = device.activity().map(tr)
                {
                    notes.push(trf!("Recently active: {activity}"));
                }
                notes.push(trf!("First login: {}", medium_date(device.first_login)));
                div()
                    .w_full()
                    .p(px(design::SPACE_3))
                    .rounded(px(design::CONTROL_RADIUS))
                    .border_1()
                    .border_color(rgb(LINE))
                    .flex()
                    .items_center()
                    .gap(px(design::SPACE_3))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .child(device.name.clone())
                            .children(state.map(|state| {
                                div()
                                    .text_size(px(design::FONT_CAPTION))
                                    .text_color(rgb(design::BRAND))
                                    .child(state)
                            }))
                            .child(
                                div()
                                    .text_size(px(design::FONT_CAPTION))
                                    .text_color(rgb(MUTED))
                                    .children(notes),
                            ),
                    )
                    .when(device.pending, |row| {
                        row.child(
                            action(format!("review-device-{index}"), tr("Review"))
                                .disabled(self.job.is_some())
                                .on_click(
                                    cx.listener(|this, _, _, cx| this.load_login_approval(cx)),
                                ),
                        )
                    })
            }))
    }

    fn deletion_form(
        &self,
        owns_organizations: bool,
        has_password: bool,
        cx: &mut Context<Self>,
    ) -> gpui::Div {
        let busy = self.job.is_some();
        div()
            .flex()
            .flex_col()
            .items_start()
            .gap(px(design::SPACE_3))
            .child(tr("Proceed below to delete your account and all vault data."))
            .child(
                div()
                    .text_color(rgb(design::DANGER))
                    .child(tr("Deleting your account is permanent. It cannot be undone.")),
            )
            .when(owns_organizations, |form| {
                form.child(div().text_color(rgb(design::DANGER)).child(tr("You are the owner of at least one organization. Deleting your account will also delete any organizations you are the sole owner of.")))
            })
            .when(!has_password, |form| {
                form.child(
                    action("send-deletion-code", tr("Send code"))
                        .disabled(busy)
                        .on_click(cx.listener(|this, _, _, cx| {
                            if this.opened && this.job.is_none() {
                                this.start_job(
                                    JobKind::DeleteAccountCode,
                                    |backend| backend.send_deletion_code(),
                                    cx,
                                );
                            }
                        })),
                )
            })
            .children(self.account_page.secret.as_ref().map(|secret| {
                div().w_full().flex().flex_col().child(field(
                    if has_password {
                        tr("Master password")
                    } else {
                        tr("Verification code")
                    },
                    secret,
                    busy,
                ))
            }))
            .child(
                danger_action("confirm-delete-account", tr("Delete account"))
                    .disabled(busy)
                    .on_click(cx.listener(|this, _, _, cx| this.delete_account(cx))),
            )
    }
}
