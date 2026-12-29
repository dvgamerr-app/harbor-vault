//! The vault page: navigation, item list and the open item side by side.
use super::*;
use harbor_vault::locale::tr;
use harbor_vault::row_actions::Action;
use harbor_vault::trf;

/// One row of the dark navigation, with its count at the right edge.
pub(super) fn nav_item(
    id: impl Into<SharedString>,
    icon: gpui_component::Icon,
    label: impl Into<SharedString>,
    count: Option<usize>,
    depth: usize,
    selected: bool,
    cx: &App,
) -> Button {
    let label = label.into();
    // The component library sizes a button by its content, so the row states its width.
    let width = design::SIDEBAR_WIDTH - 5. * design::SPACE_3 - 2.;
    Button::new(id.into())
        .custom(nav_style(cx))
        .w_full()
        .h(px(36.))
        .justify_start()
        .text_color(rgb(0xffffff))
        .tooltip(label.clone())
        .child(
            div()
                .w(px(width))
                .min_w_0()
                .flex()
                .items_center()
                .gap(px(design::SPACE_3))
                .text_color(rgb(0xffffff))
                .when(depth > 0, |el| el.pl(px(design::SPACE_4)))
                .child(icon.size(px(18.)))
                .child(div().flex_1().min_w_0().truncate().child(label))
                .when_some(count, |el, count| {
                    el.child(
                        div()
                            .flex_none()
                            .text_color(rgb(design::NAV_MUTED))
                            .child(count.to_string()),
                    )
                }),
        )
        .when(selected, |el| el.bg(fill(design::NAV_SELECTED)))
}

fn nav_heading(label: &'static str) -> gpui::Div {
    div()
        .px(px(design::SPACE_3))
        .pt(px(design::SPACE_4))
        .pb(px(design::SPACE_1))
        .text_size(px(design::FONT_CAPTION))
        .font_weight(gpui::FontWeight::SEMIBOLD)
        .text_color(rgb(design::NAV_MUTED))
        .whitespace_nowrap()
        .child(label)
}

fn chip(icon: &'static str, label: impl Into<SharedString>) -> gpui::Div {
    div()
        .max_w_full()
        .px(px(design::SPACE_2))
        .py(px(2.))
        .rounded_full()
        .bg(rgb(design::BRAND_SOFT))
        .flex()
        .items_center()
        .gap(px(design::SPACE_1))
        .text_size(px(design::FONT_CAPTION))
        .text_color(rgb(design::BODY))
        .child(
            gpui_component::Icon::default()
                .path(icon)
                .size(px(12.))
                .flex_none(),
        )
        .child(div().min_w_0().truncate().child(label.into()))
}

impl VaultUi {
    fn filter_row(
        &self,
        filter: Filter,
        label: &'static str,
        cx: &mut Context<Self>,
    ) -> Option<Button> {
        let count = self
            .data
            .items
            .iter()
            .filter(|item| {
                self.vault_directory.visible(&item.id)
                    && filter.matches_category(item)
                    && (matches!(filter, Filter::Trash | Filter::Archive)
                        || self.vault_directory.matches(&self.vault_scope, &item.id))
            })
            .count();
        if let Filter::Kind(kind) = filter
            // An empty type stays while it is open.
            && (!self.vault_directory.shows_type(kind) || count == 0 && self.filter != filter)
        {
            return None;
        }
        let selected = self.page == "Vault"
            && self.folder_in_view.is_none()
            && !(filter == Filter::All && self.showing_unfiled())
            && self.filter == filter;
        Some(
            nav_item(
                format!("nav-{label}"),
                nav_icon(label),
                tr(label),
                Some(count),
                0,
                selected,
                cx,
            )
            .on_click(cx.listener(move |this, _, window, cx| {
                if this.navigate(cx) {
                    this.page = "Vault";
                    this.filter = filter;
                    if matches!(filter, Filter::Trash | Filter::Archive) {
                        this.vault_scope = VaultScope::All;
                    }
                    if this.showing_unfiled() {
                        this.selected_folders.clear();
                    }
                    this.folder_in_view = None;
                    this.reset_folder_options(window, cx);
                    this.select_item(None);
                }
                cx.notify();
            })),
        )
    }

    fn showing_unfiled(&self) -> bool {
        self.selected_folders == [None]
    }

