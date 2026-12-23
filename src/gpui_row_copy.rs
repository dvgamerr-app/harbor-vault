//! Native row Copy keeps its proof continuation independent of the details drawer.
use super::*;
use harbor_vault::row_copy::Field as CopyField;
use harbor_vault::vault_appearance::{CopyMode, Store};

pub(super) struct Appearance {
    store: Option<Store>,
    mode: CopyMode,
    error: String,
}
impl Appearance {
    pub(super) fn new() -> Self {
        match harbor_vault::window_state::application_path().and_then(Store::new) {
            Ok(store) => {
                let (mode, error) = match store.load() {
                    Ok(mode) => (mode, String::new()),
                    Err(error) => (
                        CopyMode::Combined,
                        format!("Appearance preference could not be loaded: {error:#}"),
                    ),
                };
                Self {
                    store: Some(store),
                    mode,
                    error,
                }
            }
            Err(error) => Self {
                store: None,
                mode: CopyMode::Combined,
                error: format!("Appearance preference is unavailable: {error:#}"),
            },
        }
    }
}

pub(super) struct PendingCopy {
    pub(super) id: String,
    field: CopyField,
    account: Option<ActiveAccount>,
    generation: u64,
}

impl VaultUi {
    pub(super) fn row_actions(&self, item: &Item, cx: &mut Context<Self>) -> gpui::AnyElement {
        let mut controls = div()
            .w(px(self.row_options_width() - 12.))
            .flex_none()
            .flex()
            .items_center()
            .justify_end()
            .gap(px(design::SPACE_1));
        if item.decryption_failure {
            return controls
                .child(self.row_more_button(item, cx))
                .into_any_element();
        }
        if let Some(backend) = &self.backend {
            match backend.row_launch_uri(&item.id) {
                Ok(Some(_)) => {
                    let id = item.id.clone();
                    let account = backend.selected_account();
                    let generation = self.row_copy_generation;
                    controls = controls.child(
                        Button::new(SharedString::from(format!("row-launch-{id}")))
                            .ghost()
                            .w(px(40.))
                            .h(px(40.))
                            .icon(
                                gpui_component::Icon::default().path("icons/row-external-link.svg"),
                            )
                            .tooltip("Launch website")
                            .disabled(self.job.is_some())
                            .on_click(cx.listener(move |this, _, window, cx| {
                                if !this.opened
                                    || this.job.is_some()
                                    || window.has_active_dialog(cx)
                                    || generation != this.row_copy_generation
                                    || this
                                        .backend
                                        .as_ref()
                                        .is_none_or(|backend| backend.selected_account() != account)
                                {
                                    return;
                                }
                                match this
                                    .backend
                                    .as_ref()
                                    .context("Vault is unavailable")
                                    .and_then(|backend| backend.row_launch_uri(&id))
                                {
                                    Ok(Some(uri)) => cx.open_url(&uri),
                                    Ok(None) => {}
                                    Err(error) => {
                                        this.error = format!("Cannot launch URI: {error:#}");
                                        cx.notify();
                                    }
                                }
                            })),
                    );
                }
                Ok(None) => {}
                Err(error) => {
                    controls = controls.child(
                        div()
                            .text_size(px(design::FONT_CAPTION))
                            .child(format!("Launch unavailable: {error:#}")),
                    );
                }
            }
        }
        controls
            .child(self.row_copy_control(item, cx))
            .child(self.row_more_button(item, cx))
            .into_any_element()
    }

    pub(super) fn row_options_width(&self) -> f32 {
        if self.copy_appearance.mode == CopyMode::Quick {
            224.
        } else {
            160.
        }
    }

    pub(super) fn row_copy_preference(&self, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .flex()
            .flex_col()
            .gap(px(design::SPACE_2))
            .child(
                Checkbox::new("show-quick-copy-actions")
                    .h(px(32.))
                    .items_center()
                    .label("Show quick copy actions in vault")
                    .checked(self.copy_appearance.mode == CopyMode::Quick)
                    .disabled(self.job.is_some() || self.copy_appearance.store.is_none())
                    .on_click(cx.listener(|this, checked, _, cx| {
                        if !this.opened || this.job.is_some() {
                            return;
                        }
                        let mode = if *checked {
                            CopyMode::Quick
                        } else {
                            CopyMode::Combined
                        };
                        let result = this
                            .copy_appearance
                            .store
                            .as_ref()
                            .context("Appearance preference is unavailable")
                            .and_then(|store| store.save(mode));
                        match result {
                            Ok(()) => {
                                this.copy_appearance.mode = mode;
                                this.copy_appearance.error.clear();
                                this.invalidate_row_copy();
                            }
                            Err(error) => {
                                this.copy_appearance.error =
                                    format!("Appearance preference was not saved: {error:#}")
                            }
                        }
                        this.notify_folder_dialog(cx);
                        cx.notify();
                    })),
            )
            .when(!self.copy_appearance.error.is_empty(), |el| {
                el.child(
                    div()
                        .text_size(px(design::FONT_BODY))
                        .text_color(rgb(design::BODY))
                        .child(self.copy_appearance.error.clone()),
                )
            })
    }
    pub(super) fn invalidate_row_copy(&mut self) {
        self.row_copy_generation = self.row_copy_generation.wrapping_add(1);
        self.row_copy_menu = None;
        self.pending_row_copy = None;
        self.row_menu.pending = None;
    }

