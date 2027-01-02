//! The form that adds or edits an item, laid out as one card per group of fields.
use super::*;
use gpui_component::Selectable as _;
use harbor_vault::locale::tr;
use harbor_vault::trf;

/// Neighbouring structured fields short enough to share a row.
const PAIRS: [(&str, &str); 7] = [
    ("expMonth", "expYear"),
    ("title", "firstName"),
    ("middleName", "lastName"),
    ("username", "company"),
    ("passportNumber", "licenseNumber"),
    ("city", "state"),
    ("postalCode", "country"),
];

pub(super) fn kind_icon(kind: Kind) -> &'static str {
    match kind {
        Kind::Login | Kind::Passkey => "icons/nav-login.svg",
        Kind::Note => "icons/nav-note.svg",
        Kind::Card | Kind::BankAccount => "icons/nav-card.svg",
        Kind::Identity | Kind::DriversLicense | Kind::Passport => "icons/nav-identity.svg",
        Kind::Ssh => "icons/nav-ssh.svg",
    }
}

/// The kind's name inside a sentence, keeping abbreviations in capitals.
pub(super) fn kind_noun(kind: Kind) -> String {
    match kind {
        Kind::Ssh => tr(kind.label()).into(),
        _ => tr(kind.label()).to_lowercase(),
    }
}

pub(super) fn icon_tile(icon: &'static str) -> gpui::Div {
    div()
        .size(px(design::CONTROL_HEIGHT))
        .flex_none()
        .rounded(px(design::CONTROL_RADIUS))
        .bg(rgb(design::BRAND_SOFT))
        .text_color(rgb(design::BRAND))
        .flex()
        .items_center()
        .justify_center()
        .child(gpui_component::Icon::default().path(icon).size(px(20.)))
}

fn card(title: impl Into<SharedString>) -> gpui::Div {
    div()
        .flex()
        .flex_col()
        .gap(px(design::SPACE_4))
        .p(px(design::SPACE_4))
        .rounded(px(design::PANEL_RADIUS))
        .border_1()
        .border_color(rgb(LINE))
        .bg(surface())
        .child(
            div()
                .text_size(px(design::FONT_BODY))
                .font_weight(gpui::FontWeight::SEMIBOLD)
                .text_color(rgb(design::HEADING))
                .child(title.into()),
        )
}

fn hint(text: impl Into<SharedString>) -> gpui::Div {
    div()
        .text_size(px(design::FONT_CAPTION))
        .text_color(rgb(MUTED))
        .child(text.into())
}

fn labelled(label: impl IntoElement, control: impl IntoElement) -> gpui::Div {
    div()
        .flex()
        .flex_col()
        .gap(px(design::SPACE_2))
        .child(label)
        .child(control)
}

/// A secure note as one sheet: title and folder on top, the text below in all the space left.
fn note_sheet(editor: &Editor, folder: gpui::Div, busy: bool) -> gpui::Div {
    let label = |text: &'static str, state: &Entity<InputState>| {
        let target = state.clone();
        field_label(text).on_mouse_down(gpui::MouseButton::Left, move |_, window, cx| {
            target.update(cx, |state, cx| state.focus(window, cx))
        })
    };
    let (title, note) = (&editor.fields[0], &editor.fields[4]);
    div()
        .flex_grow()
        .flex()
        .flex_col()
        .rounded(px(design::PANEL_RADIUS))
        .border_1()
        .border_color(rgb(LINE))
        .bg(surface())
        .child(
            div()
                .flex()
                .gap(px(design::SPACE_4))
                .p(px(design::SPACE_4))
                .border_b_1()
                .border_color(rgb(LINE))
                .child(
                    labelled(
                        label(tr("Title (required)"), title),
                        text_input(title)
                            .appearance(false)
                            .px_0()
                            .text_size(px(design::FONT_SUBHEADING))
                            .font_weight(gpui::FontWeight::SEMIBOLD)
                            .disabled(busy),
                    )
                    .flex_1()
                    .min_w_0(),
                )
                .child(folder.flex_none().w(px(220.))),
        )
        .child(
            div()
                .flex_grow()
                .flex()
                .flex_col()
                .gap(px(design::SPACE_2))
                .p(px(design::SPACE_4))
                .child(
                    div()
                        .flex()
                        .justify_between()
                        .child(label(tr("Note"), note))
                        .child(hint(tr("Markdown supported"))),
                )
                .child(note_area(
                    text_input(note)
                        .appearance(false)
                        .px_0()
                        .h_full()
                        .disabled(busy),
                )),
        )
}

