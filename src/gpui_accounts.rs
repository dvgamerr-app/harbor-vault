//! Native account selection uses retained sessions and actual backend route identities.
use super::*;
use harbor_vault::desktop::{AccountSwitch, MAX_SERVER_ACCOUNTS, SessionActivity};

const ACCOUNT_MENU_WIDTH: f32 = 320.;

pub(super) struct AccountEntry {
    pub identity: ActiveAccount,
    pub title: String,
    pub host: String,
    pub status: &'static str,
}
impl VaultUi {
    pub(super) fn account_entries(&self) -> Vec<AccountEntry> {
        let retained = self.account_sessions.inactive_unlocked();
        let active = self
            .backend
            .as_ref()
            .and_then(|backend| backend.active_account().ok());
        let mut identities = self
            .saved_accounts
            .iter()
            .cloned()
            .map(ActiveAccount::Saved)
            .collect::<Vec<_>>();
        for identity in retained.iter().chain(active.iter()) {
            if !identities.contains(identity) {
                identities.push(identity.clone());
            }
        }
        if !identities.contains(&ActiveAccount::Local {}) {
            identities.push(ActiveAccount::Local {});
        }
        identities
            .into_iter()
            .map(|identity| {
                let unlocked = active.as_ref() == Some(&identity) || retained.contains(&identity);
                let (title, host, status) = match &identity {
                    ActiveAccount::Saved(account) => (
                        account.email.clone(),
                        account_host(account),
                        if unlocked { "Unlocked" } else { "Locked" },
                    ),
                    ActiveAccount::Local {} => (
                        "Local vault".into(),
                        "This device".into(),
                        if unlocked {
                            "Unlocked"
                        } else if self.local_exists {
                            "Locked"
                        } else {
                            "Create"
                        },
                    ),
                };
                AccountEntry {
                    identity,
                    title,
                    host,
                    status,
                }
            })
            .collect()
    }
    pub(super) fn can_add_account(&self) -> bool {
        self.account_scan.is_none()
            && self.account_errors.is_empty()
            && self
                .account_entries()
                .iter()
                .filter(|entry| matches!(entry.identity, ActiveAccount::Saved(_)))
                .count()
                < MAX_SERVER_ACCOUNTS
    }
    pub(super) fn switch_to_account(
        &mut self,
        target: Option<ActiveAccount>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.account_menu_open = false;
        if self.job.is_some() {
            cx.notify();
            return;
        }
        if target.is_none() && !self.can_add_account() {
            self.error="Cannot add another account while the limit is reached or saved accounts are unavailable.".into();
            cx.notify();
            return;
        }
        if self
            .backend
            .as_ref()
            .is_some_and(|backend| backend.selected_account() == target)
            && (self.opened || target.is_none())
        {
            cx.notify();
            return;
        }
        if !self.opened && self.auth_route != AuthRoute::Credentials {
            self.error = "Finish or cancel sign-in before switching accounts.".into();
            cx.notify();
            return;
        }
        if !self.navigate(cx) {
            cx.notify();
            return;
        }
        self.restore_pending = false;
        let activity = SessionActivity {
            idle_since: self.last_input,
            suppressed_until: self.sharing_suppressed_until,
        };
        let (send, receive) = std::sync::mpsc::channel();
        self.start_job(
            JobKind::SwitchAccount,
            move |backend| {
                let status = backend.switch_account_with_activity(target.as_ref(), activity)?;
                let _ = send.send(status);
                if status == AccountSwitch::Unlocked && backend.is_remote() {
                    backend.sync()?;
                }
                Ok(())
            },
            cx,
        );
        if let Some(job) = self.job.as_mut() {
            job.navigation = Some(receive);
            self.reset_session_view(SessionReset::Navigation, window, cx);
        }
        cx.notify();
    }
    pub(super) fn configure_account_route(
        &mut self,
        selected: Option<&ActiveAccount>,
        status: Option<AccountSwitch>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.clear_passwords(window, cx);
        #[cfg(target_os = "windows")]
        {
            self.sharing_selected = match selected {
                Some(ActiveAccount::Saved(account)) => Some(account.clone()),
                _ => None,
            };
        }
        match selected {
            Some(ActiveAccount::Saved(account)) => {
                self.server_mode = true;
                self.saved_mode = status != Some(AccountSwitch::LoggedOut);
                self.server_choice = match account.address.as_str() {
                    "Bitwarden US" => "Bitwarden US",
                    "Bitwarden EU" => "Bitwarden EU",
                    _ => "Self-hosted",
                };
                self.email.update(cx, |state, cx| {
                    state.set_value(account.email.clone(), window, cx)
                });
                self.address.update(cx, |state, cx| {
                    state.set_value(
                        if self.server_choice == "Self-hosted" {
                            account.address.clone()
                        } else {
                            String::new()
                        },
                        window,
                        cx,
                    )
                });
                if let Some(index) = self
                    .saved_accounts
                    .iter()
                    .position(|known| known == account)
                {
                    let active = self.saved_accounts.remove(index);
                    self.saved_accounts.insert(0, active);
                }
            }
            Some(ActiveAccount::Local {}) => {
                self.server_mode = false;
                self.saved_mode = false;
            }
            None => {
                self.server_mode = true;
                self.saved_mode = false;
                // Keep the server the user picked last instead of resetting to US.
                let remembered = match harbor_vault::login_prefs::load(&self.path) {
                    Ok(prefs) => prefs.unwrap_or_default(),
                    Err(error) => {
                        self.preference_notice =
                            format!("Cannot restore sign-in choice: {error:#}");
                        harbor_vault::login_prefs::LoginPrefs::default()
                    }
                };
                self.server_choice = if remembered.server_choice.is_empty() {
                    "Bitwarden US"
                } else {
                    super::server_choice_of(&remembered.server_choice)
                };
                self.host_ready =
                    self.server_choice == "Self-hosted" && !remembered.address.is_empty();
                self.email
                    .update(cx, |state, cx| state.set_value("", window, cx));
                self.address.update(cx, |state, cx| {
                    state.set_value(remembered.address, window, cx)
                });
            }
        }
    }
    fn current_account_label(&self, cx: &App) -> (String, String) {
        let selected = self
            .backend
            .as_ref()
            .and_then(|backend| backend.selected_account());
        if let Some(entry) = self
            .account_entries()
            .into_iter()
            .find(|entry| Some(&entry.identity) == selected.as_ref())
        {
            return (entry.title, entry.host);
        }
        if self.remote {
            (
                self.email.read(cx).value().to_string(),
                if self.server_choice == "Self-hosted" {
                    self.address.read(cx).value().to_string()
                } else {
                    self.server_choice.to_owned()
                },
            )
        } else {
            ("Local vault".into(), "This device".into())
        }
    }

