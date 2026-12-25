use super::*;
use harbor_vault::row_actions::Action;

fn detail_row(label: impl Into<SharedString>, value: impl IntoElement) -> gpui::Div {
    div()
        .w_full()
        .min_w_0()
        .flex()
        .items_center()
        .gap(px(design::SPACE_2))
        .p(px(design::SPACE_3))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .overflow_hidden()
                .flex()
                .flex_col()
                .gap(px(design::SPACE_1))
                .child(
                    div()
                        .text_size(px(design::FONT_CAPTION))
                        .text_color(rgb(MUTED))
                        .child(label.into()),
                )
                .child(value),
        )
}

fn detail_text(id: impl Into<SharedString>, text: String) -> impl IntoElement {
    let id: SharedString = id.into();
    div()
        .id(id)
        .truncate()
        .child(text.clone())
        .tooltip(move |window, cx| {
            gpui_component::tooltip::Tooltip::new(text.clone()).build(window, cx)
        })
}

impl VaultUi {
    pub(super) fn details_toolbar(&self, item: &Item, cx: &mut Context<Self>) -> gpui::Div {
        let busy = self.job.is_some();
        let can_edit = self
            .backend
            .as_ref()
            .is_some_and(|backend| backend.can_edit(&item.id));
        let can_favorite = self
            .backend
            .as_ref()
            .is_some_and(|backend| backend.can_toggle_favorite(&item.id));
        let id = item.id.clone();
        let account = self
            .backend
            .as_ref()
            .and_then(|backend| backend.selected_account());
        let generation = self.row_copy_generation;
        let edit_id = id.clone();
        let edit_account = account.clone();
        div()
            .flex()
            .items_center()
            .gap(px(design::SPACE_1))
            .child(
                toolbar_icon(
                    "favorite",
                    "icons/row-menu-star.svg",
                    if item.favorite {
                        "Remove favorite"
                    } else {
                        "Add favorite"
                    },
                )
                .when(item.favorite, |button| {
                    button.tint(design::BRAND).bg(rgb(design::BRAND_SOFT))
                })
                .disabled(busy || !can_favorite)
                .on_click(cx.listener(move |this, _, _, cx| {
                    if !this.current_detail_target(&id, &account, generation)
                        || this
                            .backend
                            .as_ref()
                            .is_none_or(|backend| !backend.can_toggle_favorite(&id))
                    {
                        return;
                    }
                    let id = id.clone();
                    this.start_job(
                        JobKind::Action,
                        move |backend| backend.toggle_favorite(&id),
                        cx,
                    );
                })),
            )
            .children(self.item_action_buttons(
                item,
                &[
                    Action::Archive,
                    Action::Unarchive,
                    Action::AssignCollections,
                    Action::Clone,
                ],
                cx,
            ))
            .child(
                action("edit", "Edit")
                    .icon("icons/row-menu-edit.svg")
                    .ml(px(design::SPACE_1))
                    .disabled(busy || !can_edit)
                    .on_click(cx.listener(move |this, _, window, cx| {
                        if !this.current_detail_target(&edit_id, &edit_account, generation) {
                            return;
                        }
                        if let Some(item) = this
                            .data
                            .items
                            .iter()
                            .find(|item| item.id == edit_id)
                            .cloned()
                        {
                            this.begin_edit(item, window, cx);
                        }
                    })),
            )
    }

    fn current_detail_target(
        &self,
        id: &str,
        account: &Option<ActiveAccount>,
        generation: u64,
    ) -> bool {
        self.opened
            && self.page == "Vault"
            && self.editor.is_none()
            && self.job.is_none()
            && self.selected.as_deref() == Some(id)
            && self.row_copy_generation == generation
            && self.backend.as_ref().is_some_and(|backend| {
                backend.selected_account() == *account
                    && backend.item_access(id) == server::ItemAccess::Allowed
            })
    }

