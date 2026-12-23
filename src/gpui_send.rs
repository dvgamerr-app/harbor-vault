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
    fn open_send_page(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.navigate(cx) {
            return;
        }
        self.page = "Send";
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
        cx.notify();
    }
    pub(super) fn send_navigation(&self, cx: &mut Context<Self>) -> gpui::AnyElement {
        div()
            .child(
                Button::new("send-navigation")
                    .custom(nav_style(cx))
                    .label("Send")
                    .w_full()
                    .justify_start()
                    .text_color(rgb(0xffffff))
                    .when(self.page == "Send", |el| el.bg(rgb(design::NAV_SELECTED)))
                    .on_click(cx.listener(|this, _, window, cx| this.open_send_page(window, cx))),
            )
            .when(self.page == "Send", |el| {
                el.children(
                    [(None, "All Sends"), (Some(0), "Text"), (Some(1), "File")]
                        .into_iter()
                        .map(|(kind, label)| {
                            Button::new(SharedString::from(format!("send-filter-{label}")))
                                .custom(nav_style(cx))
                                .label(label)
                                .w_full()
                                .justify_start()
                                .pl(px(design::SPACE_6))
                                .text_color(rgb(0xffffff))
                                .disabled(self.job.is_some() || self.send.form.is_some())
                                .when(self.send.filter == kind, |el| {
                                    el.bg(rgb(design::NAV_SELECTED))
                                })
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    if this.job.is_none() && this.send.form.is_none() {
                                        this.send.filter = kind;
                                        cx.notify();
                                    }
                                }))
                        }),
                )
            })
            .into_any_element()
    }
    pub(super) fn send_page(&self, window: &Window, cx: &mut Context<Self>) -> gpui::AnyElement {
        let busy = self.job.is_some() || self.send.form.is_some();
        let policy = self.send.policy.as_ref();
        let create = policy.is_some_and(|p| !p.disabled);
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
        let mut panel = div()
            .size_full()
            .flex()
            .flex_col()
            .gap(px(design::SPACE_4))
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .gap(px(design::SPACE_3))
                    .when_some(self.send.query.as_ref(), |el, query| {
                        el.child(search_input(query).disabled(busy).w(px(280.)))
                    })
                    .child(
                        primary_action("new-text-send", "New text Send")
                            .disabled(
                                busy || !create
                                    || !policy.is_some_and(|p| {
                                        p.allowed_types
                                            .contains(&harbor_vault::send_policy::Kind::Text)
                                    }),
                            )
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.open_send_form(None, 0, window, cx)
                            })),
                    )
                    .child(
                        action("new-file-send", "New file Send")
                            .disabled(
                                busy || !create
                                    || !policy.is_some_and(|p| {
                                        p.allowed_types
                                            .contains(&harbor_vault::send_policy::Kind::File)
                                    }),
                            )
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.open_send_form(None, 1, window, cx)
                            })),
                    )
                    .child(
                        action("sync-sends", "Sync")
                            .disabled(busy || !self.remote)
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.start_job(JobKind::Sync, |backend| backend.sync(), cx)
                            })),
                    ),
            );
        if !self.send.error.is_empty() {
            panel = panel.child(
                div()
                    .text_color(rgb(0xb91c1c))
                    .child(self.send.error.clone()),
            );
        }
        if policy.is_some_and(|p| p.disabled) {
            panel = panel.child(div().text_color(rgb(MUTED)).child(
                "Your organization has disabled new Sends. You can still delete existing Sends.",
            ));
        }
        let target = self.send.account.as_ref().map(|account| Target {
            account: account.clone(),
            generation: self.send.generation,
        });
        let owner = cx.entity().downgrade();
        let body = div()
            .id("send-list-scroll")
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .child(
                div()
                    .flex()
                    .px(px(design::SPACE_3))
                    .py(px(design::SPACE_2))
                    .border_b_1()
                    .border_color(rgb(LINE))
                    .text_size(px(design::FONT_BODY))
                    .child(div().flex_1().child("Name"))
                    .child(div().w(px(190.)).child("Deletion date"))
                    .child(div().w(px(70.)).child("Options")),
            )
            .children(rows.iter().enumerate().map(|(index, row)| {
                let id = row.id.clone();
                let target = target.clone();
                let weak = owner.clone();
                let readable = row.error.is_none();
                let remove = readable
                    && !row.disabled
                    && row.auth != send::Access::None
                    && policy.is_some_and(|p| {
                        !p.disabled
                            && p.authentication == harbor_vault::send_policy::Authentication::Any
                    });
                div()
                    .id(("send-row", index))
                    .flex()
                    .items_center()
                    .gap(px(design::SPACE_3))
                    .px(px(design::SPACE_3))
                    .py(px(design::SPACE_3))
                    .border_b_1()
                    .border_color(rgb(LINE))
                    .hover(|style| style.bg(rgb(0xf1f4f8)))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .child(
                                Button::new(("send-name", index))
                                    .link()
                                    .px_0()
                                    .justify_start()
                                    .tooltip(row.name.to_string())
                                    .child(
                                        div()
                                            .w((window.viewport_size().width
                                                - px(design::SIDEBAR_WIDTH
                                                    + 64.
                                                    + 24.
                                                    + 24.
                                                    + 190.
                                                    + 40.))
                                            .max(px(120.)))
                                            .truncate()
                                            .child(row.name.to_string()),
                                    )
                                    .disabled(busy || !readable)
                                    .on_click(cx.listener({
                                        let id = id.clone();
                                        let target = target.clone();
                                        move |this, _, window, cx| {
                                            if let (Some(id), Some(target)) = (&id, &target)
                                                && this.send_target(target).is_ok()
                                            {
                                                this.open_send_form(
                                                    Some(id.clone()),
                                                    0,
                                                    window,
                                                    cx,
                                                );
                                            }
                                        }
                                    })),
                            )
                            .child(
                                div()
                                    .text_size(px(design::FONT_CAPTION))
                                    .text_color(rgb(MUTED))
                                    .child(row.error.as_ref().unwrap_or(&row.badges).clone()),
                            ),
                    )
                    .child(
                        div().w(px(190.)).text_size(px(design::FONT_BODY)).child(
                            row.deletion
                                .map(|date| {
                                    date.with_timezone(&chrono::Local)
                                        .format("%Y-%m-%d %H:%M")
                                        .to_string()
                                })
                                .unwrap_or_else(|| "—".into()),
                        ),
                    )
                    .child(
                        Button::new(("send-options", index))
                            .label("⋮")
                            .w(px(design::CONTROL_HEIGHT))
                            .h(px(design::CONTROL_HEIGHT))
                            .tooltip("Send actions")
                            .disabled(busy || id.is_none())
                            .dropdown_menu(move |menu, _, _| {
                                if let (Some(id), Some(target)) = (&id, &target) {
                                    self::menu(
                                        weak.clone(),
                                        target.clone(),
                                        id.clone(),
                                        readable,
                                        remove,
                                        menu,
                                    )
                                } else {
                                    menu
                                }
                            }),
                    )
            }))
            .when(rows.is_empty(), |el| {
                el.child(div().p(px(design::SPACE_8)).text_color(rgb(MUTED)).child(
                    if !self.remote {
                        "Sign in to a server account to share text or files with Send."
                    } else if !self.send.error.is_empty() {
                        "Your Sends could not be loaded. Review the error and try Sync again."
                    } else if policy.is_some_and(|p| p.disabled) && self.send.rows.is_empty() {
                        "No existing Sends. Creating Sends is disabled by your organization."
                    } else if self.send.rows.is_empty() {
                        "Create a Send to securely share text or a file."
                    } else {
                        "No Sends match your search and filters."
                    },
                ))
            });
        panel.child(body).into_any_element()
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
                self.status = "Send link copied.".into();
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
