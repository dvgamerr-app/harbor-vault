//! Native row Copy keeps its proof continuation independent of the details drawer.
use super::*;
use harbor_vault::locale::tr;
use harbor_vault::row_copy::Field as CopyField;
use harbor_vault::trf;
use harbor_vault::vault_appearance::CopyMode;

pub(super) struct PendingCopy {
    pub(super) id: String,
    field: CopyField,
    account: Option<ActiveAccount>,
    generation: u64,
}

impl VaultUi {
    pub(super) fn row_actions(&self, item: &Item, cx: &mut Context<Self>) -> gpui::AnyElement {
        let mut controls = div()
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
                        icon_button(
                            format!("row-launch-{id}"),
                            "icons/row-external-link.svg",
                            tr("Launch website"),
                        )
                        .disabled(self.job.is_some())
                        .on_click(cx.listener(
                            move |this, _, window, cx| {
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
                            },
                        )),
                    );
                }
                Ok(None) => {}
                Err(error) => {
                    controls = controls.child(
                        div()
                            .text_size(px(design::FONT_CAPTION))
                            .child(trf!("Launch unavailable: {error:#}")),
                    );
                }
            }
        }
        controls
            .child(self.row_copy_control(item, cx))
            .child(self.row_more_button(item, cx))
            .into_any_element()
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
                    .label(tr("Show quick copy actions in vault"))
                    .checked(self.appearance.preferences.copy_buttons == CopyMode::Quick)
                    .disabled(self.job.is_some() || !self.appearance.can_save())
                    .on_click(cx.listener(|this, checked, window, cx| {
                        if !this.opened || this.job.is_some() {
                            return;
                        }
                        let copy_buttons = if *checked {
                            CopyMode::Quick
                        } else {
                            CopyMode::Combined
                        };
                        this.change_appearance(
                            |saved| saved.copy_buttons = copy_buttons,
                            window,
                            cx,
                        );
                        this.invalidate_row_copy();
                        this.notify_folder_dialog(cx);
                    })),
            )
            .children(self.appearance_error())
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
                if self.copy_to_clipboard(value, window, cx) {
                    self.toasts.copied(tr("Value copied to clipboard."));
                }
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
        // The check covered this copy only.
        if let Some(backend) = self.backend.as_mut() {
            backend.select_item(None);
            self.data = backend.contents();
        }
        self.close_unverified_item();
    }

    pub(super) fn row_copy_control(&self, item: &Item, cx: &mut Context<Self>) -> gpui::AnyElement {
        if item.trash || item.archived || item.kind == Kind::Passkey {
            return div().into_any_element();
        }
        if self.appearance.preferences.copy_buttons == CopyMode::Quick
            && matches!(item.kind, Kind::Login | Kind::Card)
        {
            return self.quick_copy_controls(item, cx);
        }
        let result = self
            .backend
            .as_ref()
            .context("Vault is unavailable")
            .and_then(|backend| backend.row_copy_fields(&item.id));
        let (fields, notice) = match result {
            Ok(fields) => (fields, None),
            Err(error) => (Vec::new(), Some(trf!("Copy unavailable: {error:#}"))),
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
                tr("No details to copy").into()
            } else if single {
                tr(fields[0].label()).into()
            } else {
                tr("Copy").into()
            }
        });
        let trigger = icon_button(format!("row-copy-{id}"), COPY, tooltip)
            .disabled(self.job.is_some() || fields.is_empty());
        if single {
            let field = fields[0];
            return div()
                .flex_none()
                .child(trigger.on_click(cx.listener(move |this, _, window, cx| {
                    this.begin_row_copy(&id, field, &account, generation, window, cx);
                })))
                .into_any_element();
        }
        let view = cx.entity().downgrade();
        let menu_id = id.clone();
        div()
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
                                            .child(trf!("Copy unavailable: {error:#}")),
                                    )
                                    .into_any_element();
                            }
                        };
                        for field in fields {
                            let weak = view.clone();
                            let id = id.clone();
                            let account = account.clone();
                            menu = menu.child(
                                AppButton::new(
                                    SharedString::from(format!("row-copy-{}-{id}", field.key())),
                                    Look::Plain,
                                )
                                .w_full()
                                .justify_start()
                                .label(tr(field.label()))
                                .on_click(move |_, window, cx| {
                                    let _ = weak.update(cx, |this, cx| {
                                        this.begin_row_copy(
                                            &id, field, &account, generation, window, cx,
                                        )
                                    });
                                }),
                            );
                        }
                        menu.into_any_element()
                    }),
            )
            .into_any_element()
    }

    fn quick_copy_controls(&self, item: &Item, cx: &mut Context<Self>) -> gpui::AnyElement {
        let result = self
            .backend
            .as_ref()
            .context("Vault is unavailable")
            .and_then(|backend| backend.row_copy_availability(&item.id));
        let options = match result {
            Ok(options) => options,
            Err(error) => {
                return div()
                    .flex_none()
                    .child(
                        icon_button(
                            format!("quick-copy-unavailable-{}", item.id),
                            COPY,
                            trf!("Copy unavailable: {error:#}"),
                        )
                        .disabled(true),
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
                CopyField::Username => ("user", tr("No username")),
                CopyField::Password => ("key", tr("No password")),
                CopyField::Totp => ("clock", tr("No verification code")),
                CopyField::CardNumber => ("hashtag", tr("No number")),
                _ => ("key", tr("No security code")),
            };
            let id = item.id.clone();
            let account = account.clone();
            controls = controls.child(
                icon_button(
                    format!("row-quick-{}-{id}", field.key()),
                    format!("icons/row-{icon}.svg"),
                    if present { tr(field.label()) } else { empty },
                )
                .disabled(self.job.is_some() || !enabled)
                .on_click(cx.listener(move |this, _, window, cx| {
                    this.begin_row_copy(&id, field, &account, generation, window, cx)
                })),
            );
        }
        controls.into_any_element()
    }
}
