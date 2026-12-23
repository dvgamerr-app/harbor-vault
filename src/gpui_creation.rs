//! New-item ownership and collection controls; submission authority stays in the backend.
use super::item_form_ui::{icon_tile, kind_icon, kind_noun};
use super::*;
use gpui_component::menu::{DropdownMenu, PopupMenuItem};
use harbor_vault::creation::{Destination, Options};

pub(super) struct CreationUi {
    options: Options,
    owner: Entity<SelectState<SearchableVec<FormChoice>>>,
    owner_id: Option<String>,
    selected: Vec<String>,
    collections_open: bool,
    original_owner: Option<String>,
    original_selected: Vec<String>,
    _subscription: Subscription,
}
impl CreationUi {
    pub(super) fn new(
        mut options: Options,
        scope: &VaultScope,
        initial: Option<&Destination>,
        window: &mut Window,
        cx: &mut Context<VaultUi>,
    ) -> Result<Self> {
        anyhow::ensure!(
            options.ready,
            "{}",
            options
                .notice
                .unwrap_or("Sync your vault to load creation permissions.")
        );
        options
            .organizations
            .sort_by_key(|org| (org.name.to_lowercase(), org.id.clone()));
        let mut prefill = Vec::new();
        let owner_id = if let Some(initial) = initial {
            match initial {
                Destination::Personal => None,
                Destination::Organization {
                    organization_id,
                    collection_ids,
                } => {
                    prefill = collection_ids.clone();
                    Some(organization_id.clone())
                }
            }
        } else {
            match scope {
                VaultScope::Organization(id) => Some(id.clone()),
                VaultScope::Collection {
                    organization_id,
                    collection_id,
                } => {
                    prefill.push(collection_id.clone());
                    Some(organization_id.clone())
                }
                _ if options.personal_allowed => None,
                _ => Some(
                    options
                        .organizations
                        .first()
                        .context("Your organization requires an owner, but none is available")?
                        .id
                        .clone(),
                ),
            }
        };
        let selected = if let Some(id) = &owner_id {
            let owner = options.organizations.iter().find(|org| &org.id == id);
            if initial.is_some() {
                owner
                    .map(|owner| owner.initial_collections(&prefill, options.personal_allowed))
                    .unwrap_or_default()
            } else {
                owner
                    .context("The selected organization cannot own new items")?
                    .initial_collections(&prefill, options.personal_allowed)
            }
        } else {
            Vec::new()
        };
        let mut choices = Vec::new();
        if options.personal_allowed {
            choices.push(FormChoice {
                value: "personal".into(),
                label: "My vault".into(),
            });
        }
        choices.extend(options.organizations.iter().map(|org| FormChoice {
            value: format!("org:{}", org.id).into(),
            label: org.name.clone().into(),
        }));
        let value = owner_id
            .as_ref()
            .map(|id| SharedString::from(format!("org:{id}")))
            .unwrap_or_else(|| "personal".into());
        let owner = cx.new(|cx| {
            let mut state =
                SelectState::new(SearchableVec::new(choices), None, window, cx).searchable(true);
            state.set_selected_value(&value, window, cx);
            state
        });
        let subscription = cx.subscribe_in(&owner, window, |this, _, event, _, cx| {
            if let gpui_component::select::SelectEvent::Confirm(Some(value)) = event {
                this.choose_creation_owner(value, cx);
            }
        });
        Ok(Self {
            options,
            owner,
            original_owner: owner_id.clone(),
            original_selected: selected.clone(),
            owner_id,
            selected,
            collections_open: false,
            _subscription: subscription,
        })
    }
    /// Whether there is anything to choose besides the user's own vault.
    pub(super) fn has_choices(&self) -> bool {
        !self.options.organizations.is_empty() || !self.options.personal_allowed
    }
    pub(super) fn dirty(&self) -> bool {
        self.owner_id != self.original_owner || self.selected != self.original_selected
    }
    pub(super) fn destination(&self) -> Result<Destination> {
        if let Some(id) = &self.owner_id {
            anyhow::ensure!(
                !self.selected.is_empty(),
                "Select at least one editable collection"
            );
            Ok(Destination::Organization {
                organization_id: id.clone(),
                collection_ids: self.selected.clone(),
            })
        } else {
            anyhow::ensure!(
                self.options.personal_allowed,
                "Your organization requires an organization owner"
            );
            Ok(Destination::Personal)
        }
    }
}