    fn folder_navigation(&self, cx: &mut Context<Self>) -> gpui::Div {
        let open = self.folder_in_view.as_deref();
        let trail = open.and_then(|id| self.folders.trail(id));
        let unfiled = self
            .data
            .items
            .iter()
            .filter(|item| {
                Filter::All.matches_category(item)
                    && self.vault_directory.visible(&item.id)
                    && self.folders.matches(&item.id, &[None])
            })
            .count();
        let rows = self
            .folders
            .rows(None, &self.data.items)
            .unwrap_or_default();
        div()
            .flex()
            .flex_col()
            .gap(px(design::SPACE_1))
            .child(
                nav_heading(tr("FOLDERS"))
                    .pr_0()
                    .flex()
                    .items_center()
                    .child(div().flex_1())
                    .child(
                        AppButton::new("manage-folders", Look::Nav)
                            .icon("icons/nav-settings.svg")
                            .size(px(design::ROW_CONTROL_HEIGHT))
                            .px_0()
                            .tooltip(tr("Manage folders"))
                            .on_click(cx.listener(|this, _, window, cx| {
                                if this.navigate(cx) {
                                    this.page = "My folders";
                                    this.folder_in_view = None;
                                    this.reset_folder_options(window, cx);
                                    this.select_item(None);
                                }
                                cx.notify();
                            })),
                    )
                    .child(
                        AppButton::new("nav-add-folder", Look::Nav)
                            .icon("icons/plus.svg")
                            .size(px(design::ROW_CONTROL_HEIGHT))
                            .px_0()
                            .tooltip(tr("Add folder"))
                            .disabled(self.job.is_some() || self.editor.is_some())
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.edit_folder(None, window, cx)
                            })),
                    ),
            )
            .children(rows.into_iter().map(|row| {
                let selected = self.page == "Vault"
                    && (open == Some(row.id.as_str())
                        || trail.as_ref().is_some_and(|trail| {
                            trail.ancestors.iter().any(|crumb| crumb.id == row.id)
                        }));
                let id = row.id;
                nav_item(
                    format!("nav-folder-{id}"),
                    nav_icon("My folders"),
                    row.display_name,
                    Some(row.item_count),
                    0,
                    selected,
                    cx,
                )
                .on_click(cx.listener(move |this, _, window, cx| this.open_folder(&id, window, cx)))
            }))
            .child(
                nav_item(
                    "nav-unfiled",
                    nav_icon("My folders"),
                    tr("No folder"),
                    Some(unfiled),
                    0,
                    self.page == "Vault"
                        && self.folder_in_view.is_none()
                        && self.showing_unfiled()
                        && self.filter == Filter::All,
                    cx,
                )
                .on_click(cx.listener(|this, _, window, cx| {
                    if this.navigate(cx) {
                        this.page = "Vault";
                        this.filter = Filter::All;
                        this.vault_scope = VaultScope::All;
                        this.folder_in_view = None;
                        this.reset_folder_options(window, cx);
                        this.selected_folders = vec![None];
                        this.select_item(None);
                    }
                    cx.notify();
                })),
            )
    }

    pub(super) fn sidebar(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let mut top = Vec::new();
        let mut kinds = Vec::new();
        let mut stored = Vec::new();
        for (filter, label) in FILTERS {
            let group = match filter {
                Filter::Kind(_) => &mut kinds,
                Filter::Archive | Filter::Trash => &mut stored,
                _ => &mut top,
            };
            group.extend(self.filter_row(filter, label, cx));
        }
        div()
            .w(px(design::SIDEBAR_WIDTH))
            .h_full()
            .flex_none()
            .p(px(design::SPACE_3))
            .flex()
            .flex_col()
            .gap(px(design::SPACE_1))
            .bg(fill(design::NAV))
            .text_color(rgb(0xffffff))
            .child(
                div()
                    .relative()
                    .flex_1()
                    .min_h_0()
                    .child(
                        div()
                            .id("navigation")
                            .size_full()
                            .pr(px(design::SPACE_3))
                            .track_scroll(&self.navigation_scroll)
                            .overflow_y_scroll()
                            .flex()
                            .flex_col()
                            .gap(px(design::SPACE_1))
                            .children(top)
                            .when(!kinds.is_empty(), |el| {
                                el.child(nav_heading(tr("CATEGORIES"))).children(kinds)
                            })
                            .child(self.folder_navigation(cx))
                            // Without an organization the only vault is "All items".
                            .when(!self.vault_directory.organizations.is_empty(), |el| {
                                el.child(nav_heading(tr("VAULTS")))
                                    .child(self.vault_scope_navigation(cx))
                            })
                            .child(nav_heading(tr("STORED")))
                            .children(stored)
                            .child(nav_heading(tr("TOOLS")))
                            .children(["Generator", "Password health", "Send", "Settings"].map(
                                |page| {
                                    let label = if page == "Settings" && self.update.available() {
                                        tr("Settings · Update available")
                                    } else {
                                        tr(page)
                                    };
                                    nav_item(
                                        page,
                                        nav_icon(page),
                                        label,
                                        None,
                                        0,
                                        self.page == page,
                                        cx,
                                    )
                                    .on_click(cx.listener(
                                        move |this, _, window, cx| this.open_tool(page, window, cx),
                                    ))
                                },
                            )),
                    )
                    .child(
                        div()
                            .absolute()
                            .inset_0()
                            // Over the sidebar's padding, at the edge of the panel.
                            .right(px(-design::SPACE_3))
                            .child(
                                Scrollbar::vertical(&self.navigation_scroll)
                                    .scrollbar_show(ScrollbarShow::Always),
                            ),
                    ),
            )
            .child(self.account_footer(cx))
    }

    /// The bar above the list and the open item.
    pub(super) fn page_header(
        &self,
        title: &'static str,
        count: Option<usize>,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let vault = self.page == "Vault";
        div()
            .flex_none()
            .min_h(px(64.))
            .px(px(design::SPACE_4))
            .py(px(design::SPACE_2))
            .border_b_1()
            .border_color(rgb(LINE))
            .flex()
            .items_center()
            .gap(px(design::SPACE_2))
            .child(if vault && self.folder_in_view.is_some() {
                self.folder_header(cx).into_any_element()
            } else {
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .items_baseline()
                    .gap(px(design::SPACE_3))
                    .child(
                        div()
                            .text_size(px(design::FONT_SUBHEADING))
                            .font_weight(gpui::FontWeight::SEMIBOLD)
                            .child(if self.showing_unfiled() && self.filter == Filter::All {
                                tr("No folder")
                            } else {
                                tr(title)
                            }),
                    )
                    .when_some(count, |el, count| {
                        el.child(
                            div()
                                .text_color(rgb(MUTED))
                                .child(count_label(count, "item")),
                        )
                    })
                    .into_any_element()
            })
            .children(self.activity())
            .when(vault && self.remote, |el| {
                el.child(
                    toolbar_icon("sync", "icons/refresh.svg", tr("Sync"))
                        .disabled(self.job.is_some())
                        .on_click(cx.listener(|this, _, _, cx| {
                            if this.navigate(cx) {
                                this.start_job(JobKind::Sync, |backend| backend.sync(), cx);
                            }
                        })),
                )
            })
            .child(
                toolbar_icon("lock", "icons/lock.svg", tr("Lock vault"))
                    .on_click(cx.listener(|this, _, window, cx| this.lock_by_user(window, cx))),
            )
            .when(vault, |el| el.child(self.creation_controls(cx)))
    }

    pub(super) fn vault_panes(
        &self,
        rows: Result<Vec<usize>>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        div()
            .size_full()
            .min_w_0()
            .flex()
            .child(
                div()
                    .w(px(design::LIST_WIDTH))
                    .h_full()
                    .flex_none()
                    .border_r_1()
                    .border_color(rgb(LINE))
                    .flex()
                    .child(if self.folder_in_view.is_some() {
                        self.folder_view(rows, cx).into_any_element()
                    } else {
                        self.table(rows, cx).into_any_element()
                    }),
            )
            .child(self.details_pane(window, cx))
    }

    fn details_pane(&self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let item = self
            .selected
            .as_ref()
            .and_then(|id| self.data.items.iter().find(|item| &item.id == id));
        let pane = div()
            .id("details-pane")
            .track_focus(&self.details_focus)
            .flex_1()
            .min_w_0()
            .h_full()
            .flex()
            .flex_col()
            .bg(rgb(design::BACKGROUND));
        if self.editor.is_none() && self.selected.is_none() {
            return pane
                .items_center()
                .justify_center()
                .gap(px(design::SPACE_3))
                .text_color(rgb(MUTED))
                .child(
                    gpui_component::Icon::default()
                        .path("icons/nav-vaults.svg")
                        .size(px(40.)),
                )
                .child(if self.data.items.is_empty() {
                    tr("Your vault is empty. Add your first item.")
                } else {
                    tr("Select an item to see its details.")
                });
        }
        // Secure notes are documents, so they fill the pane.
        let full = self.panel_kind() == Some(Kind::Note);
        let limit = |el: gpui::Div| {
            if full {
                el
            } else {
                el.max_w(px(design::DETAILS_MAX_WIDTH))
            }
        };
        pane.child(if let Some(editor) = &self.editor {
            self.editor_header(editor, cx).into_any_element()
        } else {
            div()
                .flex_none()
                .px(px(design::SPACE_6))
                .pt(px(design::SPACE_6))
                .when_some(item, |el, item| el.child(limit(self.item_header(item, cx))))
                .into_any_element()
        })
        .child(
            div()
                .relative()
                .flex_1()
                .min_h_0()
                .child(
                    div()
                        .id("details")
                        .size_full()
                        .overflow_y_scroll()
                        .track_scroll(&self.details_scroll)
                        .p(px(design::SPACE_6))
                        .when(full, |el| el.flex().flex_col())
                        .child(
                            limit(div())
                                .when(full, |el| el.flex_grow().flex_shrink_0().flex().flex_col())
                                .child(self.details(window, cx))
                                .when_some(item.filter(|_| self.editor.is_none()), |el, item| {
                                    el.child(self.item_footer(item, cx))
                                }),
                        ),
                )
                .child(div().absolute().inset_0().child(
                    Scrollbar::vertical(&self.details_scroll).scrollbar_show(ScrollbarShow::Always),
                )),
        )
        .when_some(
            self.editor
                .as_ref()
                .filter(|editor| self.job.is_some() || self.editor_is_readable(editor)),
            |panel, editor| panel.child(self.editor_actions(editor, cx)),
        )
    }

    fn editor_header(&self, editor: &Editor, cx: &mut Context<Self>) -> impl IntoElement {
        let kind = editor.original.kind;
        let noun = item_form_ui::kind_noun(kind);
        let title = if editor.clone_source.is_some() {
            trf!("Clone {}", noun)
        } else if self
            .data
            .items
            .iter()
            .any(|item| item.id == editor.original.id)
        {
            trf!("Edit {}", noun)
        } else {
            trf!("New {}", noun)
        };
        div()
            .flex_none()
            .flex()
            .items_center()
            .gap(px(design::SPACE_3))
            .p(px(design::SPACE_3))
            .pl(px(design::SPACE_6))
            .border_b_1()
            .border_color(rgb(LINE))
            .child(item_form_ui::icon_tile(item_form_ui::kind_icon(kind)))
            .child(
                div()
                    .flex_1()
                    .text_size(px(design::FONT_SECTION))
                    .font_weight(gpui::FontWeight::SEMIBOLD)
                    .text_color(rgb(design::HEADING))
                    .child(title),
            )
            .child(
                toolbar_icon("close-details", "icons/close.svg", tr("Close editor")).on_click(
                    cx.listener(|this, _, window, cx| {
                        this.cancel_editor(EditorExit::List, window, cx)
                    }),
                ),
            )
    }

    fn item_header(&self, item: &Item, cx: &mut Context<Self>) -> gpui::Div {
        let directory = &self.vault_directory;
        let organizations = directory
            .organizations
            .iter()
            .filter(|organization| {
                directory.matches(&VaultScope::Organization(organization.id.clone()), &item.id)
            })
            .map(|organization| chip("icons/nav-organization.svg", organization.name.clone()));
        let collections = directory
            .collections
            .iter()
            .filter(|collection| {
                directory.matches(
                    &VaultScope::Collection {
                        organization_id: collection.organization_id.clone(),
                        collection_id: collection.id.clone(),
                    },
                    &item.id,
                )
            })
            .map(|collection| chip("icons/nav-collection.svg", collection.name.clone()));
        div()
            .flex()
            .items_center()
            .gap(px(design::SPACE_4))
            .child(
                self.item_tile(item, false)
                    .size(px(56.))
                    .rounded(px(design::PANEL_RADIUS)),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .gap(px(design::SPACE_2))
                    .child(
                        div()
                            .text_size(px(design::FONT_SUBHEADING))
                            .font_weight(gpui::FontWeight::SEMIBOLD)
                            .text_color(rgb(design::HEADING))
                            .child(item.name.clone()),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_wrap()
                            .gap(px(design::SPACE_1))
                            .child(chip(
                                item_form_ui::kind_icon(item.kind),
                                tr(item.kind.label()),
                            ))
                            .when(!item.folder.is_empty(), |el| {
                                el.child(chip("icons/folder.svg", item.folder.clone()))
                            })
                            .children(organizations)
                            .children(collections)
                            .when(item.archived, |el| {
                                el.child(chip("icons/nav-archive.svg", tr("Archived")))
                            }),
                    ),
            )
            .child(self.details_toolbar(item, cx).flex_none())
    }

    /// Steps that remove the item, or bring it back, stay apart from the everyday ones.
    fn item_footer(&self, item: &Item, cx: &mut Context<Self>) -> gpui::Div {
        div()
            .pt(px(design::SPACE_6))
            .flex()
            .justify_end()
            .gap(px(design::SPACE_2))
            .children(
                [
                    (Action::Restore, tr("Restore"), design::BODY),
                    (Action::Trash, tr("Move to Trash"), design::DANGER),
                    (Action::Delete, tr("Delete permanently"), design::DANGER),
                ]
                .into_iter()
                .flat_map(|(action, label, color)| {
                    self.item_action_buttons(item, &[action], cx)
                        .into_iter()
                        .map(move |button| {
                            button
                                .label(label)
                                .tint(color)
                                .w_auto()
                                .px(px(design::SPACE_3))
                        })
                }),
            )
    }
}
