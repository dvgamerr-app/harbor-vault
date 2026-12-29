use super::*;
use anyhow::ensure;
use harbor_vault::locale::{tr, tr_message};
use harbor_vault::trf;

#[derive(Clone)]
pub(super) struct Selection {
    account: ActiveAccount,
    id: String,
    path: PathBuf,
    name: String,
    bytes: u64,
}

fn selected_file(paths: Vec<PathBuf>) -> Result<(PathBuf, String, u64)> {
    ensure!(paths.len() == 1, "Choose one attachment file");
    let path = paths
        .into_iter()
        .next()
        .context("Choose an attachment file")?;
    ensure!(path.is_absolute(), "Choose an absolute attachment path");
    let name = path
        .file_name()
        .and_then(|name| name.to_str())
        .context("Attachment file name is unavailable")?
        .to_owned();
    let metadata =
        std::fs::metadata(&path).context("Cannot inspect the selected attachment file")?;
    ensure!(metadata.is_file(), "Choose a regular attachment file");
    ensure!(
        metadata.len() <= server::MAX_ATTACHMENT_BYTES as u64,
        "Attachment exceeds 500 MiB"
    );
    Ok((path, name, metadata.len()))
}

impl VaultUi {
    fn upload_reason(&self, id: &str) -> Option<String> {
        let result = (|| -> Result<()> {
            let backend = self
                .backend
                .as_ref()
                .context("Wait for the current operation to finish")?;
            backend.attachment_upload_access(id)?;
            if let Some(file) = &self.attachment_picker.upload {
                ensure!(
                    file.id == id && backend.active_account()? == file.account,
                    "Choose the file again for this vault item"
                );
                ensure!(
                    !backend
                        .attachments(id)?
                        .iter()
                        .any(|row| !row.has_decryption_error && row.file_name == file.name),
                    "An attachment with this file name already exists"
                );
            }
            Ok(())
        })();
        result.err().map(|error| format!("{error:#}"))
    }

