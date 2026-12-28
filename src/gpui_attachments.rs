use super::*;
use harbor_vault::locale::tr;
use harbor_vault::trf;

#[derive(Default)]
pub(super) struct Picker {
    pub(super) task: Option<Task<()>>,
    pub(super) generation: u64,
    pub(super) upload: Option<attachment_upload_ui::Selection>,
    pub(super) upload_focus: Option<gpui::FocusHandle>,
    pub(super) progress: Option<u8>,
}

fn suggested_name(name: &str) -> String {
    let name = name.rsplit(['/', '\\']).next().unwrap_or_default();
    let name: String = name
        .chars()
        .take(120)
        .map(|ch| {
            if ch.is_control() || "<>:\"/\\|?*".contains(ch) {
                '_'
            } else {
                ch
            }
        })
        .collect();
    let name = name.trim_end_matches(['.', ' ']);
    if name.is_empty() {
        return "attachment".into();
    }
    let stem = name
        .split('.')
        .next()
        .unwrap_or_default()
        .trim()
        .to_ascii_uppercase();
    let reserved = matches!(stem.as_str(), "CON" | "PRN" | "AUX" | "NUL")
        || (stem.starts_with("COM") || stem.starts_with("LPT"))
            && stem.chars().count() == 4
            && stem
                .chars()
                .last()
                .is_some_and(|ch| "0123456789¹²³".contains(ch));
    if reserved {
        format!("_{name}")
    } else {
        name.to_owned()
    }
}

impl VaultUi {
    pub(super) fn clear_attachment_picker(&mut self) {
        self.attachment_picker.generation = self.attachment_picker.generation.wrapping_add(1);
        self.attachment_picker.task = None;
        self.attachment_picker.upload = None;
        self.attachment_picker.upload_focus = None;
        self.attachment_picker.progress = None;
    }

    pub(super) fn attachment_details(
        &self,
        item: &Item,
        cx: &mut Context<Self>,
    ) -> gpui::AnyElement {
        let rows = match self
            .backend
            .as_ref()
            .map(|backend| backend.attachments(&item.id))
        {
            Some(Ok(rows)) => rows,
            Some(Err(error)) => {
                return div()
                    .text_color(rgb(0xa13333))
                    .child(trf!("Attachments unavailable: {error:#}"))
                    .into_any_element();
            }
            None => return div().into_any_element(),
        };
        let empty = rows.is_empty();
        div()
            .flex()
            .flex_col()
            .gap(px(design::SPACE_3))
            .child(
                div()
                    .text_size(px(design::FONT_BODY))
                    .font_weight(gpui::FontWeight::SEMIBOLD)
                    .child(tr("Attachments")),
            )
            .when(empty, |el| {
                el.child(
                    div()
                        .text_size(px(design::FONT_CAPTION))
                        .text_color(rgb(MUTED))
                        .child(tr("No attachments")),
                )
            })
            .children(rows.into_iter().map(|row| {
                let id = item.id.clone();
                let attachment = row.id.clone();
                let download_id = id.clone();
                let download_attachment = attachment.clone();
                let delete_id = id.clone();
                let delete_attachment = attachment.clone();
                let delete_name = row.file_name.clone();
                let can_read = !row.has_decryption_error
                    && self
                        .backend
                        .as_ref()
                        .is_some_and(|backend| backend.can_reveal(&item.id));
                let can_delete = self
                    .backend
                    .as_ref()
                    .is_some_and(|backend| backend.can_delete_attachment(&item.id, &row.id));
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(px(design::SPACE_3))
                    .child(
                        div()
                            .flex_1()
                            .flex()
                            .flex_col()
                            .min_w_0()
                            .child(div().truncate().child(row.file_name))
                            .child(
                                div()
                                    .text_size(px(design::FONT_CAPTION))
                                    .text_color(rgb(MUTED))
                                    .child(row.size_name),
                            ),
                    )
                    .when(can_read && !row.needs_upgrade, |el| {
                        el.child(
                            icon_button(
                                SharedString::from(format!("download-attachment-{}", row.id)),
                                "icons/download.svg",
                                tr("Download attachment"),
                            )
                            .disabled(
                                self.attachment_picker.task.is_some()
                                    || self.transfer_picker.is_some(),
                            )
                            .on_click(cx.listener(
                                move |this, _, window, cx| {
                                    this.choose_attachment_download(
                                        &download_id,
                                        &download_attachment,
                                        window,
                                        cx,
                                    )
                                },
                            )),
                        )
                    })
                    .when(can_read && row.needs_upgrade, |el| {
                        el.child(
                            action(
                                SharedString::from(format!("fix-attachment-{}", row.id)),
                                tr("Fix encryption"),
                            )
                            .disabled(item.trash || item.archived)
                            .on_click(cx.listener(
                                move |this, _, _, cx| this.fix_attachment(&id, &attachment, cx),
                            )),
                        )
                    })
                    .when(can_delete, |el| {
                        el.child(
                            icon_button(
                                SharedString::from(format!("delete-attachment-{}", row.id)),
                                "icons/row-menu-delete.svg",
                                tr("Delete attachment"),
                            )
                            .on_click(cx.listener(
                                move |this, _, window, cx| {
                                    this.confirm_attachment_delete(
                                        &delete_id,
                                        &delete_attachment,
                                        &delete_name,
                                        window,
                                        cx,
                                    )
                                },
                            )),
                        )
                    })
            }))
            .child(self.attachment_upload_form(&item.id, cx))
            .into_any_element()
    }

