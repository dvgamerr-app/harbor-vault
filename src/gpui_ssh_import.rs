//! SSH private key import into the item draft, with a passphrase prompt for encrypted keys.
use super::*;
use harbor_vault::locale::tr;
use harbor_vault::ssh_keys::{self, PassphraseError};

/// An encrypted key waiting for its passphrase; it lives and dies with the draft.
pub(super) struct SshImport {
    text: Zeroizing<String>,
    passphrase: Entity<InputState>,
    busy: bool,
}

impl VaultUi {
    pub(super) fn import_ssh_from_clipboard(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !self.ssh_editable() {
            return;
        }
        let text = (|| -> Result<Zeroizing<String>> {
            let text = Zeroizing::new(
                cx.read_from_clipboard()
                    .and_then(|item| item.text())
                    .context("Clipboard has no text")?,
            );
            anyhow::ensure!(text.len() <= 65536, "SSH key is too large");
            Ok(text)
        })();
        match text {
            Ok(text) => self.import_ssh_text(text, window, cx),
            Err(error) => {
                self.error = format!("SSH key import failed: {error:#}");
                cx.notify();
            }
        }
    }

    /// Imports the key, asking for a passphrase when it has one.
    pub(super) fn import_ssh_text(
        &mut self,
        text: Zeroizing<String>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !self.ssh_editable() {
            return;
        }
        let result = match ssh_keys::import(&text, None) {
            Ok(key) => {
                self.apply_ssh_import(&key, window, cx);
                Ok(())
            }
            Err(error)
                if error.downcast_ref::<PassphraseError>() == Some(&PassphraseError::Required) =>
            {
                let passphrase = input(window, cx, tr("Passphrase"), true);
                passphrase.update(cx, |state, cx| state.focus(window, cx));
                if let Some(editor) = &mut self.editor {
                    editor.ssh_import = Some(SshImport {
                        text,
                        passphrase,
                        busy: false,
                    });
                    self.error.clear();
                    self.status.clear();
                }
                Ok(())
            }
            Err(error) => Err(error),
        };
        if let Err(error) = result {
            self.error = format!("SSH key import failed: {error:#}");
        }
        cx.notify();
    }

    fn apply_ssh_import(&mut self, key: &str, window: &mut Window, cx: &mut Context<Self>) {
        let Some(editor) = &mut self.editor else {
            return;
        };
        editor.ssh_import = None;
        editor.revealed_fields.remove("ssh-private");
        editor.fields[2].update(cx, |state, cx| state.set_value(key.to_owned(), window, cx));
        self.error.clear();
        self.status = "SSH key imported into draft.".into();
    }

    /// Decrypting runs the key's password KDF, so it stays off the UI thread.
    fn unlock_ssh_import(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.ssh_editable() {
            return;
        }
        let Some(pending) = self
            .editor
            .as_mut()
            .and_then(|editor| editor.ssh_import.as_mut())
        else {
            return;
        };
        if pending.busy {
            return;
        }
        let passphrase = Zeroizing::new(pending.passphrase.read(cx).value().to_string());
        if passphrase.is_empty() {
            self.error = "Enter the key's passphrase.".into();
            cx.notify();
            return;
        }
        pending.busy = true;
        let text = pending.text.clone();
        // Identifies this prompt, so a result for a closed or replaced draft is dropped.
        let prompt = pending.passphrase.clone();
        prompt.update(cx, |state, cx| state.set_value("", window, cx));
        self.error.clear();
        let work = cx
            .background_executor()
            .spawn(async move { ssh_keys::import(&text, Some(&passphrase)) });
        cx.spawn_in(window, async move |weak, cx| {
            let result = work.await;
            if let Err(error) = weak.update_in(cx, move |this, window, cx| {
                let editable = this.ssh_editable();
                let Some(pending) = this
                    .editor
                    .as_mut()
                    .and_then(|editor| editor.ssh_import.as_mut())
                    .filter(|pending| pending.passphrase == prompt)
                else {
                    return;
                };
                pending.busy = false;
                match result {
                    Ok(key) if editable => this.apply_ssh_import(&key, window, cx),
                    Ok(_) => this.error = "SSH key was not imported. Try again.".into(),
                    Err(error) => {
                        this.error = format!("SSH key import failed: {error:#}");
                        prompt.update(cx, |state, cx| state.focus(window, cx));
                    }
                }
                cx.notify();
            }) {
                eprintln!("SSH key import result discarded: {error}");
            }
        })
        .detach();
        cx.notify();
    }

    pub(super) fn ssh_import_prompt(
        &self,
        pending: &SshImport,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let busy = pending.busy;
        div()
            .flex()
            .flex_col()
            .gap(px(design::SPACE_2))
            .child(field(tr("Key passphrase"), &pending.passphrase, busy))
            .child(
                div()
                    .flex()
                    .gap(px(design::SPACE_2))
                    .child(
                        action(
                            "unlock-ssh-import",
                            if busy {
                                tr("Working…")
                            } else {
                                tr("Unlock key")
                            },
                        )
                        .disabled(busy || !self.ssh_editable())
                        .on_click(
                            cx.listener(|this, _, window, cx| this.unlock_ssh_import(window, cx)),
                        ),
                    )
                    .child(
                        action("cancel-ssh-import", tr("Cancel import")).on_click(cx.listener(
                            |this, _, _, cx| {
                                if let Some(editor) = &mut this.editor {
                                    editor.ssh_import = None;
                                }
                                this.error.clear();
                                cx.notify();
                            },
                        )),
                    ),
            )
    }
}