/// One row of the add menu: icon, name and what the kind is for.
fn kind_choice(kind: Kind, allowed: bool) -> impl IntoElement {
    let purpose = if !allowed {
        "Restricted by your organization"
    } else {
        match kind {
            Kind::Login => "Username, password and websites",
            Kind::Note => "Private text in Markdown",
            Kind::Card => "Card number, expiry and code",
            Kind::Identity => "Name, address and documents",
            Kind::Ssh => "Key pair for servers and Git",
            _ => "",
        }
    };
    div()
        .py(px(6.))
        .flex()
        .items_center()
        .gap(px(design::SPACE_3))
        .when(!allowed, |el| el.opacity(0.5))
        .child(icon_tile(kind_icon(kind)))
        .child(
            div()
                .flex()
                .flex_col()
                .child(
                    div()
                        .text_size(px(design::FONT_BODY))
                        .font_weight(gpui::FontWeight::MEDIUM)
                        .text_color(rgb(design::HEADING))
                        .child(kind.label()),
                )
                .child(
                    div()
                        .text_size(px(design::FONT_CAPTION))
                        .text_color(rgb(MUTED))
                        .child(purpose),
                ),
        )
}

impl VaultUi {
    pub(super) fn creation_controls(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let allowed = |kind: &Kind| {
            self.vault_directory.shows_type(*kind) && self.creation_options.allows_kind(*kind)
        };
        // The button adds the kind being listed; the menu beside it offers the others.
        let listed = match self.filter {
            Filter::Kind(kind) => Some(kind),
            _ => None,
        };
        let kind = listed
            .filter(allowed)
            .or_else(|| Kind::OFFERED.into_iter().find(allowed));
        let busy = self.job.is_some() || self.editor.is_some();
        let owner = cx.entity().downgrade();
        let account = self
            .backend
            .as_ref()
            .and_then(|backend| backend.selected_account());
        let generation = self.row_copy_generation;
        div()
            .flex()
            .items_center()
            .gap(px(1.))
            .child(
                primary_action(
                    "add",
                    format!("+ Add {}", kind_noun(kind.unwrap_or(Kind::Login))),
                )
                .rounded_r(px(0.))
                .disabled(busy || kind.is_none())
                .when(kind.is_none(), |button| {
                    button.tooltip(if self.creation_options.ready {
                        "Your organization policy restricts every item type."
                    } else {
                        self.creation_options
                            .notice
                            .unwrap_or("Sync to load creation permissions.")
                    })
                })
                .on_click(cx.listener(move |this, _, window, cx| {
                    if let Some(kind) = kind {
                        this.begin_edit(Item::new(kind), window, cx)
                    }
                })),
            )
            .child(
                Button::new("add-item-types")
                    .primary()
                    .w(px(36.))
                    .h(px(design::CONTROL_HEIGHT))
                    .rounded_l(px(0.))
                    .icon(
                        gpui_component::Icon::default()
                            .path("icons/chevron-down.svg")
                            .text_color(rgb(0xffffff)),
                    )
                    .disabled(busy || !self.creation_options.ready)
                    .dropdown_menu_with_anchor(gpui::Corner::TopRight, move |menu, _, cx| {
                        let mut menu = menu.min_w(px(300.));
                        let Some(view) = owner.upgrade() else {
                            return menu;
                        };
                        let this = view.read(cx);
                        if this.row_copy_generation != generation
                            || this
                                .backend
                                .as_ref()
                                .is_none_or(|backend| backend.selected_account() != account)
                        {
                            return menu;
                        }
                        for kind in Kind::OFFERED
                            .into_iter()
                            .filter(|kind| this.vault_directory.shows_type(*kind))
                        {
                            let owner = owner.clone();
                            let account = account.clone();
                            let allowed = this.creation_options.allows_kind(kind);
                            menu = menu.item(
                                PopupMenuItem::element(move |_, _| kind_choice(kind, allowed))
                                    .disabled(!allowed)
                                    .on_click(move |_, window, cx| {
                                        let _ = owner.update(cx, |this, cx| {
                                            if this.opened
                                                && this.job.is_none()
                                                && this.editor.is_none()
                                                && this.row_copy_generation == generation
                                                && this.backend.as_ref().is_some_and(|backend| {
                                                    backend.selected_account() == account
                                                })
                                                && this.creation_options.allows_kind(kind)
                                            {
                                                this.begin_edit(Item::new(kind), window, cx);
                                            }
                                        });
                                    }),
                            );
                        }
                        menu
                    }),
            )
    }