    fn confirm_attachment_delete(
        &mut self,
        id: &str,
        attachment_id: &str,
        name: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.job.is_some()
            || self.editor.is_some()
            || self.ssh_dialog_open
            || self.attachment_picker.task.is_some()
            || self.transfer_picker.is_some()
            || self.delete_confirmation.is_some()
            || self.attachment_target() != Some(id)
        {
            return;
        }
        let Some(backend) = self
            .backend
            .as_ref()
            .filter(|backend| backend.can_delete_attachment(id, attachment_id))
        else {
            return;
        };
        let account = match backend.active_account() {
            Ok(account) => account,
            Err(error) => {
                self.error = format!("{error:#}");
                cx.notify();
                return;
            }
        };
        self.clear_attachment_picker();
        let target = DeleteTarget::Attachment {
            account,
            item_id: id.to_owned(),
            attachment_id: attachment_id.to_owned(),
            generation: self.attachment_picker.generation,
        };
        self.open_delete_confirmation(target, name.to_owned(), false, window, cx);
    }

    fn fix_attachment(&mut self, id: &str, attachment_id: &str, cx: &mut Context<Self>) {
        if self.job.is_some()
            || self.editor.is_some()
            || self.ssh_dialog_open
            || self.attachment_picker.task.is_some()
            || self.transfer_picker.is_some()
            || self.attachment_target() != Some(id)
        {
            return;
        }
        let id = id.to_owned();
        let attachment_id = attachment_id.to_owned();
        let control = std::sync::Arc::new(vault_transfer::TransferControl::default());
        let worker_control = control.clone();
        self.start_job_result(
            JobKind::FixAttachment,
            Some(control),
            move |backend| {
                backend
                    .upgrade_attachment(&id, &attachment_id, &worker_control)
                    .map(|()| None)
            },
            cx,
        );
    }

    fn choose_attachment_download(
        &mut self,
        id: &str,
        attachment_id: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.job.is_some()
            || self.editor.is_some()
            || self.ssh_dialog_open
            || self.attachment_picker.task.is_some()
            || self.transfer_picker.is_some()
            || self.attachment_target() != Some(id)
        {
            return;
        }
        let result = self
            .backend
            .as_ref()
            .context("Unlock the vault first")
            .and_then(|backend| backend.attachments(id));
        let row = match result.and_then(|rows| {
            rows.into_iter()
                .find(|row| {
                    row.id == attachment_id
                        && !row.needs_upgrade
                        && !row.has_decryption_error
                        && !row.file_name.is_empty()
                })
                .context("Attachment no longer available")
        }) {
            Ok(row) => row,
            Err(error) => {
                self.error = format!("{error:#}");
                cx.notify();
                return;
            }
        };
        let name = suggested_name(&row.file_name);
        let directory = self
            .path
            .parent()
            .unwrap_or_else(|| std::path::Path::new("."));
        let receiver = cx.prompt_for_new_path(directory, Some(&name));
        self.await_attachment_destination(
            id.to_owned(),
            attachment_id.to_owned(),
            async move { receiver.await.context("File picker closed unexpectedly")? },
            window,
            cx,
        );
    }

    fn await_attachment_destination(
        &mut self,
        id: String,
        attachment_id: String,
        selection: impl std::future::Future<Output = Result<Option<PathBuf>>> + 'static,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let account = match self
            .backend
            .as_ref()
            .context("Unlock the vault first")
            .and_then(DesktopVault::active_account)
        {
            Ok(account) => account,
            Err(error) => {
                self.error = format!("{error:#}");
                cx.notify();
                return;
            }
        };
        let generation = self.attachment_picker.generation;
        self.error.clear();
        self.status = "Choose a new file for this attachment.".into();
        self.attachment_picker.task = Some(cx.spawn_in(window, async move |weak, cx| {
            let result = selection.await;
            if let Err(error) = weak.update_in(cx, move |this, _, cx| {
                if this.attachment_picker.generation != generation {
                    return;
                }
                this.attachment_picker.task = None;
                if !this.opened
                    || this.attachment_target() != Some(&id)
                    || this.job.is_some()
                    || this.editor.is_some()
                    || this.ssh_dialog_open
                    || this
                        .backend
                        .as_ref()
                        .and_then(|backend| backend.active_account().ok())
                        .as_ref()
                        != Some(&account)
                {
                    this.status =
                        "Attachment selection discarded because the vault view changed.".into();
                    cx.notify();
                    return;
                }
                match result {
                    Ok(Some(path)) => {
                        let control =
                            std::sync::Arc::new(vault_transfer::TransferControl::default());
                        let worker = control.clone();
                        this.start_job_result(
                            JobKind::DownloadAttachment,
                            Some(control),
                            move |backend| {
                                backend
                                    .save_attachment(&id, &attachment_id, &path, &worker)
                                    .map(|()| None)
                            },
                            cx,
                        );
                    }
                    Ok(None) => this.status = "Attachment download cancelled.".into(),
                    Err(error) => this.error = format!("{error:#}"),
                }
                cx.notify();
            }) {
                eprintln!("Attachment file selection discarded: {error}");
            }
        }));
        cx.notify();
    }
}
