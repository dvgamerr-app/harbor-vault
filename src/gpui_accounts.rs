//! Native account selection uses retained sessions and actual backend route identities.
use super::*;
use harbor_vault::desktop::{AccountSwitch, MAX_SERVER_ACCOUNTS, SessionActivity};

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
    pub(super) fn account_switcher(&self, dark: bool, cx: &mut Context<Self>) -> impl IntoElement {
        let view = cx.entity().downgrade();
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
                .label("Switch accounts")
                .when(dark, |button| button.custom(nav_style(cx)))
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
                .w(px(320.))
                .max_h(px(420.))
                .overflow_y_scroll()
                .p_1()
                .flex()
                .flex_col()
                .gap_1();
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
                        .w_full()
                        .h(px(60.))
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap_2()
                                .w_full()
                                .child(
                                    div()
                                        .w_8()
                                        .h_8()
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
                                                .text_xs()
                                                .text_color(rgb(MUTED))
                                                .truncate()
                                                .child(entry.host),
                                        ),
                                )
                                .child(
                                    div()
                                        .rounded_md()
                                        .px_2()
                                        .py_1()
                                        .text_xs()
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
                    .mt_1()
                    .pt_1()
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
                menu = menu.child(div().px_3().py_1().text_xs().text_color(rgb(MUTED)).child(
                    if this.account_scan.is_some() {
                        "Checking saved accounts…"
                    } else if !this.account_errors.is_empty() {
                        "Saved accounts are unavailable."
                    } else {
                        "Account limit reached (5)."
                    },
                ));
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
