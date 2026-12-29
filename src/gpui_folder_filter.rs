//! Folder filter rendering and source tree keyboard/focus behavior.
use super::*;
use harbor_vault::folders::FolderFilterRow;
use harbor_vault::locale::tr;
use harbor_vault::trf;
use std::collections::HashMap;

#[derive(Clone)]
struct FolderCursor {
    id: Option<String>,
    index: usize,
}

pub(super) struct FolderKeyboard {
    active: Option<FolderCursor>,
    focus: HashMap<Option<String>, gpui::FocusHandle>,
    scroll: gpui::ScrollHandle,
    positions: HashMap<Option<String>, usize>,
    subscriptions: Vec<Subscription>,
}
impl Default for FolderKeyboard {
    fn default() -> Self {
        Self {
            active: None,
            focus: HashMap::new(),
            scroll: gpui::ScrollHandle::new(),
            positions: HashMap::new(),
            subscriptions: Vec::new(),
        }
    }
}
impl FolderKeyboard {
    fn active_index(&self, rows: &[FolderFilterRow]) -> Option<usize> {
        self.active
            .as_ref()
            .and_then(|active| {
                rows.iter()
                    .position(|row| row.id == active.id)
                    .or_else(|| (active.index < rows.len()).then_some(active.index))
            })
            .or_else(|| (!rows.is_empty()).then_some(0))
    }
    fn handle(
        &mut self,
        id: &Option<String>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> gpui::FocusHandle {
        if let Some(focus) = self.focus.get(id) {
            return focus.clone();
        }
        let focus = cx.focus_handle();
        let key = id.clone();
        self.subscriptions
            .push(cx.on_focus(&focus, window, move |state, _, cx| {
                if let Some(index) = state.positions.get(&key) {
                    state.active = Some(FolderCursor {
                        id: key.clone(),
                        index: *index,
                    });
                    cx.notify();
                }
            }));
        self.focus.insert(id.clone(), focus.clone());
        focus
    }
}

impl VaultUi {
    fn folder_filter_rows(&self, cx: &App) -> Result<Vec<FolderFilterRow>> {
        let candidates = self
            .search_rows(false)?
            .into_iter()
            .map(|index| &self.data.items[index])
            .collect::<Vec<_>>();
        let mut rows = self.folders.filter_rows(
            &self.expanded_folder_options,
            &self.selected_folders,
            &candidates,
            &self.folder_option_search.read(cx).value(),
        );
        for selected in &self.selected_folders {
            if !self
                .folders
                .options
                .iter()
                .any(|option| &option.id == selected && !option.name.is_empty())
            {
                rows.push(FolderFilterRow {
                    id: selected.clone(),
                    label: tr("Unavailable folder").into(),
                    depth: 0,
                    expandable: false,
                    expanded: false,
                    selection: FolderSelection::On,
                    item_count: candidates
                        .iter()
                        .filter(|item| {
                            self.folders
                                .matches(&item.id, std::slice::from_ref(selected))
                        })
                        .count(),
                });
            }
        }
        Ok(rows)
    }
    fn folder_keyboard_ready(&self, window: &mut Window, cx: &mut App) -> bool {
        self.opened
            && self.folders_open
            && self.job.is_none()
            && self.editor.is_none()
            && !self.ssh_dialog_open
            && !window.has_active_dialog(cx)
    }
    fn focus_folder_option(
        &mut self,
        id: &Option<String>,
        fallback: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let rows = match self.folder_filter_rows(cx) {
            Ok(rows) => rows,
            Err(error) => {
                self.error = format!("Search failed: {error:#}");
                cx.notify();
                return;
            }
        };
        let index = rows
            .iter()
            .position(|row| &row.id == id)
            .unwrap_or(if fallback < rows.len() { fallback } else { 0 });
        let Some(row) = rows.get(index) else {
            self.folder_option_search
                .update(cx, |state, cx| state.focus(window, cx));
            return;
        };
        let focus = self.folder_keyboard.update(cx, |state, cx| {
            state.active = Some(FolderCursor {
                id: row.id.clone(),
                index,
            });
            state.positions = rows
                .iter()
                .enumerate()
                .map(|(index, row)| (row.id.clone(), index))
                .collect();
            state.scroll.scroll_to_item(index);
            state.handle(&row.id, window, cx)
        });
        focus.focus(window);
        cx.notify();
    }
    fn select_folder_option(
        &mut self,
        id: &Option<String>,
        index: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !self.folder_keyboard_ready(window, cx) || !self.navigate(cx) {
            return;
        }
        self.folders
            .toggle_filter(id.as_deref(), &mut self.selected_folders);
        self.folders_open = true;
        self.reconcile_selection(cx);
        self.focus_folder_option(id, index, window, cx);
        cx.notify();
    }
    fn expand_folder_option(
        &mut self,
        id: &Option<String>,
        index: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !self.folder_keyboard_ready(window, cx) {
            return;
        }
        if let Some(id) = id
            && !self.expanded_folder_options.remove(id)
        {
            self.expanded_folder_options.insert(id.clone());
        }
        self.focus_folder_option(id, index, window, cx);
        cx.notify();
    }
    fn clear_folder_selection(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.folder_keyboard_ready(window, cx) || !self.navigate(cx) {
            return;
        }
        self.selected_folders.clear();
        self.folders_open = true;
        self.reconcile_selection(cx);
        let active = self.folder_keyboard.read(cx).active.clone();
        self.focus_folder_option(
            &active.as_ref().and_then(|row| row.id.clone()),
            active.map_or(0, |row| row.index),
            window,
            cx,
        );
        cx.notify();
    }
    fn folder_tree_key(
        &mut self,
        id: &Option<String>,
        key: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        if !matches!(
            key,
            "up" | "down" | "home" | "end" | "left" | "right" | "enter" | "space" | "*"
        ) || !self.folder_keyboard_ready(window, cx)
        {
            return false;
        }
        let rows = match self.folder_filter_rows(cx) {
            Ok(rows) => rows,
            Err(error) => {
                self.error = format!("Search failed: {error:#}");
                cx.notify();
                return true;
            }
        };
        let Some(index) = rows
            .iter()
            .position(|row| &row.id == id)
            .or_else(|| self.folder_keyboard.read(cx).active_index(&rows))
        else {
            return true;
        };
        let mut parents = vec![None; rows.len()];
        let mut ancestors: Vec<usize> = Vec::new();
        for (at, row) in rows.iter().enumerate() {
            while ancestors
                .last()
                .is_some_and(|parent| rows[*parent].depth >= row.depth)
            {
                ancestors.pop();
            }
            parents[at] = ancestors.last().copied();
            ancestors.push(at);
        }
        let mut next = index;
        let row = &rows[index];
        match key {
            "up" => next = index.saturating_sub(1),
            "down" => next = (index + 1).min(rows.len() - 1),
            "home" => next = 0,
            "end" => next = rows.len() - 1,
            "right" => {
                if row.expandable && !row.expanded {
                    if let Some(id) = &row.id {
                        self.expanded_folder_options.insert(id.clone());
                    }
                } else if rows
                    .get(index + 1)
                    .is_some_and(|child| child.depth == row.depth + 1)
                {
                    next = index + 1;
                }
            }
            "left" => {
                if row.expandable && row.expanded {
                    if let Some(id) = &row.id
                        && !self.expanded_folder_options.remove(id)
                    {
                        self.expanded_folder_options.insert(id.clone());
                    }
                } else if let Some(parent) = parents[index] {
                    next = parent;
                }
            }
            "enter" | "space" => {
                self.select_folder_option(&row.id, index, window, cx);
                return true;
            }
            "*" => {
                let siblings = parents[index];
                for (at, sibling) in rows.iter().enumerate() {
                    if parents[at] == siblings
                        && sibling.expandable
                        && !sibling.expanded
                        && let Some(id) = &sibling.id
                    {
                        self.expanded_folder_options.insert(id.clone());
                    }
                }
            }
            _ => {}
        }
        self.focus_folder_option(&rows[next].id, next, window, cx);
        true
    }
}

impl VaultUi {
    fn set_folder_filter_open(&mut self, open: bool, window: &mut Window, cx: &mut Context<Self>) {
        let opening = open && !self.folders_open;
        self.folders_open = open && self.opened && self.job.is_none() && self.editor.is_none();
        if opening || !self.folders_open {
            self.folder_keyboard
                .update(cx, |state, _| *state = FolderKeyboard::default());
            self.folder_option_search
                .update(cx, |state, cx| state.set_value("", window, cx));
        }
        if self.folders_open {
            self.folder_option_search
                .update(cx, |state, cx| state.focus(window, cx));
        } else if self.opened {
            self.search.update(cx, |state, cx| state.focus(window, cx));
        }
        cx.notify();
    }
    pub(super) fn folder_filter(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let view = cx.entity().downgrade();
        let label = if self.selected_folders.is_empty() {
            tr("Filter by folder").to_owned()
        } else {
            trf!(
                "Filter by folder ({} selected)",
                self.selected_folders.len()
            )
        };
        Popover::new("folder-filter")
            .open(self.folders_open)
            .on_open_change(
                cx.listener(|this, open, window, cx| {
                    this.set_folder_filter_open(*open, window, cx)
                }),
            )
            .trigger(
                toolbar_icon("my-folders", "icons/folder.svg", label)
                    .when(!self.selected_folders.is_empty(), |button| {
                        button.tint(design::BRAND).bg(rgb(design::BRAND_SOFT))
                    })
                    .disabled(self.job.is_some() || self.editor.is_some()),
            )
            .content(move |_, window, cx| {
                let Some(view) = view.upgrade() else {
                    return div().into_any_element();
                };

                let (options, selected, disabled, search, keyboard) = {
                    let this = view.read(cx);
                    if !this.opened {
                        return div().into_any_element();
                    }
                    let rows = match this.folder_filter_rows(cx) {
                        Ok(rows) => rows,
                        Err(error) => {
                            return div()
                                .p(px(design::SPACE_4))
                                .text_color(rgb(0xa13333))
                                .child(trf!("Search failed: {error:#}"))
                                .into_any_element();
                        }
                    };
                    (
                        rows,
                        this.selected_folders.clone(),
                        this.job.is_some() || this.editor.is_some(),
                        this.folder_option_search.clone(),
                        this.folder_keyboard.clone(),
                    )
                };
                let (active_index, focuses, scroll) = keyboard.update(cx, |state, cx| {
                    state.positions = options
                        .iter()
                        .enumerate()
                        .map(|(index, row)| (row.id.clone(), index))
                        .collect();
                    (
                        state.active_index(&options),
                        options
                            .iter()
                            .map(|row| state.handle(&row.id, window, cx))
                            .collect::<Vec<_>>(),
                        state.scroll.clone(),
                    )
                });
                let clear_view = view.clone();
                div()
                    .w(px(360.))
                    .flex()
                    .flex_col()
                    .gap(px(design::SPACE_2))
                    .p(px(design::SPACE_2))
                    .child(search_input(&search).disabled(disabled))
                    .child(
                        div()
                            .font_weight(gpui::FontWeight::SEMIBOLD)
                            .child(tr("My folders")),
                    )
                    .child(
                        div()
                            .id("folder-options")
                            .track_scroll(&scroll)
                            .max_h(px(320.))
                            .overflow_y_scroll()
                            .overflow_x_scroll()
                            .flex()
                            .flex_col()
                            .gap(px(design::SPACE_1))
                            .when(options.is_empty(), |el| {
                                el.child(div().p(px(design::SPACE_4)).child(tr("No results found")))
                            })
                            .children(options.into_iter().enumerate().map(|(index, option)| {
                                let row_view = view.clone();
                                let key_view = view.clone();
                                let key_id = option.id.clone();
                                let focus = focuses[index].clone();
                                let expand_view = view.clone();
                                let expand_id = option.id.clone();
                                let key = format!("{:?}", option.id);
                                let active = option.selection != FolderSelection::Off;
                                let (mark, state) = match option.selection {
                                    FolderSelection::Off => ("", tr("not selected")),
                                    FolderSelection::On => ("✓", "selected"),
                                    FolderSelection::Mixed => ("−", tr("partially selected")),
                                };
                                let expandable = option.expandable;
                                div()
                                    .id(SharedString::from(format!("folder-row-{key}")))
                                    .track_focus(
                                        &focus
                                            .clone()
                                            .tab_stop(!disabled && active_index == Some(index)),
                                    )
                                    .border_1()
                                    .border_color(gpui::transparent_black())
                                    .when(focus.is_focused(window), |row| {
                                        row.border_color(rgb(design::BRAND)).bg(rgb(0xeef6ff))
                                    })
                                    .on_key_down(move |event, window, cx| {
                                        if key_view.update(cx, |this, cx| {
                                            this.folder_tree_key(
                                                &key_id,
                                                &event.keystroke.key,
                                                window,
                                                cx,
                                            )
                                        }) {
                                            cx.stop_propagation();
                                        }
                                    })
                                    .flex()
                                    .items_center()
                                    .gap(px(design::SPACE_1))
                                    .pl(px(option.depth as f32 * 16.))
                                    .child(if expandable {
                                        icon_button(
                                            format!("folder-expand-{key}"),
                                            if option.expanded {
                                                "icons/chevron-down.svg"
                                            } else {
                                                "icons/chevron-right.svg"
                                            },
                                            format!(
                                                "{} {}",
                                                if option.expanded {
                                                    tr("Collapse")
                                                } else {
                                                    tr("Expand")
                                                },
                                                option.label
                                            ),
                                        )
                                        .tab_stop(false)
                                        .disabled(disabled)
                                        .on_click(move |_, window, cx| {
                                            expand_view.update(cx, |this, cx| {
                                                this.expand_folder_option(
                                                    &expand_id, index, window, cx,
                                                )
                                            });
                                        })
                                        .into_any_element()
                                    } else {
                                        div()
                                            .w(px(design::ROW_CONTROL_HEIGHT))
                                            .flex_none()
                                            .into_any_element()
                                    })
                                    .child(
                                        AppButton::new(
                                            SharedString::from(format!("folder-choice-{key}")),
                                            Look::Plain,
                                        )
                                        .tab_stop(false)
                                        .child(
                                            div()
                                                .w(px((280. - option.depth as f32 * 16.).max(180.)))
                                                .min_w_0()
                                                .flex()
                                                .items_center()
                                                .gap(px(design::SPACE_2))
                                                .child(
                                                    div()
                                                        .size(px(16.))
                                                        .flex_none()
                                                        .rounded(px(3.))
                                                        .border_1()
                                                        .border_color(rgb(if active {
                                                            design::BRAND
                                                        } else {
                                                            MUTED
                                                        }))
                                                        .bg(if active {
                                                            fill(design::BRAND)
                                                        } else {
                                                            surface()
                                                        })
                                                        .text_color(rgb(0xffffff))
                                                        .flex()
                                                        .items_center()
                                                        .justify_center()
                                                        .text_size(px(design::FONT_CAPTION))
                                                        .child(mark),
                                                )
                                                .child(
                                                    div()
                                                        .flex_1()
                                                        .min_w_0()
                                                        .truncate()
                                                        .child(option.label.clone()),
                                                )
                                                .child(
                                                    div()
                                                        .text_size(px(design::FONT_BODY))
                                                        .text_color(rgb(MUTED))
                                                        .child(option.item_count.to_string()),
                                                ),
                                        )
                                        .tooltip(format!("{} ({state})", option.label))
                                        .disabled(disabled)
                                        .h(px(36.))
                                        .flex_1()
                                        .min_w(px(220.))
                                        .justify_start()
                                        .on_click(
                                            move |_, window, cx| {
                                                row_view.update(cx, |this, cx| {
                                                    this.select_folder_option(
                                                        &option.id, index, window, cx,
                                                    )
                                                });
                                            },
                                        ),
                                    )
                            })),
                    )
                    .when(!selected.is_empty(), |view| {
                        view.child(
                            text_link("clear-folders", tr("Clear selection"))
                                .disabled(disabled || selected.is_empty())
                                .on_click(move |_, window, cx| {
                                    clear_view.update(cx, |this, cx| {
                                        this.clear_folder_selection(window, cx)
                                    });
                                }),
                        )
                    })
                    .into_any_element()
            })
    }
}