    pub(super) fn credential_details(
        &self,
        item: &Item,
        can_reveal: bool,
        cx: &mut Context<Self>,
    ) -> gpui::Div {
        let id = item.id.clone();
        let account = self
            .backend
            .as_ref()
            .and_then(|backend| backend.selected_account());
        let generation = self.row_copy_generation;
        let reveal_id = id.clone();
        let reveal_account = account.clone();
        let copy_id = id.clone();
        let copy_account = account.clone();
        let mut group = div()
            .min_w_0()
            .bg(rgb(0xffffff))
            .rounded(px(design::PANEL_RADIUS))
            .border_1()
            .border_color(rgb(LINE))
            .overflow_hidden()
            .flex()
            .flex_col();
        if !item.username.is_empty() {
            let username_id = id.clone();
            let username_account = account.clone();
            group = group.child(
                detail_row(
                    if item.kind == Kind::Login {
                        "Username"
                    } else {
                        "Username / label"
                    },
                    detail_text("detail-username", item.username.clone()),
                )
                .border_b_1()
                .border_color(rgb(LINE))
                .when(item.kind == Kind::Login, |row| {
                    row.child(
                        icon_button("copy-username", "icons/row-copy.svg", "Copy username")
                            .disabled(self.job.is_some())
                            .on_click(cx.listener(move |this, _, window, cx| {
                                if this.current_detail_target(
                                    &username_id,
                                    &username_account,
                                    generation,
                                ) {
                                    this.copy_username(&username_id, window, cx);
                                }
                            })),
                    )
                }),
            );
        }
        if item.kind != Kind::Note || !item.secret.is_empty() {
            group = group.child(
                detail_row(
                    if item.kind == Kind::Login {
                        "Password"
                    } else {
                        "Private value"
                    },
                    div().font_family("Consolas").truncate().child(
                        if self.revealed && can_reveal {
                            item.secret.clone()
                        } else {
                            "••••••••••••••••".into()
                        },
                    ),
                )
                .child(
                    icon_button(
                        "reveal",
                        if self.revealed {
                            "icons/eye-off.svg"
                        } else {
                            "icons/eye.svg"
                        },
                        if self.revealed {
                            "Hide password"
                        } else {
                            "Show password"
                        },
                    )
                    .disabled(!can_reveal || self.job.is_some())
                    .on_click(cx.listener(move |this, _, _, cx| {
                        if !this.current_detail_target(&reveal_id, &reveal_account, generation)
                            || this
                                .backend
                                .as_ref()
                                .is_none_or(|backend| !backend.can_reveal(&reveal_id))
                        {
                            return;
                        }
                        this.revealed = !this.revealed;
                        if this.revealed {
                            this.record_field_reveal("password");
                        }
                        cx.notify();
                    })),
                )
                .child(
                    icon_button("copy", "icons/row-copy.svg", "Copy password")
                        .disabled(!can_reveal || self.job.is_some())
                        .on_click(cx.listener(move |this, _, window, cx| {
                            if !this.current_detail_target(&copy_id, &copy_account, generation)
                                || this
                                    .backend
                                    .as_ref()
                                    .is_none_or(|backend| !backend.can_reveal(&copy_id))
                            {
                                return;
                            }
                            if let Some(value) = this
                                .data
                                .items
                                .iter()
                                .find(|item| item.id == copy_id)
                                .map(|item| Zeroizing::new(item.secret.clone()))
                            {
                                if this.copy_to_clipboard(value, window, cx) {
                                    this.toasts.copied("Password copied to clipboard.");
                                }
                                this.record_field_copy("password");
                                cx.notify();
                            }
                        })),
                ),
            );
        }
        group.when(
            item.kind == Kind::Login && item.totp.as_ref().is_some_and(|seed| !seed.is_empty()),
            |group| group.child(self.totp_details(item, cx)),
        )
    }

    fn totp_details(&self, item: &Item, cx: &mut Context<Self>) -> impl IntoElement {
        let code = (|| -> Result<harbor_vault::totp::Code> {
            let second = u64::try_from(chrono::Utc::now().timestamp())
                .context("System time is before the Unix epoch")?;
            self.backend
                .as_ref()
                .context("Vault is locked")?
                .verification_code(&item.id, second)
        })();
        let id = item.id.clone();
        let account = self
            .backend
            .as_ref()
            .and_then(|backend| backend.selected_account());
        let generation = self.row_copy_generation;
        let row = match code {
            Ok(code) => detail_row(
                "Verification code",
                div()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .gap(px(design::SPACE_3))
                    .child(
                        div()
                            .font_family("Consolas")
                            .text_size(px(design::FONT_HEADING))
                            .font_weight(gpui::FontWeight::SEMIBOLD)
                            .child(code.formatted()),
                    )
                    .child(
                        div()
                            .text_size(px(design::FONT_CAPTION))
                            .text_color(rgb(if code.remaining <= 7 { 0xa13333 } else { MUTED }))
                            .child(format!("{}s", code.remaining)),
                    ),
            )
            .child(
                icon_button("copy-totp", "icons/row-copy.svg", "Copy verification code")
                    .disabled(self.job.is_some())
                    .on_click(cx.listener(move |this, _, window, cx| {
                        if !this.current_detail_target(&id, &account, generation) {
                            return;
                        }
                        let result = (|| -> Result<_> {
                            let second = u64::try_from(chrono::Utc::now().timestamp())
                                .context("System time is before the Unix epoch")?;
                            this.backend
                                .as_ref()
                                .context("Vault is locked")?
                                .verification_code(&id, second)
                        })();
                        match result {
                            Ok(code) => {
                                if this.copy_to_clipboard(code.value, window, cx) {
                                    this.toasts.copied("Verification code copied.");
                                }
                            }
                            Err(error) => this.error = error.to_string(),
                        }
                        cx.notify();
                    })),
            ),
            Err(error) => detail_row(
                "Verification code",
                div()
                    .text_size(px(design::FONT_BODY))
                    .text_color(rgb(MUTED))
                    .child(error.to_string()),
            ),
        };
        row.border_t_1().border_color(rgb(LINE))
    }

