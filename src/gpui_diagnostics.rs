//! Saving a diagnostic report from the About page.
use super::*;
use harbor_vault::locale::tr;

impl VaultUi {
    pub(super) fn diagnostics_section(&self, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .flex()
            .flex_col()
            .items_start()
            .gap(px(design::SPACE_3))
            .child(
                div()
                    .text_size(px(design::FONT_SECTION))
                    .font_weight(gpui::FontWeight::SEMIBOLD)
                    .child(tr("Troubleshooting")),
            )
            .child(div().text_color(rgb(MUTED)).child(tr(
                "The report lists what the app did since it started and the errors it showed. Email addresses, server addresses and quoted names are left out. Read it before you share it.",
            )))
            .child(
                action("diagnostic-report", tr("Download diagnostic report"))
                    .on_click(cx.listener(|this, _, window, cx| this.save_diagnostics(window, cx))),
            )
    }

    fn save_diagnostics(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let directory = self
            .path
            .parent()
            .unwrap_or_else(|| std::path::Path::new("."));
        let picker = cx.prompt_for_new_path(directory, Some(&diagnostics::file_name()));
        cx.spawn_in(window, async move |weak, cx| {
            let result = match picker.await.context("File picker closed unexpectedly") {
                Ok(Ok(Some(path))) => diagnostics::save(&path),
                Ok(Ok(None)) => return,
                Ok(Err(error)) | Err(error) => Err(error),
            };
            // The window may have closed meanwhile; then nobody needs the answer.
            let _ = weak.update(cx, |this, cx| {
                match result {
                    Ok(()) => {
                        this.error.clear();
                        this.status = "Diagnostic report saved.".into();
                    }
                    Err(error) => this.error = format!("{error:#}"),
                }
                cx.notify();
            });
        })
        .detach();
    }
}
