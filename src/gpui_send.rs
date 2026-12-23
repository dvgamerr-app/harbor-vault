use super::item_form_ui::icon_tile;
use super::*;
use anyhow::ensure;
use gpui_component::menu::{DropdownMenu, PopupMenu, PopupMenuItem};
use harbor_vault::send::{self, Content};
#[path = "gpui_send_form.rs"]
mod form;

#[derive(Clone)]
struct Target {
    account: ActiveAccount,
    generation: u64,
}
struct Row {
    id: Option<String>,
    name: Zeroizing<String>,
    kind: Option<u8>,
    deletion: Option<chrono::DateTime<chrono::Utc>>,
    disabled: bool,
    auth: send::Access,
    badges: String,
    error: Option<String>,
    search: Vec<Zeroizing<String>>,
    prefixes: Vec<String>,
}
#[derive(Clone)]
struct Selection {
    path: PathBuf,
    name: String,
    size: u64,
    modified: std::time::SystemTime,
}
struct Form {
    target: Target,
    id: Option<String>,
    revision: Option<chrono::DateTime<chrono::Utc>>,
    kind: u8,
    editing: bool,
    fields: Vec<Entity<InputState>>,
    baseline: Vec<Zeroizing<String>>,
    auth: Entity<SelectState<Vec<FormChoice>>>,
    date: Entity<SelectState<Vec<FormChoice>>>,
    initial_auth: SharedString,
    initial_date: SharedString,
    initial_flags: [bool; 3],
    flags: [bool; 3],
    password_present: bool,
    password_visible: bool,
    file: Option<Selection>,
    deletion: chrono::DateTime<chrono::Utc>,
    accesses: u32,
    _subscriptions: Vec<Subscription>,
    focus: gpui::FocusHandle,
}
impl Form {
    fn dirty(&self, cx: &App) -> bool {
        self.editing
            && (self.file.is_some()
                || self.flags != self.initial_flags
                || self.auth.read(cx).selected_value() != Some(&self.initial_auth)
                || self.date.read(cx).selected_value() != Some(&self.initial_date)
                || self
                    .fields
                    .iter()
                    .zip(&self.baseline)
                    .any(|(field, old)| field.read(cx).value().as_ref() != old.as_str()))
    }
}
#[derive(Default)]
pub(super) struct State {
    account: Option<ActiveAccount>,
    generation: u64,
    rows: Vec<Row>,
    policy: Option<harbor_vault::send_policy::Options>,
    error: String,
    filter: Option<u8>,
    query: Option<Entity<InputState>>,
    _query_subscription: Option<Subscription>,
    form: Option<Form>,
    picker: Option<Task<()>>,
    pending: Option<Receiver<send::Mutation>>,
    confirming: bool,
    progress: Option<u8>,
}
impl State {
    pub(super) fn progress_changed(&mut self, progress: Option<u8>) -> bool {
        if self.progress == progress {
            return false;
        }
        self.progress = progress;
        true
    }
    pub(super) fn is_open(&self) -> bool {
        self.form.is_some()
    }
    pub(super) fn dirty(&self, cx: &App) -> bool {
        self.form.as_ref().is_some_and(|form| form.dirty(cx))
    }
    pub(super) fn navigating(&mut self, cx: &App) -> bool {
        if self.dirty(cx) || self.confirming || self.picker.is_some() {
            return false;
        }
        self.form = None;
        self.generation = self.generation.wrapping_add(1);
        true
    }
}
fn menu(
    owner: gpui::WeakEntity<VaultUi>,
    target: Target,
    id: String,
    readable: bool,
    remove: bool,
    mut menu: PopupMenu,
) -> PopupMenu {
    if readable {
        let weak = owner.clone();
        let context = target.clone();
        let value = id.clone();
        menu = menu.item(
            PopupMenuItem::new("Copy Send link").on_click(move |_, window, cx| {
                let _ = weak.update(cx, |this, cx| {
                    this.copy_send_link(&context, &value, window, cx)
                });
            }),
        );
        let weak = owner.clone();
        let context = target.clone();
        let value = id.clone();
        menu = menu.item(
            PopupMenuItem::new("View details").on_click(move |_, window, cx| {
                let _ = weak.update(cx, |this, cx| {
                    if this.send_target(&context).is_ok() {
                        this.open_send_form(Some(value.clone()), 0, window, cx);
                    }
                });
            }),
        );
    }
    if remove {
        let weak = owner.clone();
        let context = target.clone();
        let value = id.clone();
        menu = menu.item(PopupMenuItem::new("Remove authentication").on_click(
            move |_, window, cx| {
                let _ = weak.update(cx, |this, cx| {
                    this.confirm_send_change(&context, &value, false, window, cx)
                });
            },
        ));
    }
    menu.item(PopupMenuItem::new("Delete").on_click(move |_, window, cx| {
        let _ = owner.update(cx, |this, cx| {
            this.confirm_send_change(&target, &id, true, window, cx)
        });
    }))
}

