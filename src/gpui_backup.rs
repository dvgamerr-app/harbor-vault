//! Where the daily copies of the local vault go, on the Security settings.
use super::*;
use harbor_vault::local_backup;
use harbor_vault::locale::{tr, tr_message};

impl VaultUi {
    pub(super) fn backup_settings(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let folder = local_backup::folder(&self.path);
        let shown = match &folder {
            Ok(folder) => folder.display().to_string(),
            Err(error) => tr_message(&format!("{error:#}")),
        };
        div()
            .flex()
            .flex_col()
            .gap(px(design::SPACE_3))
            .child(
                div()
                    .text_size(px(design::FONT_SECTION))
                    .font_weight(gpui::FontWeight::SEMIBOLD)
                    .child(tr("Automatic backup")),
            )
            .child(detail(tr("BACKUP FOLDER"), shown))
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .gap(px(design::SPACE_2))
                    .child(
                        action("change-backup-folder", tr("Change folder"))
                            .disabled(self.job.is_some())
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.choose_backup_folder(window, cx)
                            })),
                    )
                    .children(folder.ok().map(|folder| {
                        action("open-backup-folder", tr("Open folder"))
                            .on_click(move |_, _, cx| cx.open_with_system(&folder))
                    })),
            )
            .child(
                div()
                    .text_color(rgb(MUTED))
                    .child(tr("The encrypted vault is copied each time it is opened or changed. One copy per day is kept, for the last 14 days with a copy. A copy opens with the master password it was made with. Choose a folder on another drive to be safe when this one fails.")),
            )
    }

    fn choose_backup_folder(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let picker = cx.prompt_for_paths(gpui::PathPromptOptions {
            files: false,
            directories: true,
            multiple: false,
            prompt: Some(tr("Choose backup folder").into()),
        });
        cx.spawn_in(window, async move |weak, cx| {
            let result = match picker.await.context("File picker closed unexpectedly") {
                Ok(Ok(Some(paths))) => paths.into_iter().next().context("No folder was chosen"),
                Ok(Ok(None)) => return,
                Ok(Err(error)) | Err(error) => Err(error),
            };
            // The window may have closed meanwhile; then nobody needs the answer.
            let _ = weak.update(cx, |this, cx| {
                let result = result.and_then(|folder| {
                    this.backend
                        .as_mut()
                        .context("The vault is busy. Try again.")?
                        .set_backup_folder(folder)
                });
                match result {
                    Ok(()) => {
                        this.error.clear();
                        this.refresh_backup_notice();
                        if this.backup_notice.is_empty() {
                            this.status = "Backup saved in the new folder.".into();
                        }
                    }
                    Err(error) => this.error = format!("{error:#}"),
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub(super) fn refresh_backup_notice(&mut self) {
        self.backup_notice = self
            .backend
            .as_ref()
            .and_then(DesktopVault::backup_error)
            .unwrap_or_default()
            .to_owned();
    }
}