    fn choose_creation_owner(&mut self, value: &SharedString, cx: &mut Context<Self>) {
        let Some(creation) = self
            .editor
            .as_mut()
            .and_then(|editor| editor.creation.as_mut())
        else {
            return;
        };
        creation.collections_open = false;
        if value.as_ref() == "personal" && creation.options.personal_allowed {
            creation.owner_id = None;
            creation.selected.clear();
        } else if let Some(id) = value.strip_prefix("org:").and_then(|id| {
            creation
                .options
                .organizations
                .iter()
                .find(|org| org.id == id)
        }) {
            creation.owner_id = Some(id.id.clone());
            creation.selected = id.initial_collections(&[], creation.options.personal_allowed);
        } else {
            self.error = "Choose an available owner.".into();
        }
        cx.notify();
    }
    fn toggle_creation_collection(&mut self, id: &str, checked: bool, cx: &mut Context<Self>) {
        if self.job.is_some() {
            return;
        }
        let Some(creation) = self
            .editor
            .as_mut()
            .and_then(|editor| editor.creation.as_mut())
        else {
            return;
        };
        let available = creation
            .options
            .organizations
            .iter()
            .find(|org| creation.owner_id.as_ref() == Some(&org.id))
            .is_some_and(|org| org.collections.iter().any(|collection| collection.id == id));
        if available {
            creation.selected.retain(|selected| selected != id);
            if checked {
                creation.selected.push(id.into());
            }
            cx.notify();
        }
    }
    fn set_creation_collections_open(&mut self, open: bool, cx: &mut Context<Self>) {
        if let Some(creation) = self
            .editor
            .as_mut()
            .and_then(|editor| editor.creation.as_mut())
        {
            creation.collections_open = open && self.job.is_none() && creation.owner_id.is_some();
            cx.notify();
        }
    }
    pub(super) fn creation_fields(
        &self,
        creation: &CreationUi,
        cx: &mut Context<Self>,
    ) -> gpui::AnyElement {
        let view = cx.entity().downgrade();
        let busy = self.job.is_some();
        div()
            .flex()
            .flex_col()
            .gap(px(design::SPACE_4))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(design::SPACE_2))
                    .child(
                        field_label("Owner").on_mouse_down(gpui::MouseButton::Left, {
                            let owner = creation.owner.clone();
                            move |_, window, cx| {
                                owner.update(cx, |state, cx| state.focus(window, cx))
                            }
                        }),
                    )
                    .child(select_input(&creation.owner).w_full().disabled(busy)),
            )
            .when(creation.owner_id.is_some(), |el| {
                el.child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(design::SPACE_2))
                        .child(field_label("Collections"))
                        .child(
                            Popover::new("creation-collections")
                                .open(creation.collections_open)
                                .on_open_change(cx.listener(|this, open, _, cx| {
                                    this.set_creation_collections_open(*open, cx)
                                }))
                                .trigger(
                                    Button::new("creation-collections-trigger")
                                        .h(px(design::CONTROL_HEIGHT))
                                        .px(px(design::SPACE_3))
                                        .text_size(px(design::FONT_BODY))
                                        .label(if creation.selected.is_empty() {
                                            "Select collections".into()
                                        } else {
                                            format!("{} selected", creation.selected.len())
                                        })
                                        .disabled(busy),
                                )
                                .content(move |_, _, cx| {
                                    let Some(view) = view.upgrade() else {
                                        return div().into_any_element();
                                    };
                                    let (options, selected, disabled) = {
                                        let this = view.read(cx);
                                        let Some(creation) = this
                                            .editor
                                            .as_ref()
                                            .and_then(|editor| editor.creation.as_ref())
                                        else {
                                            return div().into_any_element();
                                        };
                                        (
                                            creation
                                                .options
                                                .organizations
                                                .iter()
                                                .find(|org| {
                                                    creation.owner_id.as_ref() == Some(&org.id)
                                                })
                                                .map(|org| org.collections.clone())
                                                .unwrap_or_default(),
                                            creation.selected.clone(),
                                            this.job.is_some(),
                                        )
                                    };
                                    div()
                                        .id("creation-collection-options")
                                        .w(px(360.))
                                        .max_h(px(260.))
                                        .overflow_y_scroll()
                                        .p(px(design::SPACE_3))
                                        .flex()
                                        .flex_col()
                                        .gap(px(design::SPACE_2))
                                        .when(options.is_empty(), |el| {
                                            el.child("No editable collections are available.")
                                        })
                                        .children(options.into_iter().map(|collection| {
                                            let weak = view.downgrade();
                                            let id = collection.id.clone();
                                            Checkbox::new(SharedString::from(format!(
                                                "creation-collection-{}",
                                                collection.id
                                            )))
                                            .label(collection.name)
                                            .checked(selected.contains(&collection.id))
                                            .disabled(disabled)
                                            .on_click(move |checked, _, cx| {
                                                if let Some(view) = weak.upgrade() {
                                                    view.update(cx, |this, cx| {
                                                        this.toggle_creation_collection(
                                                            &id, *checked, cx,
                                                        )
                                                    });
                                                }
                                            })
                                        }))
                                        .into_any_element()
                                }),
                        ),
                )
            })
            .into_any_element()
    }
}