fn deletion_text(date: chrono::DateTime<chrono::Utc>) -> String {
    let left = date - chrono::Utc::now();
    let day = date
        .with_timezone(&chrono::Local)
        .format("%b %-d, %Y, %H:%M");
    let (count, unit) = if left.num_days() > 0 {
        (left.num_days(), "day")
    } else if left.num_hours() > 0 {
        (left.num_hours(), "hour")
    } else if left > chrono::TimeDelta::zero() {
        return format!("Deletes within an hour · {day}");
    } else {
        return format!("Deletion was due · {day}");
    };
    let plural = if count == 1 { "" } else { "s" };
    format!("Deletes in {count} {unit}{plural} · {day}")
}

impl VaultUi {
    fn send_target(&self, target: &Target) -> Result<&DesktopVault> {
        ensure!(
            self.opened
                && self.page == "Send"
                && self.job.is_none()
                && self.send.generation == target.generation,
            "The Send view changed; open it again"
        );
        let backend = self
            .backend
            .as_ref()
            .context("Wait for the current operation")?;
        ensure!(
            backend.active_account()? == target.account,
            "The Send account changed"
        );
        Ok(backend)
    }
    pub(super) fn reset_send_view(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.send.confirming {
            window.close_dialog(cx);
        }
        if let Some(form) = &self.send.form {
            for field in &form.fields {
                field.update(cx, |state, cx| state.set_value("", window, cx));
            }
        }
        let generation = self.send.generation.wrapping_add(1);
        self.send = State {
            generation,
            ..Default::default()
        };
    }
    pub(super) fn refresh_send_rows(&mut self) {
        if !self.opened || self.page != "Send" {
            return;
        }
        let Some(backend) = &self.backend else {
            return;
        };
        let account = backend.active_account().ok();
        if self.send.account != account {
            self.send.form = None;
            self.send.picker = None;
            self.send.generation = self.send.generation.wrapping_add(1);
        }
        self.send.account = account;
        self.send.policy = backend.send_policy_options().ok();
        match backend.send_rows() {
            Err(error) => {
                self.send.rows.clear();
                self.send.error = format!("{error:#}");
            }
            Ok(rows) => {
                self.send.error.clear();
                let now = chrono::Utc::now();
                self.send.rows = rows
                    .into_iter()
                    .map(|row| match row {
                        send::Row::Unavailable { id, message } => Row {
                            id,
                            name: Zeroizing::new("Unable to decrypt Send".into()),
                            kind: None,
                            deletion: None,
                            disabled: true,
                            auth: send::Access::None,
                            badges: String::new(),
                            error: Some(message),
                            search: Vec::new(),
                            prefixes: Vec::new(),
                        },
                        send::Row::Decrypted(view) => {
                            if matches!(view.draft.content, Content::Item(_)) {
                                return Row {
                                    id: view.id,
                                    name: Zeroizing::new("Vault item sharing is disabled".into()),
                                    kind: None,
                                    deletion: Some(view.draft.deletion_date),
                                    disabled: true,
                                    auth: send::Access::None,
                                    badges: String::new(),
                                    error: Some("Existing Item Sends can only be deleted.".into()),
                                    search: Vec::new(),
                                    prefixes: Vec::new(),
                                };
                            }
                            let (kind, body, file_id) = match &view.draft.content {
                                Content::Text { text, .. } => {
                                    (0, text.as_ref().map(|v| v.as_str()).unwrap_or(""), None)
                                }
                                Content::File(file) => (1, file.name.as_str(), file.id.clone()),
                                Content::Item(_) => (2, "", None),
                            };
                            let search = [
                                view.draft.name.as_str(),
                                view.draft.notes.as_ref().map(|v| v.as_str()).unwrap_or(""),
                                body,
                            ]
                            .into_iter()
                            .map(|v| Zeroizing::new(v.to_lowercase()))
                            .collect();
                            let prefixes = [
                                view.id.clone(),
                                view.access_id.as_ref().map(|v| v.to_lowercase()),
                                file_id,
                            ]
                            .into_iter()
                            .flatten()
                            .collect();
                            let mut badges = Vec::new();
                            if view.draft.disabled {
                                badges.push("Disabled");
                            }
                            if view.draft.expiration_date.is_some_and(|date| date <= now) {
                                badges.push("Expired");
                            }
                            if view
                                .draft
                                .max_access_count
                                .is_some_and(|max| view.access_count >= max)
                            {
                                badges.push("Access limit reached");
                            }
                            if view.draft.deletion_date <= now {
                                badges.push("Pending deletion");
                            }
                            if view.access != send::Access::None {
                                badges.push("Protected");
                            }
                            Row {
                                id: view.id,
                                name: view.draft.name,
                                kind: Some(kind),
                                deletion: Some(view.draft.deletion_date),
                                disabled: view.draft.disabled,
                                auth: view.access,
                                badges: badges.join(" · "),
                                error: None,
                                search,
                                prefixes,
                            }
                        }
                    })
                    .collect();
                self.send.rows.sort_by_key(|a| a.name.to_lowercase());
            }
        }
    }
    pub(super) fn show_send_page(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.send.filter = None;
        if self.send.query.is_none() {
            let query = input(window, cx, "Search Sends", false);
            self.send._query_subscription =
                Some(cx.subscribe(&query, |this, _, event: &InputEvent, cx| {
                    if matches!(event, InputEvent::Change) {
                        this.last_input = Instant::now();
                        cx.notify();
                    }
                }));
            self.send.query = Some(query);
        }
        self.refresh_send_rows();
    }
    fn send_kind_allowed(&self, kind: u8) -> bool {
        use harbor_vault::send_policy::Kind;
        let kind = if kind == 0 { Kind::Text } else { Kind::File };
        self.send
            .policy
            .as_ref()
            .is_some_and(|policy| !policy.disabled && policy.allowed_types.contains(&kind))
    }