    pub(super) fn account_footer(&self, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .border_t_1()
            .border_color(rgb(0x314477))
            .pt(px(design::SPACE_2))
            .flex()
            .flex_col()
            .gap(px(design::SPACE_2))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(design::SPACE_1))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .child(self.account_switcher(true, cx)),
                    )
                    .child(
                        Button::new("lock")
                            .custom(nav_style(cx))
                            .w(px(design::CONTROL_HEIGHT))
                            .h(px(design::CONTROL_HEIGHT))
                            .icon(
                                gpui_component::Icon::default()
                                    .path("icons/lock.svg")
                                    .size(px(18.)),
                            )
                            .tooltip("Lock vault · Ctrl / Cmd + L")
                            .on_click(cx.listener(|this, _, window, cx| this.lock(window, cx))),
                    ),
            )
            .when(self.confirm_sign_out, |footer| {
                footer
                    .child(
                        div()
                            .p(px(design::SPACE_2))
                            .whitespace_normal()
                            .child("Remove this account’s saved vault from this device?"),
                    )
                    .child(
                        div()
                            .flex()
                            .gap(px(design::SPACE_1))
                            .child(
                                Button::new("confirm-sign-out")
                                    .custom(nav_style(cx))
                                    .label("Sign out")
                                    .disabled(self.job.is_some())
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        if !this.remote
                                            || this.job.is_some()
                                            || !this.confirm_sign_out
                                        {
                                            return;
                                        }
                                        this.confirm_sign_out = false;
                                        this.start_job(
                                            JobKind::SignOut,
                                            |backend| backend.sign_out(),
                                            cx,
                                        );
                                    })),
                            )
                            .child(
                                Button::new("cancel-sign-out")
                                    .custom(nav_style(cx))
                                    .label("Cancel")
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.confirm_sign_out = false;
                                        cx.notify();
                                    })),
                            ),
                    )
            })
    }

    pub(super) fn account_switcher(&self, dark: bool, cx: &mut Context<Self>) -> impl IntoElement {
        let view = cx.entity().downgrade();
        let (title, host) = if dark {
            self.current_account_label(cx)
        } else if self.server_mode {
            (
                self.email.read(cx).value().to_string(),
                if self.server_choice == "Self-hosted" {
                    self.address.read(cx).value().to_string()
                } else {
                    self.server_choice.to_owned()
                },
            )
        } else {
            ("Local vault".into(), "This device".into())
        };
        // The sign-in card names a remembered vault; before that there is none to name.
        let chip = dark || self.saved_mode || (!self.server_mode && self.local_exists);
        let width = if dark {
            design::SIDEBAR_WIDTH - 2. * design::SPACE_3 - design::CONTROL_HEIGHT - design::SPACE_1
        } else {
            430.
        };
        let initial = title
            .chars()
            .next()
            .map(|letter| letter.to_uppercase().collect::<String>())
            .unwrap_or_default();
        Popover::new(if dark {
            "sidebar-accounts"
        } else {
            "login-accounts"
        })
        .open(self.account_menu_open)
        .on_open_change(cx.listener(|this, open, _, cx| {
            this.account_menu_open = *open && this.job.is_none();
            cx.notify();
        }))
        .trigger(
            Button::new("switch-account")
                .when(!chip, |button| {
                    button
                        .link()
                        .text_color(rgb(design::BRAND))
                        .label("Use a saved account")
                })
                .when(chip, |button| {
                    let button = if dark {
                        button.custom(nav_style(cx))
                    } else {
                        button.outline()
                    };
                    button
                        .w_full()
                        .h(px(64.))
                        .px(px(design::SPACE_2))
                        .tooltip(format!("{title} · {host} · Account menu"))
                        .child(
                            div()
                                .w(px(width - 2. * design::SPACE_2 - 2.))
                                .min_w_0()
                                .flex()
                                .items_center()
                                .gap(px(design::SPACE_2))
                                .child(
                                    div()
                                        .size(px(32.))
                                        .flex_none()
                                        .rounded_full()
                                        .bg(rgb(design::NAV_SELECTED))
                                        .text_color(rgb(0xffffff))
                                        .flex()
                                        .items_center()
                                        .justify_center()
                                        .child(initial),
                                )
                                .child(
                                    div()
                                        .flex_1()
                                        .min_w_0()
                                        .flex()
                                        .flex_col()
                                        .text_left()
                                        .child(
                                            div()
                                                .truncate()
                                                .text_size(px(design::FONT_LABEL))
                                                .child(title),
                                        )
                                        .child(
                                            div()
                                                .truncate()
                                                .text_size(px(design::FONT_CAPTION))
                                                .text_color(rgb(if dark {
                                                    0xb4c2d4
                                                } else {
                                                    MUTED
                                                }))
                                                .child(host),
                                        ),
                                )
                                .child(
                                    gpui_component::Icon::default()
                                        .path("icons/chevron-down.svg")
                                        .size(px(12.)),
                                ),
                        )
                })
                .disabled(self.job.is_some()),
        )
        .content(move |_, _, cx| {
            let Some(view) = view.upgrade() else {
                return div().into_any_element();
            };
            let this = view.read(cx);
            let selected = this
                .backend
                .as_ref()
                .and_then(|backend| backend.selected_account());
            let entries = this.account_entries();
            let mut menu = div()
                .id("account-menu")
                .w(px(ACCOUNT_MENU_WIDTH))
                .max_h(px(420.))
                .overflow_y_scroll()
                .p(px(design::SPACE_1))
                .flex()
                .flex_col()
                .gap(px(design::SPACE_1));
            if dark {
                let (title, host) = this.current_account_label(cx);
                menu = menu
                    .child(
                        div()
                            .px(px(design::SPACE_3))
                            .py(px(design::SPACE_2))
                            .flex()
                            .flex_col()
                            .child(
                                div()
                                    .truncate()
                                    .font_weight(gpui::FontWeight::SEMIBOLD)
                                    .child(title),
                            )
                            .child(
                                div()
                                    .truncate()
                                    .text_size(px(design::FONT_CAPTION))
                                    .text_color(rgb(MUTED))
                                    .child(host),
                            ),
                    )
                    .child(
                        div()
                            .px(px(design::SPACE_3))
                            .py(px(design::SPACE_1))
                            .text_size(px(design::FONT_CAPTION))
                            .text_color(rgb(MUTED))
                            .child("Switch account"),
                    );
            }
            for (index, entry) in entries
                .into_iter()
                .filter(|entry| Some(&entry.identity) != selected.as_ref())
                .enumerate()
            {
                let target = entry.identity;
                let handle = view.downgrade();
                let initial = entry
                    .title
                    .chars()
                    .next()
                    .map(|letter| letter.to_uppercase().collect::<String>())
                    .unwrap_or_default();
                menu = menu.child(
                    Button::new(SharedString::from(format!("account-option-{index}")))
                        .ghost()
                        .tooltip(format!("{} · {}", entry.title, entry.host))
                        .w_full()
                        .px(px(design::SPACE_3))
                        .justify_start()
                        .overflow_hidden()
                        .h(px(60.))
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(design::SPACE_2))
                                .w(px(ACCOUNT_MENU_WIDTH
                                    - 2. * design::SPACE_1
                                    - 2. * design::SPACE_3
                                    - 2.))
                                .min_w_0()
                                .child(
                                    div()
                                        .size(px(32.))
                                        .flex_none()
                                        .rounded_full()
                                        .bg(rgb(design::BRAND))
                                        .text_color(rgb(0xffffff))
                                        .flex()
                                        .items_center()
                                        .justify_center()
                                        .child(initial),
                                )
                                .child(
                                    div()
                                        .flex_1()
                                        .min_w_0()
                                        .flex()
                                        .flex_col()
                                        .text_left()
                                        .child(div().truncate().child(entry.title))
                                        .child(
                                            div()
                                                .text_size(px(design::FONT_CAPTION))
                                                .text_color(rgb(MUTED))
                                                .truncate()
                                                .child(entry.host),
                                        ),
                                )
                                .child(
                                    div()
                                        .flex_none()
                                        .rounded(px(design::CONTROL_RADIUS))
                                        .px(px(design::SPACE_2))
                                        .py(px(design::SPACE_1))
                                        .text_size(px(design::FONT_CAPTION))
                                        .bg(rgb(0xe9edf5))
                                        .text_color(rgb(INK))
                                        .child(entry.status),
                                ),
                        )
                        .on_click(move |_, window, cx| {
                            let _ = handle.update(cx, |this, cx| {
                                this.switch_to_account(Some(target.clone()), window, cx)
                            });
                        }),
                );
            }
            let handle = view.downgrade();
            let can_add = this.can_add_account();
            menu = menu.child(
                div()
                    .border_t_1()
                    .border_color(rgb(LINE))
                    .mt(px(design::SPACE_1))
                    .pt(px(design::SPACE_1))
                    .child(
                        Button::new("add-account")
                            .ghost()
                            .w_full()
                            .label("+ Add account")
                            .disabled(!can_add)
                            .on_click(move |_, window, cx| {
                                let _ = handle.update(cx, |this, cx| {
                                    this.switch_to_account(None, window, cx)
                                });
                            }),
                    ),
            );
            if !can_add {
                menu = menu.child(
                    div()
                        .px(px(design::SPACE_3))
                        .py(px(design::SPACE_1))
                        .text_size(px(design::FONT_CAPTION))
                        .text_color(rgb(MUTED))
                        .child(if this.account_scan.is_some() {
                            "Checking saved accounts…"
                        } else if !this.account_errors.is_empty() {
                            "Saved accounts are unavailable."
                        } else {
                            "Account limit reached (5)."
                        }),
                );
            }
            if dark && this.remote {
                let owner = view.downgrade();
                menu = menu.child(
                    div()
                        .border_t_1()
                        .border_color(rgb(LINE))
                        .pt(px(design::SPACE_1))
                        .child(
                            Button::new("sign-out")
                                .ghost()
                                .w_full()
                                .justify_start()
                                .label("Sign out…")
                                .on_click(move |_, _, cx| {
                                    let _ = owner.update(cx, |this, cx| {
                                        this.account_menu_open = false;
                                        if this.remote && this.job.is_none() && this.navigate(cx) {
                                            this.confirm_sign_out = true;
                                        }
                                        cx.notify();
                                    });
                                }),
                        ),
                );
            }
            menu.into_any_element()
        })
    }
}
fn account_host(account: &server::SavedAccount) -> String {
    match account.address.as_str() {
        "Bitwarden US" => "bitwarden.com".into(),
        "Bitwarden EU" => "bitwarden.eu".into(),
        address => reqwest::Url::parse(address)
            .ok()
            .and_then(|url| {
                url.host_str().map(|host| {
                    format!(
                        "{host}{}",
                        url.port()
                            .map(|port| format!(":{port}"))
                            .unwrap_or_default()
                    )
                })
            })
            .unwrap_or_else(|| address.to_owned()),
    }
}