    pub(super) fn attachment_upload_form(
        &self,
        id: &str,
        cx: &mut Context<Self>,
    ) -> gpui::AnyElement {
        let busy = self
            .job
            .as_ref()
            .is_some_and(|job| matches!(job.kind, JobKind::UploadAttachment));
        let picking = self.attachment_picker.task.is_some();
        let reason = if busy { None } else { self.upload_reason(id) };
        let file = self
            .attachment_picker
            .upload
            .as_ref()
            .filter(|file| file.id == id);
        if !busy
            && !picking
            && file.is_none()
            && let Some(reason) = reason.as_ref()
        {
            return div()
                .text_size(px(design::FONT_CAPTION))
                .text_color(rgb(MUTED))
                .child(tr_message(reason))
                .into_any_element();
        }
        let blocked = self.job.is_some()
            || picking
            || self.editor.is_some()
            || self.ssh_dialog_open
            || self.delete_confirmation.is_some()
            || self.transfer_picker.is_some();
        let generation = self.attachment_picker.generation;
        let select_id = id.to_owned();
        let percent = self
            .job
            .as_ref()
            .and_then(|job| job.transfer.as_ref())
            .and_then(|control| control.upload_progress())
            .unwrap_or(0);
        div()
            .id("attachment-upload-form")
            .flex()
            .flex_col()
            .gap(px(design::SPACE_2))
            .key_context("HarborAttachmentUpload")
            .when_some(self.attachment_picker.upload_focus.as_ref(), |el, focus| {
                el.track_focus(focus)
            })
            .on_action(cx.listener(move |this, _: &SubmitAttachmentUpload, _, cx| {
                this.submit_attachment_upload(generation, cx)
            }))
            .on_action(cx.listener(|this, _: &CancelAttachmentUpload, window, cx| {
                this.cancel_attachment_upload(window, cx)
            }))
            .when_some(file, |el, file| {
                el.child(
                    div()
                        .text_size(px(design::FONT_BODY))
                        .child(format!("{} · {} bytes", file.name, file.bytes)),
                )
            })
            .when(busy, |el| {
                el.child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(design::SPACE_2))
                        .child(gpui_component::spinner::Spinner::new())
                        .child(trf!("Uploading… {percent}%")),
                )
                .child(gpui_component::progress::Progress::new().value(f32::from(percent)))
            })
            .when_some(reason, |el, reason| {
                el.child(
                    div()
                        .text_size(px(design::FONT_CAPTION))
                        .text_color(rgb(MUTED))
                        .child(tr_message(&reason)),
                )
            })
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .gap(px(design::SPACE_2))
                    .when(!busy, |el| {
                        el.child(
                            action(
                                "choose-attachment-upload",
                                if picking {
                                    tr("Choosing file…")
                                } else if file.is_some() {
                                    tr("Choose another file")
                                } else {
                                    tr("Upload file")
                                },
                            )
                            .icon("icons/row-menu-attach.svg")
                            .tooltip(tr("Select a file to upload immediately · up to 500 MiB"))
                            .disabled(blocked)
                            .on_click(cx.listener(
                                move |this, _, window, cx| {
                                    this.choose_attachment_upload(&select_id, window, cx)
                                },
                            )),
                        )
                    })
                    .when(!busy && !picking && file.is_none(), |el| {
                        el.child(
                            div()
                                .text_size(px(design::FONT_CAPTION))
                                .text_color(rgb(MUTED))
                                .child(tr("Up to 500 MiB")),
                        )
                    })
                    .when(!busy && file.is_some(), |el| {
                        el.child(
                            action("submit-attachment-upload", tr("Retry upload"))
                                .disabled(blocked || self.upload_reason(id).is_some())
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.submit_attachment_upload(generation, cx)
                                })),
                        )
                    })
                    .when(busy || picking || file.is_some(), |el| {
                        el.child(
                            action("cancel-attachment-upload", tr("Cancel"))
                                .disabled(
                                    busy && self
                                        .job
                                        .as_ref()
                                        .and_then(|job| job.transfer.as_ref())
                                        .is_some_and(|control| control.is_committed()),
                                )
                                .on_click(cx.listener(|this, _, window, cx| {
                                    this.cancel_attachment_upload(window, cx)
                                })),
                        )
                    }),
            )
            .into_any_element()
    }

    fn choose_attachment_upload(&mut self, id: &str, window: &mut Window, cx: &mut Context<Self>) {
        if self.job.is_some()
            || self.editor.is_some()
            || self.ssh_dialog_open
            || self.transfer_picker.is_some()
            || self.delete_confirmation.is_some()
            || self.attachment_picker.task.is_some()
            || self.attachment_target() != Some(id)
        {
            return;
        }
        if let Err(error) = self
            .backend
            .as_ref()
            .context("Unlock the vault first")
            .and_then(|backend| backend.attachment_upload_access(id))
        {
            self.error = format!("{error:#}");
            cx.notify();
            return;
        }
        let receiver = cx.prompt_for_paths(gpui::PathPromptOptions {
            files: true,
            directories: false,
            multiple: false,
            prompt: Some(tr("Choose attachment").into()),
        });
        self.await_attachment_upload(
            id.to_owned(),
            async move { receiver.await.context("File picker closed unexpectedly")? },
            window,
            cx,
        );
    }

    fn await_attachment_upload(
        &mut self,
        id: String,
        selection: impl std::future::Future<Output = Result<Option<Vec<PathBuf>>>> + 'static,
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
        self.clear_attachment_picker();
        let generation = self.attachment_picker.generation;
        let executor = cx.background_executor().clone();
        self.error.clear();
        self.status = "Choose a file to attach.".into();
        self.attachment_picker.task = Some(cx.spawn_in(window, async move |weak, cx| {
            let result = match selection.await {
                Ok(Some(paths)) => executor
                    .spawn(async move { selected_file(paths) })
                    .await
                    .map(Some),
                Ok(None) => Ok(None),
                Err(error) => Err(error),
            };
            if let Err(error) = weak.update_in(cx, move |this, window, cx| {
                if this.attachment_picker.generation != generation {
                    return;
                }
                this.attachment_picker.task = None;
                if !this.opened
                    || this.page != "Vault"
                    || this.attachment_target() != Some(&id)
                    || this.job.is_some()
                    || this.editor.is_some()
                    || this.ssh_dialog_open
                    || this.delete_confirmation.is_some()
                    || this.transfer_picker.is_some()
                    || (window.has_active_dialog(cx) && this.row_menu.attachments.is_none())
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
                    Ok(Some((path, name, bytes))) => {
                        this.attachment_picker.upload = Some(Selection {
                            account,
                            id: id.clone(),
                            path,
                            name,
                            bytes,
                        });
                        let focus = cx.focus_handle();
                        focus.focus(window);
                        this.attachment_picker.upload_focus = Some(focus);
                        this.status.clear();
                        if let Some(reason) = this.upload_reason(&id) {
                            this.error = reason;
                        } else {
                            this.submit_attachment_upload(generation, cx);
                        }
                    }
                    Ok(None) => this.status = "Attachment upload selection cancelled.".into(),
                    Err(error) => this.error = format!("{error:#}"),
                }
                this.notify_folder_dialog(cx);
                cx.notify();
            }) {
                eprintln!("Attachment upload selection discarded: {error}");
            }
        }));
        self.notify_folder_dialog(cx);
        cx.notify();
    }

    fn submit_attachment_upload(&mut self, generation: u64, cx: &mut Context<Self>) {
        if self.attachment_picker.generation != generation
            || self.job.is_some()
            || self.editor.is_some()
            || self.ssh_dialog_open
            || self.delete_confirmation.is_some()
            || self.transfer_picker.is_some()
            || self.attachment_picker.task.is_some()
        {
            return;
        }
        let Some(file) = self.attachment_picker.upload.clone() else {
            return;
        };
        if !self.opened || self.page != "Vault" || self.attachment_target() != Some(&file.id) {
            return;
        }
        if let Some(reason) = self.upload_reason(&file.id) {
            self.error = reason;
            cx.notify();
            return;
        }
        let id = file.id.clone();
        let path = file.path.clone();
        let focus = self.attachment_picker.upload_focus.clone();
        let control = std::sync::Arc::new(vault_transfer::TransferControl::default());
        let worker = control.clone();
        self.start_job_result(
            JobKind::UploadAttachment,
            Some(control),
            move |backend| {
                backend
                    .upload_attachment(&id, &path, &worker)
                    .map(|()| None)
            },
            cx,
        );
        self.attachment_picker.upload = Some(file);
        self.attachment_picker.upload_focus = focus;
    }

    fn cancel_attachment_upload(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(job) = &self.job {
            if !matches!(job.kind, JobKind::UploadAttachment) {
                return;
            }
            if !job
                .transfer
                .as_ref()
                .is_some_and(|control| control.cancel())
            {
                self.error = "Wait for the attachment upload to finish.".into();
                cx.notify();
                return;
            }
        }
        self.clear_attachment_picker();
        self.error.clear();
        self.status = "Attachment upload cancelled.".into();
        self.details_focus.focus(window);
        cx.notify();
    }
}
