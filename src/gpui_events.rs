//! Client action event routing; clipboard and visibility controllers keep their own guards.
use super::*;
use server::CipherEventKind;

impl VaultUi {
    fn record_cipher_action(&mut self, event: Option<CipherEventKind>, id: &str) {
        let Some(event) = event else { return };
        if !self.opened || self.job.is_some() {
            return;
        }
        let result = self
            .backend
            .as_mut()
            .context("Vault is unavailable")
            .and_then(|backend| backend.collect_cipher_event(event, id));
        if let Err(error) = result {
            self.error =
                format!("Action completed, but its event could not be recorded: {error:#}");
        }
    }
    pub(super) fn record_selected_event(&mut self, event: Option<CipherEventKind>) {
        if let Some(id) = self.selected.clone() {
            self.record_cipher_action(event, &id);
        }
    }
    pub(super) fn record_field_copy(&mut self, field: &str) {
        let event = self
            .data
            .items
            .iter()
            .find(|item| self.selected.as_deref() == Some(item.id.as_str()))
            .and_then(|item| CipherEventKind::copied(item.kind, field));
        self.record_selected_event(event);
    }
    pub(super) fn record_field_reveal(&mut self, field: &str) {
        let event = self
            .data
            .items
            .iter()
            .find(|item| self.selected.as_deref() == Some(item.id.as_str()))
            .and_then(|item| CipherEventKind::revealed(item.kind, field));
        self.record_selected_event(event);
    }
    pub(super) fn record_editor_event(&mut self, event: Option<CipherEventKind>) {
        let id = self.editor.as_ref().and_then(|editor| {
            (editor.clone_source.is_none()
                && self
                    .data
                    .items
                    .iter()
                    .any(|item| item.id == editor.original.id))
            .then(|| editor.original.id.clone())
        });
        if let Some(id) = id {
            self.record_cipher_action(event, &id);
        }
    }
    pub(super) fn record_editor_field_reveal(&mut self, field: &str) {
        let event = self.editor.as_ref().and_then(|editor| {
            matches!(editor.original.kind, Kind::Login | Kind::Card)
                .then(|| CipherEventKind::revealed(editor.original.kind, field))
                .flatten()
        });
        self.record_editor_event(event);
    }
}