/// A button that adds one more row to its card.
fn add_row(id: &'static str, label: &'static str) -> AppButton {
    text_link(id, label).icon("icons/plus.svg")
}

fn key_value(label: &'static str, value: String, trailing: Option<AppButton>) -> gpui::Div {
    labelled(
        field_label(label),
        div()
            .flex()
            .items_center()
            .gap(px(design::SPACE_2))
            .min_h(px(design::CONTROL_HEIGHT))
            .px(px(design::SPACE_3))
            .py(px(design::SPACE_1))
            .rounded(px(design::CONTROL_RADIUS))
            .bg(rgb(design::BACKGROUND))
            .border_1()
            .border_color(rgb(LINE))
            .font_family("Consolas")
            .text_size(px(design::FONT_LABEL))
            .child(div().flex_1().min_w_0().child(value))
            .children(trailing),
    )
}

impl VaultUi {
    pub(super) fn editor(&self, editor: &Editor, cx: &mut Context<Self>) -> gpui::AnyElement {
        let kind = editor.original.kind;
        let busy = self.job.is_some();
        let hidden_secret = self.remote
            && self
                .data
                .items
                .iter()
                .any(|item| item.id == editor.original.id)
            && !self
                .backend
                .as_ref()
                .is_some_and(|backend| backend.can_reveal(&editor.original.id));
        let secret_notice = hidden_secret.then(|| {
            hint(tr(
                "The server hides this item's private value. Saving keeps it unchanged.",
            ))
        });
        let owner = editor
            .creation
            .as_ref()
            .filter(|creation| creation.has_choices())
            .map(|creation| self.creation_fields(creation, cx));
        let folder = labelled(
            field_label(tr("Folder")).on_mouse_down(gpui::MouseButton::Left, {
                let folder = editor.folder.clone();
                move |_, window, cx| folder.update(cx, |state, cx| state.focus(window, cx))
            }),
            select_input(&editor.folder).w_full().disabled(busy),
        );
        let older = self.older_fields(editor, cx);
        let custom = self.custom_fields_editor(editor, cx);
        if kind == Kind::Note {
            return div()
                .flex_grow()
                .flex()
                .flex_col()
                .gap(px(design::SPACE_4))
                .children(secret_notice)
                .child(note_sheet(editor, folder, busy))
                .children(owner.map(|owner| card(tr("Save to")).child(owner)))
                .children(older)
                .child(custom)
                .into_any_element();
        }
        let name = field(tr("Name (required)"), &editor.fields[0], busy);
        let place = div()
            .flex()
            .flex_col()
            .gap(px(design::SPACE_4))
            .children(owner)
            .child(folder);
        div()
            .flex()
            .flex_col()
            .gap(px(design::SPACE_4))
            .children(secret_notice)
            .child(card(tr("Item details")).child(name).child(place))
            .when(kind == Kind::Login, |el| {
                el.child(self.login_credentials(editor, cx))
                    .child(self.login_uri_editor(editor, cx))
            })
            .when(kind == Kind::Ssh, |el| {
                el.child(self.ssh_editor(editor, cx))
            })
            .children(self.structured_cards(editor, busy || hidden_secret, cx))
            .children(older)
            .child(card(tr("Additional options")).child(field(
                tr("Notes"),
                &editor.fields[4],
                busy,
            )))
            .child(custom)
            .into_any_element()
    }

    /// Values from older versions of an item that its kind no longer uses.
    fn older_fields(&self, editor: &Editor, cx: &mut Context<Self>) -> Option<gpui::Div> {
        let item = &editor.original;
        if item.kind == Kind::Login {
            return None;
        }
        let busy = self.job.is_some();
        let structured = !editor.details_fields.is_empty();
        let username = !structured && !item.username.is_empty();
        let secret = item.kind != Kind::Ssh && !item.secret.is_empty();
        let uri = !item.uri.is_empty();
        (username || secret || uri).then(|| {
            card(tr("Older fields"))
                .when(username, |el| {
                    el.child(field(tr("Username / label"), &editor.fields[1], busy))
                })
                .when(secret, |el| {
                    el.child(self.editor_secret_field(
                        editor,
                        EditorSecret::Password,
                        tr("Private value"),
                        None,
                        cx,
                    ))
                })
                .when(uri, |el| {
                    el.child(field(tr("URL"), &editor.fields[3], busy))
                })
        })
    }

