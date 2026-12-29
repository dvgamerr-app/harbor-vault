//! Account-local vault and direct collection navigation.
use super::{vault_panes_ui::nav_item, *};
use harbor_vault::locale::tr;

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
        let mut rows = vec![
            (VaultScope::All, tr("All vaults").to_owned(), 0),
            (VaultScope::Personal, tr("My vault").to_owned(), 0),
        ];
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
                            VaultScope::Personal => "icons/nav-person.svg",
                            VaultScope::Organization(_) => "icons/nav-organization.svg",
                            VaultScope::Collection { .. } => "icons/nav-collection.svg",
                            _ => "icons/nav-vaults.svg",
                        };
                        let selected = self.page == "Vault"
                            && self.folder_in_view.is_none()
                            && self.vault_scope == scope
                            && !matches!(self.filter, Filter::Trash | Filter::Archive);
                        nav_item(
                            format!("vault-scope-{index}"),
                            gpui_component::Icon::default().path(icon),
                            label,
                            Some(count),
                            depth,
                            selected,
                            cx,
                        )
                        .on_click(cx.listener(
                            move |this, _, window, cx| {
                                this.choose_vault_scope(scope.clone(), window, cx);
                            },
                        ))
                    }),
            )
    }
}
