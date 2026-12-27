//! Native account selection uses retained sessions and actual backend route identities.
use super::*;
use harbor_vault::desktop::{AccountSwitch, MAX_SERVER_ACCOUNTS, SessionActivity};

const ACCOUNT_MENU_WIDTH: f32 = 320.;
const ACCOUNT_ROW_HEIGHT: f32 = 52.;
/// The sign-in card without its padding and border.
const SIGN_IN_WIDTH: f32 = 430.;

fn avatar(title: &str, size: f32) -> gpui::Div {
    let initial = title
        .chars()
        .next()
        .map(|letter| letter.to_uppercase().collect::<String>())
        .unwrap_or_default();
    div()
        .size(px(size))
        .flex_none()
        .rounded_full()
        .bg(rgb(design::BRAND))
        .text_color(rgb(0xffffff))
        .flex()
        .items_center()
        .justify_center()
        .child(initial)
}

/// An account's name above its server.
fn account_name(title: String, host: String) -> gpui::Div {
    div()
        .flex_1()
        .min_w_0()
        .flex()
        .flex_col()
        .text_left()
        .child(
            div()
                .truncate()
                .font_weight(gpui::FontWeight::MEDIUM)
                .text_color(rgb(design::HEADING))
                .child(title),
        )
        .child(
            div()
                .truncate()
                .text_size(px(design::FONT_CAPTION))
                .text_color(rgb(MUTED))
                .child(host),
        )
}

const MENU_LINE_WIDTH: f32 = ACCOUNT_MENU_WIDTH - 4. * design::SPACE_2 - 2.;

/// The component library sizes a button by its content, so rows state their width.
fn menu_line(width: f32) -> gpui::Div {
    div()
        .w(px(width))
        .min_w_0()
        .flex()
        .items_center()
        .gap(px(design::SPACE_3))
}

fn menu_action(id: &'static str, icon: &'static str, label: &'static str, width: f32) -> AppButton {
    AppButton::new(id, Look::Plain)
        .w_full()
        .justify_start()
        .px(px(design::SPACE_2))
        .child(
            menu_line(width)
                // As wide as an avatar, so every label starts at the same edge.
                .child(
                    div()
                        .w(px(32.))
                        .flex_none()
                        .flex()
                        .justify_center()
                        .child(gpui_component::Icon::default().path(icon).size(px(18.))),
                )
                .child(label),
        )
}

fn menu_divider() -> gpui::Div {
    div()
        .flex_none()
        .h(px(1.))
        .my(px(design::SPACE_1))
        .bg(rgb(LINE))
}

/// An account to switch to: who, where, and whether it needs its password.
fn account_row(id: String, entry: AccountEntry, width: f32, current: bool) -> AppButton {
    let color = if entry.status == "Unlocked" {
        design::SUCCESS
    } else {
        MUTED
    };
    AppButton::new(SharedString::from(id), Look::Plain)
        .tooltip(format!("{} · {}", entry.title, entry.host))
        .w_full()
        .flex_none()
        .px(px(design::SPACE_2))
        .justify_start()
        .h(px(ACCOUNT_ROW_HEIGHT))
        .child(
            menu_line(width)
                .child(avatar(&entry.title, 32.).when(!current, |avatar| {
                    avatar
                        .bg(rgb(design::ROW_OPEN))
                        .text_color(rgb(design::NAV_SELECTED))
                }))
                .child(account_name(entry.title, entry.host))
                .child(
                    div()
                        .flex_none()
                        .flex()
                        .items_center()
                        .gap(px(design::SPACE_1))
                        .text_size(px(design::FONT_CAPTION))
                        .font_weight(gpui::FontWeight::MEDIUM)
                        .text_color(rgb(color))
                        .when(entry.status == "Locked", |el| {
                            el.child(
                                gpui_component::Icon::default()
                                    .path("icons/lock.svg")
                                    .size(px(12.)),
                            )
                        })
                        .child(entry.status),
                ),
        )
}

pub(super) struct AccountEntry {
    pub identity: ActiveAccount,
    pub title: String,
    pub host: String,
    pub status: &'static str,
}
impl VaultUi {
    pub(super) fn account_entries(&self) -> Vec<AccountEntry> {
        self.account_entries_with(None)
    }

