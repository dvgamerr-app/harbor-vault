//! Filling the authenticator key of a login draft from a picture of a QR code.
use super::*;
use harbor_vault::locale::tr;
use harbor_vault::qr_code;

impl VaultUi {
    fn authenticator_editable(&self) -> bool {
        self.editor.as_ref().is_some_and(|editor| {
            editor.original.kind == Kind::Login
                && self.editor_secret_allowed(editor, EditorSecret::Totp)
        })
    }

    pub(super) fn qr_code_actions(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let allowed = self.authenticator_editable();
        div()
            .flex()
            .flex_wrap()
            .gap(px(design::SPACE_2))
            .child(
                action("paste-qr-code", tr("Paste QR code picture"))
                    .disabled(!allowed)
                    .on_click(cx.listener(|this, _, window, cx| this.paste_qr_code(window, cx))),
            )
            .child(
                action("choose-qr-code", tr("Choose QR code file"))
                    .disabled(!allowed)
                    .on_click(cx.listener(|this, _, window, cx| this.choose_qr_code(window, cx))),
            )
    }

    fn paste_qr_code(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        // Even without a picture, this replaces one that is still being read.
        self.qr_code_request += 1;
        let picture = cx.read_from_clipboard().and_then(|item| {
            item.into_entries().find_map(|entry| match entry {
                gpui::ClipboardEntry::Image(image) => Some(Zeroizing::new(image.bytes)),
                gpui::ClipboardEntry::String(_) => None,
            })
        });
        let Some(picture) = picture else {
            self.error =
                "The clipboard has no picture. Take a screenshot of the QR code first.".into();
            cx.notify();
            return;
        };
        self.read_qr_code(
            async move { Ok(Some(picture)) },
            |picture| qr_code::authenticator_key(&picture),
            window,
            cx,
        );
    }

    fn choose_qr_code(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let picker = cx.prompt_for_paths(gpui::PathPromptOptions {
            files: true,
            directories: false,
            multiple: false,
            prompt: Some(tr("Choose QR code file").into()),
        });
        self.read_qr_code(
            async move {
                let paths = picker.await.context("File picker closed unexpectedly")??;
                Ok(paths.and_then(|paths| paths.into_iter().next()))
            },
            |path| qr_code::authenticator_key_from_file(&path),
            window,
            cx,
        );
    }

    /// Reading a large picture takes a while, so it stays off the UI thread.
    fn read_qr_code<T: Send + 'static>(
        &mut self,
        source: impl std::future::Future<Output = Result<Option<T>>> + 'static,
        read: impl FnOnce(T) -> Result<Zeroizing<String>> + Send + 'static,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !self.authenticator_editable() {
            return;
        }
        // Identifies this draft, so a result for a closed or replaced one is dropped.
        let Some(target) = self
            .editor
            .as_ref()
            .and_then(|editor| EditorSecret::Totp.state(editor))
            .cloned()
        else {
            return;
        };
        self.error.clear();
        let executor = cx.background_executor().clone();
        cx.spawn_in(window, async move |weak, cx| {
            let source = match source.await {
                Ok(Some(picture)) => Ok(picture),
                Ok(None) => return,
                Err(error) => Err(error),
            };
            // Only the picture chosen last counts, and only while the key is left as it is.
            let Ok((request, before)) = weak.update(cx, |this, cx| {
                this.qr_code_request += 1;
                let before = Zeroizing::new(target.read(cx).value().to_string());
                (this.qr_code_request, before)
            }) else {
                return;
            };
            let result = match source {
                Ok(picture) => executor.spawn(async move { read(picture) }).await,
                Err(error) => Err(error),
            };
            // The window may have closed meanwhile; then nobody needs the answer.
            let _ = weak.update_in(cx, |this, window, cx| {
                let current = this
                    .editor
                    .as_ref()
                    .and_then(|editor| EditorSecret::Totp.state(editor))
                    == Some(&target);
                if !current
                    || !this.authenticator_editable()
                    || this.qr_code_request != request
                    || target.read(cx).value().as_ref() != before.as_str()
                {
                    return;
                }
                match result {
                    Ok(key) => {
                        target.update(cx, |state, cx| state.set_value(key.to_string(), window, cx));
                        this.error.clear();
                        this.status = "Authenticator key read from the QR code.".into();
                    }
                    Err(error) => this.error = format!("Cannot read the QR code: {error:#}"),
                }
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }
}