    fn login_credentials(&self, editor: &Editor, cx: &mut Context<Self>) -> impl IntoElement {
        let source = editor
            .clone_source
            .as_deref()
            .unwrap_or(&editor.original.id);
        let totp_unavailable = self.remote
            && self.data.items.iter().any(|item| item.id == source)
            && (editor.original.totp.is_none()
                || !self
                    .backend
                    .as_ref()
                    .is_some_and(|backend| backend.can_reveal(source)));
        card(tr("Login credentials"))
            .child(field_with_input(
                tr("Username"),
                &editor.fields[1],
                text_input(&editor.fields[1])
                    .disabled(self.job.is_some())
                    .suffix(self.generate_button(GeneratorTarget::Username, cx)),
            ))
            .child(self.editor_secret_field(
                editor,
                EditorSecret::Password,
                tr("Password"),
                Some(self.generate_button(GeneratorTarget::Password, cx)),
                cx,
            ))
            .child(self.editor_secret_field(
                editor,
                EditorSecret::Totp,
                tr("Authenticator key (TOTP)"),
                None,
                cx,
            ))
            .child(self.qr_code_actions(cx))
            .when(totp_unavailable, |el| {
                el.child(hint(tr(
                    "Sync to load older authenticator fields. Restricted keys stay unchanged.",
                )))
            })
    }

    fn generate_button(&self, target: GeneratorTarget, cx: &mut Context<Self>) -> AppButton {
        let (id, tooltip) = if target == GeneratorTarget::Username {
            ("generate-login-username", tr("Generate username"))
        } else {
            ("generate-login-password", tr("Generate password"))
        };
        icon_button(id, "icons/nav-generator.svg", tooltip)
            .disabled(!self.login_generator_allowed(target))
            .on_click(
                cx.listener(move |this, _, window, cx| {
                    this.open_draft_generator(target, window, cx)
                }),
            )
    }

    fn editor_secret_field(
        &self,
        editor: &Editor,
        secret: EditorSecret,
        label: &'static str,
        extra: Option<AppButton>,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let state = secret.state(editor).expect("Known editor secret");
        field_with_input(
            label,
            state,
            text_input(state)
                .disabled(!self.editor_secret_allowed(editor, secret))
                .suffix(
                    div()
                        .flex()
                        .child(self.editor_secret_toggle(editor, secret, label, cx))
                        .children(extra),
                ),
        )
    }

    fn login_uri_editor(&self, editor: &Editor, cx: &mut Context<Self>) -> impl IntoElement {
        let allowed = self.login_generator_allowed(GeneratorTarget::Username);
        let count = editor.uris.len();
        card(tr("Websites"))
            .children(editor.uris.iter().enumerate().map(|(index, row)| {
                let target = row.state.clone();
                let label = if count > 1 {
                    trf!("Website (URI) {}", index + 1)
                } else {
                    tr("Website (URI)").into()
                };
                let change = |id: &str, icon, tooltip, blocked, action: UriAction| {
                    icon_button(format!("uri-{id}-{index}"), icon, tooltip)
                        .disabled(!allowed || blocked)
                        .on_click(cx.listener(move |this, _, window, cx| {
                            this.change_uri(action, window, cx)
                        }))
                };
                labelled(
                    field_label(label).on_mouse_down(
                        gpui::MouseButton::Left,
                        move |_, window, cx| {
                            target.update(cx, |state, cx| state.focus(window, cx))
                        },
                    ),
                    div()
                        .flex()
                        .items_center()
                        .gap(px(design::SPACE_1))
                        .child(
                            div().flex_1().min_w_0().child(
                                text_input(&row.state).disabled(!allowed).suffix(
                                    icon_button(
                                        format!("uri-match-toggle-{index}"),
                                        "icons/nav-settings.svg",
                                        if row.match_open {
                                            tr("Hide match detection")
                                        } else {
                                            tr("Show match detection")
                                        },
                                    )
                                    .selected(row.match_open)
                                    .disabled(!allowed)
                                    .on_click(cx.listener(
                                        move |this, _, window, cx| {
                                            this.toggle_uri_match(index, window, cx)
                                        },
                                    )),
                                ),
                            ),
                        )
                        .when(count > 1, |el| {
                            el.child(change(
                                "up",
                                "icons/chevron-up.svg",
                                tr("Move up"),
                                index == 0,
                                UriAction::Move {
                                    from: index,
                                    to: index.saturating_sub(1),
                                },
                            ))
                            .child(change(
                                "down",
                                "icons/chevron-down.svg",
                                tr("Move down"),
                                index + 1 == count,
                                UriAction::Move {
                                    from: index,
                                    to: index + 1,
                                },
                            ))
                            .child(change(
                                "remove",
                                "icons/row-menu-delete.svg",
                                tr("Remove website"),
                                false,
                                UriAction::Remove(index),
                            ))
                        }),
                )
                .when(row.match_open, |el| {
                    el.child(field_label(tr("Match detection")))
                        .child(select_input(&row.match_state).w_full().disabled(!allowed))
                        .child(hint(
                            tr("Decides which pages suggest this login. Default uses your account setting."),
                        ))
                        .when(
                            matches!(row.original.match_detection, Some(2 | 4)),
                            |el| {
                                el.child(hint(tr("Warning: this advanced option increases the risk of exposing credentials.")))
                            },
                        )
                })
            }))
            .child(
                div().flex().child(
                    add_row("add-login-uri", tr("Add website"))
                        .disabled(!allowed)
                        .on_click(cx.listener(|this, _, window, cx| {
                            this.change_uri(UriAction::Add, window, cx)
                        })),
                ),
            )
    }