    pub(super) fn begin_row_copy(
        &mut self,
        id: &str,
        field: CopyField,
        account: &Option<ActiveAccount>,
        generation: u64,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !self.opened
            || self.job.is_some()
            || self.row_copy_generation != generation
            || self
                .backend
                .as_ref()
                .is_none_or(|backend| backend.selected_account() != *account)
            || window.has_active_dialog(cx)
            || !self.navigate(cx)
        {
            return;
        }
        self.row_copy_menu = None;
        let fields = self
            .backend
            .as_ref()
            .context("Vault is unavailable")
            .and_then(|backend| backend.row_copy_fields(id));
        match fields {
            Err(error) => {
                self.error = format!("Cannot copy field: {error:#}");
                cx.notify();
                return;
            }
            Ok(fields) if !fields.contains(&field) => {
                cx.notify();
                return;
            }
            Ok(_) => {}
        }
        if field.protected()
            && self.backend.as_ref().is_some_and(|backend| {
                backend.item_access(id) == server::ItemAccess::PasswordRequired
            })
        {
            self.select_item(None);
            self.pending_row_copy = Some(PendingCopy {
                id: id.to_owned(),
                field,
                account: account.clone(),
                generation: self.row_copy_generation,
            });
            self.queue_reprompt(window, cx);
        } else {
            self.copy_row_value(id, field, window, cx);
        }
        cx.notify();
    }

