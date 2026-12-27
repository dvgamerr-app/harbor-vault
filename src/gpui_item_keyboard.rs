//! Keyboard actions operate on the same filtered rows and permissions as the table.
use super::*;

pub(super) enum ItemMove {
    Previous,
    Next,
    First,
    Last,
}

impl VaultUi {
    fn item_keyboard_rows(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<Vec<usize>> {
        if !self.opened
            || self.page != "Vault"
            || self.editor.is_some()
            || self.ssh_dialog_open
            || window.has_active_dialog(cx)
            || !self.navigate(cx)
        {
            return None;
        }
        match self.search_rows(true) {
            Ok(rows) => Some(rows),
            Err(error) => {
                self.item_cursor = None;
                self.error = format!("Search failed: {error:#}");
                cx.notify();
                None
            }
        }
    }

    fn item_cursor_index(&self, rows: &[usize]) -> Option<usize> {
        [&self.item_cursor, &self.selected]
            .into_iter()
            .filter_map(|id| id.as_deref())
            .find_map(|id| {
                rows.iter()
                    .position(|index| self.data.items[*index].id == id)
            })
    }

    pub(super) fn move_item_cursor(
        &mut self,
        movement: ItemMove,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(rows) = self.item_keyboard_rows(window, cx) else {
            return;
        };
        if rows.is_empty() {
            self.item_cursor = None;
            cx.notify();
            return;
        }
        let current = self.item_cursor_index(&rows);
        let last = rows.len() - 1;
        let index = match movement {
            ItemMove::Previous => current.map_or(last, |index| index.saturating_sub(1)),
            ItemMove::Next => current.map_or(0, |index| index.saturating_add(1).min(last)),
            ItemMove::First => 0,
            ItemMove::Last => last,
        };
        self.item_cursor = Some(self.data.items[rows[index]].id.clone());
        self.item_scroll
            .scroll_to_item(index, gpui::ScrollStrategy::Top);
        self.item_list_focus.focus(window);
        cx.notify();
    }

    pub(super) fn open_item_cursor(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(rows) = self.item_keyboard_rows(window, cx) else {
            return;
        };
        let index = self.item_cursor_index(&rows).unwrap_or(0);
        let Some(item) = rows
            .get(index)
            .and_then(|index| self.data.items.get(*index))
        else {
            return;
        };
        self.select_item(Some(item.id.clone()));
        self.details_focus.focus(window);
        cx.notify();
    }

    pub(super) fn toggle_item_cursor(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(rows) = self.item_keyboard_rows(window, cx) else {
            return;
        };
        let index = self.item_cursor_index(&rows).unwrap_or(0);
        let Some(item) = rows
            .get(index)
            .and_then(|index| self.data.items.get(*index))
        else {
            return;
        };
        let id = item.id.clone();
        self.item_cursor = Some(id.clone());
        // As with a click, unticking the last row stays in select mode.
        self.selecting = true;
        self.set_item_selection(&id, !self.selected_items.contains(&id), cx);
        cx.notify();
    }

    pub(super) fn set_item_selection(&mut self, id: &str, checked: bool, cx: &mut Context<Self>) {
        if !self.opened || self.job.is_some() || self.editor.is_some() {
            return;
        }
        if checked
            && (!self
                .backend
                .as_ref()
                .is_some_and(|backend| backend.can_select_batch_item(id))
                || (self.selected_items.len() >= server::MAX_BATCH_ITEMS
                    && !self.selected_items.iter().any(|selected| selected == id)))
        {
            return;
        }
        self.selected_items.retain(|selected| selected != id);
        if checked {
            self.selected_items.push(id.to_owned());
        }
        cx.notify();
    }
}