    pub(super) fn send_page(&self, cx: &mut Context<Self>) -> gpui::AnyElement {
        if !self.remote || self.send.rows.is_empty() && self.send.error.is_empty() {
            return self.send_welcome(cx).into_any_element();
        }
        let busy = self.job.is_some() || self.send.form.is_some();
        let disabled = self.send.policy.as_ref().is_some_and(|p| p.disabled);
        let query = self
            .send
            .query
            .as_ref()
            .map(|q| Zeroizing::new(harbor_vault::search::normalize(q.read(cx).value().trim())))
            .unwrap_or_default();
        let rows = self
            .send
            .rows
            .iter()
            .filter(|row| {
                self.send.filter.is_none_or(|kind| row.kind == Some(kind))
                    && (query.is_empty()
                        || row.search.iter().any(|s| s.contains(query.as_str()))
                        || query.encode_utf16().count() >= 8
                            && row.prefixes.iter().any(|s| s.starts_with(query.as_str())))
            })
            .collect::<Vec<_>>();
        div()
            .size_full()
            .flex()
            .flex_col()
            .gap(px(design::SPACE_4))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(design::SPACE_3))
                    .when_some(self.send.query.as_ref(), |el, query| {
                        el.child(
                            div()
                                .flex_1()
                                .max_w(px(400.))
                                .child(search_input(query).disabled(busy)),
                        )
                    })
                    .child(self.send_filters(busy, cx))
                    .child(div().flex_1())
                    .child(self.send_sync(busy, cx))
                    .child(
                        action("new-file-send", "Send a file")
                            .disabled(busy || !self.send_kind_allowed(1))
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.open_send_form(None, 1, window, cx)
                            })),
                    )
                    .child(
                        primary_action("new-text-send", "Send text")
                            .disabled(busy || !self.send_kind_allowed(0))
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.open_send_form(None, 0, window, cx)
                            })),
                    ),
            )
            .when(!self.send.error.is_empty(), |el| {
                el.child(
                    div()
                        .text_color(rgb(0xb91c1c))
                        .child(self.send.error.clone()),
                )
            })
            .when(disabled, |el| {
                el.child(div().text_color(rgb(MUTED)).child(
                    "Your organization has disabled new Sends. You can still delete existing Sends.",
                ))
            })
            .child(
                div()
                    .id("send-list-scroll")
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .flex()
                    .flex_col()
                    .gap(px(design::SPACE_2))
                    .children(
                        rows.iter()
                            .enumerate()
                            .map(|(index, row)| self.send_row(index, row, busy, cx)),
                    )
                    .when(rows.is_empty() && self.send.error.is_empty(), |el| {
                        el.child(
                            div()
                                .p(px(design::SPACE_8))
                                .text_color(rgb(MUTED))
                                .child("No Sends match your search and filters."),
                        )
                    }),
            )
            .into_any_element()
    }

    fn send_filters(&self, busy: bool, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .flex()
            .flex_none()
            .p(px(3.))
            .gap(px(2.))
            .rounded(px(design::CONTROL_RADIUS))
            .bg(rgb(design::BACKGROUND))
            .border_1()
            .border_color(rgb(LINE))
            .children([(None, "All"), (Some(0), "Text"), (Some(1), "Files")].map(
                |(kind, label)| {
                    let count = self
                        .send
                        .rows
                        .iter()
                        .filter(|row| kind.is_none() || row.kind == kind)
                        .count();
                    Button::new(SharedString::from(format!("send-filter-{label}")))
                        .ghost()
                        .h(px(32.))
                        .label(format!("{label}  {count}"))
                        .disabled(busy)
                        .when(self.send.filter == kind, |el| {
                            el.bg(rgb(0xffffff))
                                .text_color(rgb(design::BRAND))
                                .shadow_sm()
                        })
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.send.filter = kind;
                            cx.notify();
                        }))
                },
            ))
    }

    fn send_sync(&self, busy: bool, cx: &mut Context<Self>) -> Button {
        action("sync-sends", "Sync")
            .disabled(busy || !self.remote)
            .on_click(cx.listener(|this, _, _, cx| {
                this.start_job(JobKind::Sync, |backend| backend.sync(), cx)
            }))
    }

    /// What Send is for, with the two ways to begin.
    fn send_welcome(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let busy = self.job.is_some() || self.send.form.is_some();
        let note = if !self.remote {
            "Sign in to a server account to share text or files with Send."
        } else if self.send.policy.as_ref().is_some_and(|p| p.disabled) {
            "Creating Sends is disabled by your organization."
        } else {
            "Every link has a deletion date. Everything is encrypted on this device before it is uploaded."
        };
        let card = |id: &'static str,
                    icon: &'static str,
                    title: &'static str,
                    text: &'static str,
                    kind: u8| {
            let allowed = !busy && self.send_kind_allowed(kind);
            div()
                .w(px(300.))
                .p(px(design::SPACE_6))
                .rounded(px(design::PANEL_RADIUS))
                .border_1()
                .border_color(rgb(LINE))
                .flex()
                .flex_col()
                .gap(px(design::SPACE_3))
                .child(icon_tile(icon))
                .child(
                    div()
                        .text_size(px(design::FONT_SECTION))
                        .font_weight(gpui::FontWeight::SEMIBOLD)
                        .child(title),
                )
                .child(div().flex_1().text_color(rgb(MUTED)).child(text))
                .child(
                    if kind == 0 {
                        primary_action(id, title)
                    } else {
                        action(id, title)
                    }
                    .w_full()
                    .disabled(!allowed)
                    .on_click(cx.listener(move |this, _, window, cx| {
                        this.open_send_form(None, kind, window, cx)
                    })),
                )
        };
        let cards = [
            card(
                "new-text-send",
                "icons/nav-note.svg",
                "Send text",
                "A password, a key or a short note.",
                0,
            ),
            card(
                "new-file-send",
                "icons/row-menu-attach.svg",
                "Send a file",
                "One file, with an optional password and access limit.",
                1,
            ),
        ];
        div()
            .size_full()
            .flex()
            .flex_col()
            .items_center()
            .justify_center()
            .gap(px(design::SPACE_6))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .items_center()
                    .gap(px(design::SPACE_2))
                    .child(
                        div()
                            .text_size(px(design::FONT_HEADING))
                            .font_weight(gpui::FontWeight::SEMIBOLD)
                            .child("Share with a private link"),
                    )
                    .child(
                        div()
                            .max_w(px(480.))
                            .text_center()
                            .text_color(rgb(MUTED))
                            .child(note),
                    ),
            )
            .child(div().flex().gap(px(design::SPACE_4)).children(cards))
            .when(self.remote, |el| el.child(self.send_sync(busy, cx)))
    }

    fn send_row(
        &self,
        index: usize,
        row: &Row,
        busy: bool,
        cx: &mut Context<Self>,
    ) -> gpui::AnyElement {
        let context = row
            .id
            .clone()
            .zip(self.send.account.as_ref().map(|account| Target {
                account: account.clone(),
                generation: self.send.generation,
            }));
        let readable = row.error.is_none();
        let remove = readable
            && !row.disabled
            && row.auth != send::Access::None
            && self.send.policy.as_ref().is_some_and(|p| {
                !p.disabled && p.authentication == harbor_vault::send_policy::Authentication::Any
            });
        let owner = cx.entity().downgrade();
        let (open, copy, options) = (context.clone(), context.clone(), context);
        div()
            .flex()
            .flex_none()
            .items_center()
            .gap(px(design::SPACE_3))
            .p(px(design::SPACE_3))
            .rounded(px(design::PANEL_RADIUS))
            .border_1()
            .border_color(rgb(LINE))
            .hover(|style| style.border_color(rgb(design::BRAND)))
            .child(icon_tile(match row.kind {
                Some(0) => "icons/nav-note.svg",
                Some(1) => "icons/row-menu-attach.svg",
                _ => "icons/lock.svg",
            }))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .child(
                        Button::new(("send-name", index))
                            .link()
                            .w_full()
                            .h(px(24.))
                            .px_0()
                            .overflow_hidden()
                            .justify_start()
                            .tooltip(row.name.to_string())
                            .child(
                                div()
                                    .w_full()
                                    .min_w_0()
                                    .truncate()
                                    .font_weight(gpui::FontWeight::SEMIBOLD)
                                    .child(row.name.to_string()),
                            )
                            .disabled(busy || !readable)
                            .on_click(cx.listener(move |this, _, window, cx| {
                                if let Some((id, target)) = &open
                                    && this.send_target(target).is_ok()
                                {
                                    this.open_send_form(Some(id.clone()), 0, window, cx);
                                }
                            })),
                    )
                    .child(
                        div()
                            .text_size(px(design::FONT_CAPTION))
                            .text_color(rgb(MUTED))
                            .child(match (&row.error, row.deletion) {
                                (Some(error), _) => error.clone(),
                                (None, Some(date)) => deletion_text(date),
                                (None, None) => String::new(),
                            }),
                    ),
            )
            .children(
                row.badges
                    .split(" · ")
                    .filter(|badge| !badge.is_empty())
                    .map(|badge| {
                        let (text, fill) = if badge == "Protected" {
                            (design::BRAND, design::BRAND_SOFT)
                        } else {
                            (0x92400e, 0xfef3c7)
                        };
                        div()
                            .flex_none()
                            .px(px(design::SPACE_2))
                            .py(px(2.))
                            .rounded_full()
                            .bg(rgb(fill))
                            .text_color(rgb(text))
                            .text_size(px(design::FONT_CAPTION))
                            .child(badge.to_owned())
                    }),
            )
            .when(readable, |el| {
                el.child(
                    action(
                        SharedString::from(format!("send-copy-{index}")),
                        "Copy link",
                    )
                    .flex_none()
                    .disabled(busy || copy.is_none())
                    .on_click(cx.listener(move |this, _, window, cx| {
                        if let Some((id, target)) = &copy {
                            this.copy_send_link(target, id, window, cx);
                        }
                    })),
                )
            })
            .child(
                Button::new(("send-options", index))
                    .ghost()
                    .label("⋮")
                    .w(px(design::CONTROL_HEIGHT))
                    .h(px(design::CONTROL_HEIGHT))
                    .tooltip("Send actions")
                    .disabled(busy || options.is_none())
                    .dropdown_menu(move |menu, _, _| match &options {
                        Some((id, target)) => self::menu(
                            owner.clone(),
                            target.clone(),
                            id.clone(),
                            readable,
                            remove,
                            menu,
                        ),
                        None => menu,
                    }),
            )
            .into_any_element()
    }
    fn copy_send_link(
        &mut self,
        target: &Target,
        id: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let result = self
            .send_target(target)
            .and_then(|backend| backend.send_link(id));
        match result {
            Ok(link) => {
                self.copy_to_clipboard(link, window, cx);
                self.toasts.copied("Send link copied.");
            }
            Err(error) => self.error = format!("{error:#}"),
        };
        cx.notify();
    }
    fn confirm_send_change(
        &mut self,
        target: &Target,
        id: &str,
        delete: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.send_target(target).is_err() || self.send.confirming {
            return;
        }
        if !delete && self.send.dirty(cx) {
            self.error = "Save or discard your edits before removing authentication.".into();
            cx.notify();
            return;
        }
        self.send.confirming = true;
        let owner = cx.entity().downgrade();
        let target = target.clone();
        let id = id.to_owned();
        window.open_dialog(cx, move |dialog, _, _| {
            let accept = owner.clone();
            let decline = owner.clone();
            let target = target.clone();
            let declined_target = target.clone();
            let id = id.clone();
            dialog
                .title(if delete {
                    "Delete Send?"
                } else {
                    "Remove authentication?"
                })
                .confirm()
                .w(px(480.))
                .button_props(
                    DialogButtonProps::default()
                        .ok_text(if delete { "Delete" } else { "Remove" })
                        .cancel_text("Cancel"),
                )
                .child(if delete {
                    "This permanently deletes the Send and its shared content."
                } else {
                    "Recipients will no longer need the current password or email verification."
                })
                .on_ok(move |_, _, cx| {
                    let _ = accept.update(cx, |this, cx| {
                        if this.send_target(&target).is_err() {
                            return;
                        }
                        this.send.confirming = false;
                        this.submit_send_action(&target, &id, delete, cx);
                    });
                    true
                })
                .on_cancel(move |_, _, cx| {
                    let _ = decline.update(cx, |this, cx| {
                        if this.send.generation != declined_target.generation {
                            return;
                        }
                        this.send.confirming = false;
                        cx.notify();
                    });
                    true
                })
        });
    }
    fn submit_send_action(
        &mut self,
        target: &Target,
        id: &str,
        delete: bool,
        cx: &mut Context<Self>,
    ) {
        if self.send_target(target).is_err() {
            return;
        }
        let expected = target.account.clone();
        let id = id.to_owned();
        let control = std::sync::Arc::new(vault_transfer::TransferControl::default());
        let worker = control.clone();
        let (tx, rx) = mpsc::channel();
        self.send.pending = Some(rx);
        self.start_job_result(
            if delete {
                JobKind::DeleteSend
            } else {
                JobKind::RemoveSendAuth
            },
            Some(control),
            move |backend| {
                ensure!(
                    backend.active_account()? == expected,
                    "The Send account changed"
                );
                let result = if delete {
                    backend.delete_send(&id, true, &worker)?
                } else {
                    backend.remove_send_auth(&id, true, &worker)?
                };
                let _ = tx.send(result);
                Ok(None)
            },
            cx,
        );
    }
    pub(super) fn finish_send_job(
        &mut self,
        kind: JobKind,
        succeeded: bool,
        cancelled: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if matches!(
            kind,
            JobKind::SaveSend | JobKind::FileSend | JobKind::DeleteSend | JobKind::RemoveSendAuth
        ) && !cancelled
        {
            let result = self.send.pending.take().and_then(|rx| rx.try_recv().ok());
            if let Some(result) = result {
                let warned = result.notice.is_some();
                if let Some(notice) = result.notice {
                    self.error = notice;
                }
                self.close_send_form_now(window, cx);
                self.status = if warned {
                    "The server accepted the request. Review the notice before retrying."
                } else if matches!(kind, JobKind::DeleteSend) {
                    "Send deleted."
                } else if matches!(kind, JobKind::RemoveSendAuth) {
                    "Send authentication removed."
                } else {
                    "Send saved."
                }
                .into();
                if !warned
                    && !matches!(kind, JobKind::DeleteSend)
                    && let Some(id) = result.id
                {
                    self.open_send_form(Some(id), 0, window, cx);
                }
            } else if succeeded {
                self.error = "Send completed without a result. Sync before retrying.".into();
            }
        }
        self.refresh_send_rows();
    }
}