    fn copy_row_value(
        &mut self,
        id: &str,
        field: CopyField,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let result = (|| -> Result<_> {
            let backend = self.backend.as_ref().context("Vault is unavailable")?;
            let now = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)?
                .as_secs();
            let value = backend.row_copy_value(id, field, now)?;
            let kind = self
                .data
                .items
                .iter()
                .find(|item| item.id == id)
                .context("Item no longer exists")?
                .kind;
            Ok((value, kind))
        })();
        match result {
            Ok((value, kind)) if !value.is_empty() => {
                self.copy_to_clipboard(value, window, cx);
                self.error.clear();
                self.status = "Value copied to clipboard.".into();
                if field.event(kind).is_some()
                    && let Some(backend) = self.backend.as_mut()
                    && let Err(error) = backend.collect_row_copy_event(id, field)
                {
                    self.error =
                        format!("Action completed, but its event could not be recorded: {error:#}");
                }
            }
            Ok(_) => {}
            Err(error) => {
                self.error = format!("Cannot copy field: {error:#}");
                self.status.clear();
            }
        }
    }

    pub(super) fn finish_row_copy(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(pending) = self.pending_row_copy.take() else {
            return;
        };
        if self.opened
            && pending.generation == self.row_copy_generation
            && self.backend.as_ref().is_some_and(|backend| {
                backend.selected_account() == pending.account
                    && backend.item_access(&pending.id) == server::ItemAccess::Allowed
            })
        {
            self.copy_row_value(&pending.id, pending.field, window, cx);
        }
        if let Some(backend) = self.backend.as_mut() {
            backend.select_item(None);
            self.data = backend.contents();
        }
    }

    pub(super) fn row_copy_control(&self, item: &Item, cx: &mut Context<Self>) -> gpui::AnyElement {
        let width = self.row_options_width() - 100.;
        if item.trash || item.archived || item.kind == Kind::Passkey {
            return div().w(px(width)).flex_none().into_any_element();
        }
        if self.copy_appearance.mode == CopyMode::Quick
            && matches!(item.kind, Kind::Login | Kind::Card)
        {
            return self.quick_copy_controls(item, width, cx);
        }
        let result = self
            .backend
            .as_ref()
            .context("Vault is unavailable")
            .and_then(|backend| backend.row_copy_fields(&item.id));
        let (fields, notice) = match result {
            Ok(fields) => (fields, None),
            Err(error) => (Vec::new(), Some(format!("Copy unavailable: {error:#}"))),
        };
        let id = item.id.clone();
        let account = self
            .backend
            .as_ref()
            .and_then(|backend| backend.selected_account());
        let generation = self.row_copy_generation;
        let single = fields.len() == 1 && item.kind != Kind::Ssh;
        let tooltip = notice.unwrap_or_else(|| {
            if fields.is_empty() {
                "No details to copy".into()
            } else if single {
                fields[0].label().into()
            } else {
                "Copy".into()
            }
        });
        let trigger = Button::new(SharedString::from(format!("row-copy-{id}")))
            .ghost()
            .icon(gpui_component::Icon::default().path("icons/row-copy.svg"))
            .w(px(32.))
            .h(px(32.))
            .tooltip(tooltip)
            .disabled(self.job.is_some() || fields.is_empty());
        if single {
            let field = fields[0];
            return div()
                .w(px(width))
                .flex_none()
                .child(trigger.on_click(cx.listener(move |this, _, window, cx| {
                    this.begin_row_copy(&id, field, &account, generation, window, cx);
                })))
                .into_any_element();
        }
        let view = cx.entity().downgrade();
        let menu_id = id.clone();
        div()
            .w(px(width))
            .flex_none()
            .child(
                Popover::new(SharedString::from(format!("row-copy-menu-{id}")))
                    .open(self.row_copy_menu.as_deref() == Some(&id))
                    .on_open_change(cx.listener(move |this, open, _, cx| {
                        this.row_copy_menu =
                            (*open && this.job.is_none() && this.row_copy_generation == generation)
                                .then(|| menu_id.clone());
                        cx.notify();
                    }))
                    .trigger(trigger)
                    .content(move |_, _, cx| {
                        let mut menu = div().w(px(240.)).p(px(design::SPACE_1)).flex().flex_col();
                        let Some(owner) = view.upgrade() else {
                            return menu.into_any_element();
                        };
                        let this = owner.read(cx);
                        let backend = this.backend.as_ref().filter(|backend| {
                            backend.selected_account() == account
                                && this.row_copy_generation == generation
                                && this.job.is_none()
                        });
                        let Some(backend) = backend else {
                            return menu.into_any_element();
                        };
                        let fields = match backend.row_copy_fields(&id) {
                            Ok(fields) => fields,
                            Err(error) => {
                                return menu
                                    .child(
                                        div()
                                            .p(px(design::SPACE_2))
                                            .text_size(px(design::FONT_BODY))
                                            .child(format!("Copy unavailable: {error:#}")),
                                    )
                                    .into_any_element();
                            }
                        };
                        for field in fields {
                            let weak = view.clone();
                            let id = id.clone();
                            let account = account.clone();
                            menu = menu.child(
                                Button::new(SharedString::from(format!(
                                    "row-copy-{}-{id}",
                                    field.key()
                                )))
                                .ghost()
                                .w_full()
                                .justify_start()
                                .label(field.label())
                                .on_click(
                                    move |_, window, cx| {
                                        let _ = weak.update(cx, |this, cx| {
                                            this.begin_row_copy(
                                                &id, field, &account, generation, window, cx,
                                            )
                                        });
                                    },
                                ),
                            );
                        }
                        menu.into_any_element()
                    }),
            )
            .into_any_element()
    }

    fn quick_copy_controls(
        &self,
        item: &Item,
        width: f32,
        cx: &mut Context<Self>,
    ) -> gpui::AnyElement {
        let result = self
            .backend
            .as_ref()
            .context("Vault is unavailable")
            .and_then(|backend| backend.row_copy_availability(&item.id));
        let options = match result {
            Ok(options) => options,
            Err(error) => {
                return div()
                    .w(px(width))
                    .flex_none()
                    .child(
                        Button::new(SharedString::from(format!(
                            "quick-copy-unavailable-{}",
                            item.id
                        )))
                        .icon(gpui_component::Icon::default().path("icons/row-copy.svg"))
                        .disabled(true)
                        .tooltip(format!("Copy unavailable: {error:#}")),
                    )
                    .into_any_element();
            }
        };
        let fields: &[CopyField] = if item.kind == Kind::Login {
            &[CopyField::Username, CopyField::Password, CopyField::Totp]
        } else {
            &[CopyField::CardNumber, CopyField::SecurityCode]
        };
        let generation = self.row_copy_generation;
        let account = self
            .backend
            .as_ref()
            .and_then(|backend| backend.selected_account());
        let mut controls = div()
            .w(px(width))
            .flex_none()
            .flex()
            .items_center()
            .gap(px(design::SPACE_1));
        for &field in fields {
            let availability = options.iter().find(|option| option.field == field);
            if field == CopyField::Password && availability.is_none_or(|option| !option.permitted) {
                continue;
            }
            let present = availability.is_some_and(|option| option.present);
            let enabled = availability.is_some_and(|option| option.present && option.permitted);
            let (icon, empty) = match field {
                CopyField::Username => ("user", "No username"),
                CopyField::Password => ("key", "No password"),
                CopyField::Totp => ("clock", "No verification code"),
                CopyField::CardNumber => ("hashtag", "No number"),
                _ => ("key", "No security code"),
            };
            let id = item.id.clone();
            let account = account.clone();
            controls = controls.child(
                Button::new(SharedString::from(format!(
                    "row-quick-{}-{id}",
                    field.key()
                )))
                .ghost()
                .w(px(32.))
                .h(px(32.))
                .icon(gpui_component::Icon::default().path(format!("icons/row-{icon}.svg")))
                .tooltip(if present { field.label() } else { empty })
                .disabled(self.job.is_some() || !enabled)
                .on_click(cx.listener(move |this, _, window, cx| {
                    this.begin_row_copy(&id, field, &account, generation, window, cx)
                })),
            );
        }
        controls.into_any_element()
    }
}
