//! Account-local vault and direct collection navigation.
use super::*;

impl VaultUi {
    pub(super) fn choose_vault_scope(
        &mut self,
        scope: VaultScope,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.navigate(cx) {
            self.page = "Vault";
            self.vault_scope = scope;
            self.filter = Filter::All;
            self.folder_in_view = None;
            self.selected_folders.clear();
            self.selected_items.clear();
            self.reset_folder_options(window, cx);
            self.select_item(None);
        }
        cx.notify();
    }
    pub(super) fn vault_scope_navigation(&self, cx: &mut Context<Self>) -> impl IntoElement {
        // Without an organization "My vault" is everything, so "All vaults" would only repeat it.
        let single = self.vault_directory.organizations.is_empty();
        let mut rows = if single {
            vec![(VaultScope::All, "My vault".to_owned(), 0)]
        } else {
            vec![
                (VaultScope::All, "All vaults".to_owned(), 0),
                (VaultScope::Personal, "My vault".to_owned(), 0),
            ]
        };
        let mut organizations = self
            .vault_directory
            .organizations
            .iter()
            .collect::<Vec<_>>();
        organizations
            .sort_by_key(|organization| (organization.name.to_lowercase(), &organization.id));
        for organization in organizations {
            rows.push((
                VaultScope::Organization(organization.id.clone()),
                organization.name.clone(),
                0,
            ));
            let expanded = match &self.vault_scope {
                VaultScope::Organization(id) => id == &organization.id,
                VaultScope::Collection {
                    organization_id, ..
                } => organization_id == &organization.id,
                _ => false,
            };
            if expanded {
                let mut collections = self
                    .vault_directory
                    .collections
                    .iter()
                    .filter(|collection| collection.organization_id == organization.id)
                    .collect::<Vec<_>>();
                collections
                    .sort_by_key(|collection| (collection.name.to_lowercase(), &collection.id));
                for collection in collections {
                    rows.push((
                        VaultScope::Collection {
                            organization_id: organization.id.clone(),
                            collection_id: collection.id.clone(),
                        },
                        collection.name.clone(),
                        1,
                    ));
                }
            }
        }
        div()
            .flex()
            .flex_col()
            .gap(px(design::SPACE_1))
            .children(
                rows.into_iter()
                    .enumerate()
                    .map(|(index, (scope, label, depth))| {
                        let count = self
                            .data
                            .items
                            .iter()
                            .filter(|item| {
                                Filter::All.matches_category(item)
                                    && self.vault_directory.matches(&scope, &item.id)
                            })
                            .count();
                        let icon = match &scope {
                            VaultScope::All if single => "icons/nav-person.svg",
                            VaultScope::Personal => "icons/nav-person.svg",
                            VaultScope::Organization(_) => "icons/nav-organization.svg",
                            VaultScope::Collection { .. } => "icons/nav-collection.svg",
                            _ => "icons/nav-vaults.svg",
                        };
                        Button::new(SharedString::from(format!("vault-scope-{index}")))
                            .custom(nav_style(cx))
                            .w_full()
                            .h(px(36.))
                            .justify_start()
                            .text_color(rgb(0xffffff))
                            .tooltip(label.clone())
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap(px(design::SPACE_3))
                                    .w(px(design::SIDEBAR_WIDTH
                                        - design::SPACE_3 * 2.
                                        - design::SPACE_2
                                        - design::SPACE_3 * 2.
                                        - 2.))
                                    .min_w_0()
                                    .text_color(rgb(0xffffff))
                                    .when(depth > 0, |el| el.pl(px(design::SPACE_4)))
                                    .child(gpui_component::Icon::default().path(icon).size(px(18.)))
                                    .child(div().flex_1().min_w_0().truncate().child(label))
                                    .child(
                                        div()
                                            .flex_none()
                                            .text_size(px(design::FONT_BODY))
                                            .child(count.to_string()),
                                    ),
                            )
                            .when(
                                self.page == "Vault"
                                    && self.folder_in_view.is_none()
                                    && (single || self.vault_scope == scope)
                                    && !matches!(self.filter, Filter::Trash | Filter::Archive),
                                |el| el.bg(rgb(design::NAV_SELECTED)),
                            )
                            .on_click(cx.listener(move |this, _, window, cx| {
                                this.choose_vault_scope(scope.clone(), window, cx);
                            }))
                    }),
            )
    }
}