    /// The accounts on this device, and `shown` even when the saved list cannot be read.
    fn account_entries_with(&self, shown: Option<&ActiveAccount>) -> Vec<AccountEntry> {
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
        for identity in retained.iter().chain(active.iter()).chain(shown) {
            if !identities.contains(identity) {
                identities.push(identity.clone());
            }
        }
        if self.local_exists && !identities.contains(&ActiveAccount::Local {}) {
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
                        if unlocked { "Unlocked" } else { "Locked" },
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
            // The card can name a remembered vault while no account is selected.
            if !self.opened {
                self.restore_pending = false;
                self.status.clear();
                self.error.clear();
                self.configure_account_route(None, None, window, cx);
            }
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
            .child(self.account_switcher(cx))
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
                            .gap(px(design::SPACE_2))
                            .child(
                                danger_action("confirm-sign-out", "Sign out")
                                    .disabled(self.job.is_some())
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        if !this.remote
                                            || this.job.is_some()
                                            || !this.confirm_sign_out
                                        {
                                            return;
                                        }
                                        // A draft may have been opened after the question.
                                        if !this.navigate(cx) {
                                            cx.notify();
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
                                AppButton::new("cancel-sign-out", Look::Nav)
                                    .label("Cancel")
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.confirm_sign_out = false;
                                        cx.notify();
                                    })),
                            ),
                    )
            })
    }

    /// The remembered vault the sign-in card asks a password for.
    fn sign_in_identity(&self, cx: &App) -> ActiveAccount {
        if !self.server_mode {
            return ActiveAccount::Local {};
        }
        let address = if self.server_choice == "Self-hosted" {
            self.address.read(cx).value().to_string()
        } else {
            self.server_choice.to_owned()
        };
        ActiveAccount::Saved(server::SavedAccount {
            email: self.email.read(cx).value().to_string(),
            address,
        })
    }

    /// Who the lock page is for.
    pub(super) fn unlock_identity(&self, cx: &App) -> gpui::Div {
        let (title, host) = match self.sign_in_identity(cx) {
            ActiveAccount::Saved(account) => (account.email.clone(), account_host(&account)),
            ActiveAccount::Local {} => ("Local vault".into(), "This device".into()),
        };
        div()
            .flex()
            .flex_col()
            .items_center()
            .pb(px(design::SPACE_2))
            .child(avatar(&title, 64.).text_size(px(28.)))
            .child(
                div()
                    .mt(px(design::SPACE_4))
                    .max_w_full()
                    .truncate()
                    .text_size(px(design::FONT_SUBHEADING))
                    .font_weight(gpui::FontWeight::SEMIBOLD)
                    .child(title),
            )
            .child(
                div()
                    .max_w_full()
                    .truncate()
                    .text_size(px(design::FONT_BODY))
                    .text_color(rgb(MUTED))
                    .child(host),
            )
    }

    /// The accounts already on this device: above the sign-in form, or with `unlocking` the
    /// other ones below the unlock field.
    pub(super) fn sign_in_accounts(
        &self,
        unlocking: bool,
        cx: &mut Context<Self>,
    ) -> Option<gpui::Div> {
        let shown = unlocking.then(|| self.sign_in_identity(cx));
        let mut entries = self.account_entries_with(shown.as_ref());
        entries.retain(|entry| Some(&entry.identity) != shown.as_ref());
        if entries.is_empty() {
            return None;
        }
        entries.sort_by_key(|entry| entry.status != "Unlocked");
        let busy = self.job.is_some();
        let width = SIGN_IN_WIDTH - 2. * design::SPACE_1 - 2. * design::SPACE_2 - 2.;
        let line = || div().flex_1().h(px(1.)).bg(rgb(LINE));
        let divider = |text: &'static str| {
            div()
                .pt(px(design::SPACE_2))
                .flex()
                .items_center()
                .gap(px(design::SPACE_3))
                .text_size(px(design::FONT_CAPTION))
                .text_color(rgb(MUTED))
                .child(line())
                .child(text)
                .child(line())
        };
        Some(
            div()
                .flex()
                .flex_col()
                .gap(px(design::SPACE_2))
                .child(if unlocking {
                    divider("or switch to")
                } else {
                    div()
                        .text_size(px(design::FONT_LABEL))
                        .font_weight(gpui::FontWeight::MEDIUM)
                        .text_color(rgb(design::HEADING))
                        .child("Accounts on this device")
                })
                .child(
                    div()
                        .id("sign-in-accounts")
                        // Half of a fourth row shows that the list scrolls.
                        .max_h(px(3.5 * ACCOUNT_ROW_HEIGHT))
                        .overflow_y_scroll()
                        .flex()
                        .flex_col()
                        .p(px(design::SPACE_1))
                        .border_1()
                        .border_color(rgb(LINE))
                        .rounded(px(design::CONTROL_RADIUS))
                        .children(entries.into_iter().enumerate().map(|(index, entry)| {
                            let target = entry.identity.clone();
                            account_row(format!("sign-in-account-{index}"), entry, width, false)
                                .disabled(busy)
                                .on_click(cx.listener(move |this, _, window, cx| {
                                    this.switch_to_account(Some(target.clone()), window, cx)
                                }))
                        })),
                )
                .when(!unlocking, |el| el.child(divider("or add another account"))),
        )
    }

    fn add_account_problem(&self) -> Option<&'static str> {
        if self.can_add_account() {
            None
        } else if self.account_scan.is_some() {
            Some("Checking saved accounts…")
        } else if !self.account_errors.is_empty() {
            Some("Saved accounts are unavailable.")
        } else {
            Some("Account limit reached (5).")
        }
    }

    pub(super) fn account_switcher(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let view = cx.entity().downgrade();
        let (title, host) = self.current_account_label(cx);
        let width = design::SIDEBAR_WIDTH - 2. * design::SPACE_3;
        Popover::new("sidebar-accounts")
            // The menu opens above its button, which stays visible.
            .anchor(gpui::Corner::BottomLeft)
            .p(px(design::SPACE_2))
            .open(self.account_menu_open)
            .on_open_change(cx.listener(|this, open, _, cx| {
                this.account_menu_open = *open && this.job.is_none();
                cx.notify();
            }))
            .trigger(
                AppButton::new("switch-account", Look::Nav)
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
                            .child(avatar(&title, 32.))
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
                                            .text_color(rgb(design::NAV_MUTED))
                                            .child(host),
                                    ),
                            )
                            .child(
                                gpui_component::Icon::default()
                                    .path("icons/chevron-down.svg")
                                    .size(px(12.)),
                            ),
                    )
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
                let others = this
                    .account_entries()
                    .into_iter()
                    .filter(|entry| Some(&entry.identity) != selected.as_ref())
                    .collect::<Vec<_>>();
                let mut menu = div()
                    .id("account-menu")
                    .w(px(ACCOUNT_MENU_WIDTH - 2. * design::SPACE_2 - 2.))
                    .max_h(px(420.))
                    .overflow_y_scroll()
                    .flex()
                    .flex_col()
                    .gap(px(2.));
                let (title, host) = this.current_account_label(cx);
                menu = menu
                    .child(
                        menu_line(MENU_LINE_WIDTH)
                            .w_full()
                            .flex_none()
                            .p(px(design::SPACE_2))
                            .rounded(px(design::CONTROL_RADIUS))
                            .bg(rgb(design::BRAND_SOFT))
                            .child(avatar(&title, 32.))
                            .child(account_name(title, host))
                            .child(
                                gpui_component::Icon::default()
                                    .path("icons/check.svg")
                                    .size(px(18.))
                                    .flex_none()
                                    .text_color(rgb(design::BRAND)),
                            ),
                    )
                    .when(!others.is_empty(), |menu| {
                        menu.child(
                            div()
                                .flex_none()
                                .px(px(design::SPACE_2))
                                .pt(px(design::SPACE_3))
                                .pb(px(design::SPACE_1))
                                .text_size(px(design::FONT_CAPTION))
                                .font_weight(gpui::FontWeight::SEMIBOLD)
                                .text_color(rgb(MUTED))
                                .child("Switch account"),
                        )
                    });
                for (index, entry) in others.into_iter().enumerate() {
                    let target = entry.identity.clone();
                    let handle = view.downgrade();
                    menu = menu.child(
                        account_row(
                            format!("account-option-{index}"),
                            entry,
                            MENU_LINE_WIDTH,
                            false,
                        )
                        .on_click(move |_, window, cx| {
                            let _ = handle.update(cx, |this, cx| {
                                this.switch_to_account(Some(target.clone()), window, cx)
                            });
                        }),
                    );
                }
                let handle = view.downgrade();
                let problem = this.add_account_problem();
                menu = menu.child(menu_divider()).child(
                    menu_action(
                        "add-account",
                        "icons/plus.svg",
                        "Add account",
                        MENU_LINE_WIDTH,
                    )
                    .flex_none()
                    .disabled(problem.is_some())
                    .on_click(move |_, window, cx| {
                        let _ =
                            handle.update(cx, |this, cx| this.switch_to_account(None, window, cx));
                    }),
                );
                if let Some(problem) = problem {
                    menu = menu.child(
                        div()
                            .flex_none()
                            // Below the label of the button it explains.
                            .pl(px(design::SPACE_2 + 32. + design::SPACE_3))
                            .pb(px(design::SPACE_1))
                            .text_size(px(design::FONT_CAPTION))
                            .text_color(rgb(MUTED))
                            .child(problem),
                    );
                }
                if this.remote {
                    let owner = view.downgrade();
                    menu = menu.child(
                        menu_action(
                            "sign-out",
                            "icons/nav-sign-out.svg",
                            "Sign out…",
                            MENU_LINE_WIDTH,
                        )
                        .flex_none()
                        .tint(design::DANGER)
                        .on_click(move |_, _, cx| {
                            let _ = owner.update(cx, |this, cx| {
                                this.account_menu_open = false;
                                if this.remote && this.job.is_none() && this.navigate(cx) {
                                    this.confirm_sign_out = true;
                                }
                                cx.notify();
                            });
                        }),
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