    fn toggle_uri_match(&mut self, index: usize, window: &mut Window, cx: &mut Context<Self>) {
        if !self.login_generator_allowed(GeneratorTarget::Username)
            || self.uri_match_confirmation.is_some()
        {
            return;
        }
        if let Some(editor) = &mut self.editor
            && let Some(row) = editor.uris.get_mut(index)
        {
            row.match_open = !row.match_open;
            if row.match_open {
                row.match_state
                    .update(cx, |state, cx| state.focus(window, cx));
            }
        }
        cx.notify();
    }

    fn ssh_editor(&self, editor: &Editor, cx: &mut Context<Self>) -> impl IntoElement {
        let allowed = self.ssh_editable();
        let secret = Zeroizing::new(editor.fields[2].read(cx).value().to_string());
        let shown = allowed && editor.revealed_fields.contains("ssh-private");
        let metadata = allowed
            .then(|| agent::public_metadata(&secret, editor.fields[0].read(cx).value().as_ref()));
        card(tr("SSH key"))
            .child(key_value(
                tr("Private key"),
                if shown {
                    secret.to_string()
                } else {
                    "••••••••••••••••".into()
                },
                Some(
                    visibility_button(
                        "edit-show-ssh-private".into(),
                        shown,
                        !allowed,
                        tr("Toggle private key visibility").into(),
                    )
                    .on_click(cx.listener(|this, _, _, cx| {
                        if this.ssh_editable()
                            && let Some(editor) = &mut this.editor
                            && !editor.revealed_fields.remove("ssh-private")
                        {
                            editor.revealed_fields.insert("ssh-private");
                        }
                        cx.notify();
                    })),
                ),
            ))
            .when_some(metadata, |el, metadata| match metadata {
                Ok(metadata) => el
                    .child(key_value(tr("Public key"), metadata.public_key, None))
                    .child(key_value(tr("Fingerprint"), metadata.fingerprint, None)),
                Err(error) => el.child(
                    div()
                        .text_color(rgb(0xa13333))
                        .child(trf!("Key metadata unavailable: {error}")),
                ),
            })
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .gap(px(design::SPACE_2))
                    .child(
                        action("import-ssh-key", tr("Import from clipboard"))
                            .disabled(!allowed)
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.import_ssh_from_clipboard(window, cx)
                            })),
                    )
                    .child(
                        action("generate-ssh-key", tr("Generate Ed25519 key"))
                            .disabled(!allowed)
                            .on_click(cx.listener(|this, _, window, cx| {
                                if this.ssh_editable()
                                    && let Some(editor) = &mut this.editor
                                {
                                    editor.revealed_fields.remove("ssh-private");
                                    editor.ssh_import = None;
                                    editor.fields[2].update(cx, |state, cx| {
                                        state.set_value(agent::generate(), window, cx)
                                    });
                                    this.error.clear();
                                }
                                cx.notify();
                            })),
                    ),
            )
            .when_some(editor.ssh_import.as_ref(), |el, pending| {
                el.child(self.ssh_import_prompt(pending, cx))
            })
    }

    /// One card per section of a card, identity or document.
    fn structured_cards(
        &self,
        editor: &Editor,
        disabled: bool,
        cx: &mut Context<Self>,
    ) -> Vec<gpui::Div> {
        let mut cards = Vec::new();
        for section in editor
            .details_fields
            .chunk_by(|a, b| a.field.section == b.field.section)
        {
            let brand = section
                .iter()
                .find(|input| input.field.key == "brand")
                .map(|input| input.value(cx))
                .filter(|brand| !brand.is_empty() && brand != "Other");
            let mut body = card(match brand {
                Some(brand) => format!("{brand} details"),
                None => section[0].field.section.to_owned(),
            });
            let mut index = 0;
            while let Some(input) = section.get(index) {
                let first = self.structured_input(editor, input, disabled, cx);
                let second = section
                    .get(index + 1)
                    .filter(|next| PAIRS.contains(&(input.field.key, next.field.key)));
                index += 1 + usize::from(second.is_some());
                body = body.child(match second {
                    Some(next) => div()
                        .flex()
                        .gap(px(design::SPACE_3))
                        .child(div().flex_1().min_w_0().child(first))
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .child(self.structured_input(editor, next, disabled, cx)),
                        )
                        .into_any_element(),
                    None => first,
                });
            }
            cards.push(body);
        }
        cards
    }

    fn structured_input(
        &self,
        editor: &Editor,
        input: &StructuredInput,
        disabled: bool,
        cx: &mut Context<Self>,
    ) -> gpui::AnyElement {
        match &input.control {
            StructuredControl::Text(state) if input.field.sensitive => {
                field_with_input(
                    tr(input.field.label),
                    state,
                    text_input(state)
                        .when(
                            matches!(editor.original.kind, Kind::Passport | Kind::DriversLicense),
                            |input| input.font_family("Consolas"),
                        )
                        .disabled(!self.editor_secret_allowed(
                            editor,
                            EditorSecret::Structured(input.field.key),
                        ))
                        .suffix(self.editor_secret_toggle(
                            editor,
                            EditorSecret::Structured(input.field.key),
                            tr(input.field.label),
                            cx,
                        )),
                )
                .into_any_element()
            }
            StructuredControl::Text(state) if input.field.key == "expYear" => number_field(
                tr(input.field.label),
                state,
                chrono::Local::now().year().unsigned_abs(),
                1..=9999,
                disabled,
            )
            .into_any_element(),
            StructuredControl::Text(state) => {
                field(tr(input.field.label), state, disabled).into_any_element()
            }
            StructuredControl::Choice(state) => labelled(
                field_label(tr(input.field.label)).on_mouse_down(gpui::MouseButton::Left, {
                    let state = state.clone();
                    move |_, window, cx| state.update(cx, |state, cx| state.focus(window, cx))
                }),
                select_input(state).w_full().disabled(disabled),
            )
            .into_any_element(),
            StructuredControl::Date(date) => date.form(
                document_date::labels(input.field.key).expect("Date labels"),
                disabled,
                cx,
            ),
        }
    }

    fn custom_fields_editor(&self, editor: &Editor, cx: &mut Context<Self>) -> gpui::Div {
        use harbor_vault::custom_fields::FieldType;
        let sensitive = self.custom_sensitive(editor);
        let busy = self.job.is_some();
        let count = editor.custom_fields.len();
        let mut form = card(tr("Custom fields"));
        for (index, row) in editor.custom_fields.iter().enumerate() {
            let editable = row.original.editable(sensitive);
            let id = row.id;
            let focus = match &row.control {
                CustomControl::Text(state) => Some(state.read(cx).focus_handle(cx)),
                CustomControl::Linked(state) => Some(state.read(cx).focus_handle(cx)),
                _ => None,
            };
            let control = match &row.control {
                CustomControl::Text(state) => {
                    let hidden = row.original.kind == FieldType::Hidden;
                    text_input(state)
                        .disabled(busy || !editable)
                        .when(hidden, |input| input.font_family("Consolas"))
                        .when(hidden && editable, |input| {
                            input.suffix(
                                visibility_button(
                                    format!("custom-eye-{id}").into(),
                                    row.revealed,
                                    busy,
                                    trf!("Toggle {} visibility", row.original.name).into(),
                                )
                                .on_click(cx.listener(
                                    move |this, _, window, cx| {
                                        this.toggle_custom_field(index, window, cx)
                                    },
                                )),
                            )
                        })
                        .into_any_element()
                }
                CustomControl::Boolean(checked) => {
                    Checkbox::new(SharedString::from(format!("custom-bool-{id}")))
                        .label(row.original.name.clone())
                        .checked(*checked)
                        .disabled(busy || !editable)
                        .on_click(cx.listener(move |this, checked, _, cx| {
                            if this.job.is_some() {
                                return;
                            }
                            if let Some(row) = this
                                .editor
                                .as_mut()
                                .and_then(|editor| editor.custom_fields.get_mut(index))
                            {
                                row.control = CustomControl::Boolean(*checked);
                            }
                            cx.notify();
                        }))
                        .into_any_element()
                }
                CustomControl::Linked(state) => select_input(state)
                    .w_full()
                    .disabled(busy || !editable)
                    .into_any_element(),
                CustomControl::Unsupported => {
                    hint(tr("Unsupported custom field retained unchanged.")).into_any_element()
                }
            };
            let shift = |down: bool| {
                icon_button(
                    format!("custom-move-{id}-{down}"),
                    if down {
                        "icons/chevron-down.svg"
                    } else {
                        "icons/chevron-up.svg"
                    },
                    if down { tr("Move down") } else { tr("Move up") },
                )
                .disabled(busy || if down { index + 1 >= count } else { index == 0 })
                .on_click(
                    cx.listener(move |this, _, _, cx| this.move_custom_field(index, down, cx)),
                )
            };
            form = form.child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(design::SPACE_2))
                    .when(row.original.kind != FieldType::Boolean, |el| {
                        el.child(field_label(row.original.name.clone()).on_mouse_down(
                            gpui::MouseButton::Left,
                            move |_, window, _| {
                                if let Some(focus) = &focus {
                                    focus.focus(window);
                                }
                            },
                        ))
                    })
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(design::SPACE_1))
                            .child(div().flex_1().min_w_0().child(control))
                            .when(editable, |el| {
                                el.child(
                                    icon_button(
                                        format!("custom-label-{id}"),
                                        "icons/row-menu-edit.svg",
                                        tr("Edit label"),
                                    )
                                    .disabled(busy)
                                    .on_click(cx.listener(
                                        move |this, _, window, cx| {
                                            this.open_custom_field(Some(index), window, cx)
                                        },
                                    )),
                                )
                            })
                            .when(editable && count > 1, |el| {
                                el.child(shift(false)).child(shift(true))
                            }),
                    ),
            );
        }
        form.child(
            div().flex().child(
                add_row("custom-add", tr("Add field"))
                    .disabled(busy)
                    .on_click(
                        cx.listener(|this, _, window, cx| this.open_custom_field(None, window, cx)),
                    ),
            ),
        )
    }

    fn custom_field_editable(&self, index: usize) -> bool {
        self.job.is_none()
            && self.editor.as_ref().is_some_and(|editor| {
                editor
                    .custom_fields
                    .get(index)
                    .is_some_and(|row| row.original.editable(self.custom_sensitive(editor)))
            })
    }

    fn toggle_custom_field(&mut self, index: usize, window: &mut Window, cx: &mut Context<Self>) {
        if self.custom_field_editable(index)
            && let Some(row) = self
                .editor
                .as_mut()
                .and_then(|editor| editor.custom_fields.get_mut(index))
        {
            row.revealed = !row.revealed;
            if let CustomControl::Text(state) = &row.control {
                state.update(cx, |state, cx| state.set_masked(!row.revealed, window, cx));
            }
            if row.revealed {
                self.record_editor_event(Some(server::CipherEventKind::HiddenFieldRevealed));
            }
        }
        cx.notify();
    }

    fn move_custom_field(&mut self, index: usize, down: bool, cx: &mut Context<Self>) {
        if self.custom_field_editable(index)
            && let Some(editor) = &mut self.editor
        {
            let to = if down {
                index + 1
            } else {
                index.saturating_sub(1)
            };
            if to < editor.custom_fields.len() {
                editor.custom_fields.swap(index, to);
            }
        }
        cx.notify();
    }
}