    pub(super) fn website_details(&self, item: &Item, cx: &mut Context<Self>) -> impl IntoElement {
        let account = self
            .backend
            .as_ref()
            .and_then(|backend| backend.selected_account());
        let generation = self.row_copy_generation;
        div()
            .min_w_0()
            .bg(rgb(0xffffff))
            .rounded(px(design::PANEL_RADIUS))
            .border_1()
            .border_color(rgb(LINE))
            .flex()
            .flex_col()
            .children(
                item.uri_rows()
                    .into_iter()
                    .enumerate()
                    .filter(|(_, row)| !row.uri.is_empty())
                    .map(|(index, row)| {
                        let id = item.id.clone();
                        let account = account.clone();
                        let launchable =
                            harbor_vault::uri_launch::project(&row.uri, row.match_detection)
                                .is_some();
                        let uri = row.uri.clone();
                        detail_row(
                            if index == 0 {
                                "Website".into()
                            } else {
                                format!("Website {}", index + 1)
                            },
                            detail_text(format!("detail-uri-{index}"), row.uri.clone()),
                        )
                        .child(
                            icon_button(
                                format!("launch-detail-uri-{index}"),
                                "icons/row-external-link.svg",
                                "Open website",
                            )
                            .disabled(self.job.is_some() || !launchable)
                            .on_click(cx.listener(
                                move |this, _, _, cx| {
                                    if !this.current_detail_target(&id, &account, generation) {
                                        return;
                                    }
                                    let address = this
                                        .data
                                        .items
                                        .iter()
                                        .find(|item| item.id == id)
                                        .and_then(|item| {
                                            item.uri_rows()
                                                .get(index)
                                                .filter(|row| row.uri == uri)
                                                .cloned()
                                        })
                                        .and_then(|row| {
                                            harbor_vault::uri_launch::project(
                                                &row.uri,
                                                row.match_detection,
                                            )
                                        });
                                    if let Some(address) = address {
                                        cx.open_url(&address);
                                    }
                                },
                            )),
                        )
                    }),
            )
    }

    /// A secure note rendered as Markdown; copying still gives the original source.
    pub(super) fn note_document(
        &self,
        item: &Item,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> gpui::AnyElement {
        let Some((_, Some(markdown))) = &self.note_display else {
            return self.notes_details(item, cx).into_any_element();
        };
        let document = gpui_component::text::TextView::markdown(
            SharedString::from(format!("note-{}", item.id)),
            markdown.clone(),
            window,
            cx,
        )
        .selectable(true)
        .scrollable(true);
        div()
            .capture_action(cx.listener(Self::own_note_copy))
            .flex_grow()
            .flex()
            .flex_col()
            .gap(px(design::SPACE_2))
            .p(px(design::SPACE_3))
            .bg(rgb(0xffffff))
            .rounded(px(design::PANEL_RADIUS))
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .text_size(px(design::FONT_CAPTION))
                    .text_color(rgb(MUTED))
                    .child("Notes")
                    .child(self.copy_notes_button(item, cx)),
            )
            .child(note_area(document))
            .into_any_element()
    }

    /// The text view puts its selection on the clipboard itself. Copying that again as a secret
    /// keeps it out of clipboard history and clears it in time.
    fn own_note_copy(
        &mut self,
        _: &gpui_component::input::Copy,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let before = cx.read_from_clipboard();
        cx.defer_in(window, move |this, window, cx| {
            let text = cx
                .read_from_clipboard()
                .and_then(|item| item.text())
                .unwrap_or_default();
            if !text.is_empty() {
                if this.copy_to_clipboard(Zeroizing::new(text), window, cx) {
                    this.toasts.copied("Notes copied.");
                }
                cx.notify();
            } else if let Some(before) = before {
                // Without a selection the text view writes an empty text.
                cx.write_to_clipboard(before);
            }
        });
    }

    pub(super) fn notes_details(&self, item: &Item, cx: &mut Context<Self>) -> impl IntoElement {
        detail_row("Notes", div().whitespace_normal().child(item.notes.clone()))
            .bg(rgb(0xffffff))
            .border_1()
            .border_color(rgb(LINE))
            .rounded(px(design::PANEL_RADIUS))
            .child(self.copy_notes_button(item, cx))
    }

    fn copy_notes_button(&self, item: &Item, cx: &mut Context<Self>) -> impl IntoElement {
        let id = item.id.clone();
        let account = self
            .backend
            .as_ref()
            .and_then(|backend| backend.selected_account());
        let generation = self.row_copy_generation;
        icon_button("copy-notes", "icons/row-copy.svg", "Copy notes")
            .disabled(self.job.is_some())
            .on_click(cx.listener(move |this, _, window, cx| {
                if !this.current_detail_target(&id, &account, generation) {
                    return;
                }
                if let Some(value) = this
                    .data
                    .items
                    .iter()
                    .find(|item| item.id == id)
                    .map(|item| Zeroizing::new(item.notes.clone()))
                {
                    if this.copy_to_clipboard(value, window, cx) {
                        this.toasts.copied("Notes copied.");
                    }
                    cx.notify();
                }
            }))
    }
}
