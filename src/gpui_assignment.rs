use super::*;
use harbor_vault::assignment::{Options, Origin, Target};
use harbor_vault::locale::tr;
use harbor_vault::trf;

pub(super) struct AssignmentUi {
    options: Options,
    owner: Entity<SelectState<SearchableVec<FormChoice>>>,
    owner_id: String,
    selected: Vec<String>,
    pub(super) origin: Origin,
    _subscription: Subscription,
}
impl AssignmentUi {
    pub(super) fn new(
        mut options: Options,
        origin: Origin,
        window: &mut Window,
        cx: &mut Context<VaultUi>,
    ) -> Result<Self> {
        options
            .organizations
            .sort_by_key(|owner| (owner.name.to_lowercase(), owner.id.clone()));
        let owner_id = options
            .owner
            .clone()
            .or_else(|| options.organizations.first().map(|owner| owner.id.clone()))
            .context("No organization is available")?;
        let choices = options
            .organizations
            .iter()
            .map(|owner| FormChoice {
                value: owner.id.clone().into(),
                label: owner.name.clone().into(),
            })
            .collect::<Vec<_>>();
        let owner = cx.new(|cx| {
            let mut state =
                SelectState::new(SearchableVec::new(choices), None, window, cx).searchable(true);
            state.set_selected_value(&SharedString::from(owner_id.clone()), window, cx);
            state
        });
        let subscription = cx.subscribe_in(&owner, window, |this, _, event, _, cx| {
            if let gpui_component::select::SelectEvent::Confirm(Some(id)) = event
                && this.job.is_none()
                && let Some(assignment) = this
                    .item_batch
                    .as_mut()
                    .and_then(|batch| batch.assignment.as_mut())
                && assignment.options.owner.is_none()
                && assignment
                    .options
                    .organizations
                    .iter()
                    .any(|owner| owner.id == id.as_ref())
            {
                assignment.owner_id = id.to_string();
                assignment.selected.clear();
                this.notify_folder_dialog(cx);
                cx.notify();
            }
        });
        Ok(Self {
            selected: options.selected.clone(),
            options,
            owner,
            owner_id,
            origin,
            _subscription: subscription,
        })
    }
    pub(super) fn target(&self) -> Result<Target> {
        anyhow::ensure!(!self.selected.is_empty(), "Select at least one collection");
        Ok(Target {
            organization_id: self.owner_id.clone(),
            collection_ids: self.selected.clone(),
        })
    }
    pub(super) fn submit_label(&self) -> &'static str {
        if self.options.personal_count > 0 {
            tr("Transfer and add")
        } else {
            tr("Add")
        }
    }
    pub(super) fn render(&self, view: gpui::WeakEntity<VaultUi>, busy: bool) -> gpui::AnyElement {
        let owner = self
            .options
            .organizations
            .iter()
            .find(|owner| owner.id == self.owner_id);
        let collections = owner
            .map(|owner| owner.collections.clone())
            .unwrap_or_default();
        div()
            .flex()
            .flex_col()
            .gap(px(design::SPACE_3))
            .when(self.options.personal_count > 0, |el| {
                el.child(trf!(
                    "Transfer {} personal item(s) to {}. The organization will own these items.",
                    self.options.personal_count,
                    owner
                        .map(|owner| owner.name.as_str())
                        .unwrap_or(tr("the selected organization"))
                ))
            })
            .when(self.options.owner.is_none(), |el| {
                el.child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(design::SPACE_2))
                        .child(field_label(tr("Organization")))
                        .child(
                            select_input(&self.owner)
                                .disabled(busy || self.options.organizations.len() == 1),
                        ),
                )
            })
            .child(
                div().child(tr("Collections")).child(
                    div()
                        .id("assignment-collections")
                        .max_h(px(240.))
                        .overflow_y_scroll()
                        .flex()
                        .flex_col()
                        .gap(px(design::SPACE_2))
                        .when(collections.is_empty(), |el| {
                            el.child(tr("No editable collections are available."))
                        })
                        .children(collections.into_iter().map(|collection| {
                            let weak = view.clone();
                            let id = collection.id.clone();
                            Checkbox::new(SharedString::from(format!(
                                "assignment-{}",
                                collection.id
                            )))
                            .label(collection.name)
                            .checked(self.selected.contains(&collection.id))
                            .disabled(
                                busy || self.options.locked_collections.contains(&collection.id),
                            )
                            .on_click(move |checked, _, cx| {
                                if let Some(view) = weak.upgrade() {
                                    view.update(cx, |this, cx| {
                                        this.toggle_assignment_collection(&id, *checked, cx);
                                    });
                                }
                            })
                        })),
                ),
            )
            .when(!self.options.locked_collections.is_empty(), |el| {
                el.child(tr("View-only collections remain assigned."))
            })
            .into_any_element()
    }
}

impl VaultUi {
    fn toggle_assignment_collection(&mut self, id: &str, checked: bool, cx: &mut Context<Self>) {
        if self.job.is_some() {
            return;
        }
        if let Some(assignment) = self
            .item_batch
            .as_mut()
            .and_then(|batch| batch.assignment.as_mut())
            && !assignment
                .options
                .locked_collections
                .iter()
                .any(|locked| locked == id)
            && assignment
                .options
                .organizations
                .iter()
                .find(|owner| owner.id == assignment.owner_id)
                .is_some_and(|owner| {
                    owner
                        .collections
                        .iter()
                        .any(|collection| collection.id == id)
                })
        {
            assignment.selected.retain(|selected| selected != id);
            if checked {
                assignment.selected.push(id.into());
            }
            self.notify_folder_dialog(cx);
            cx.notify();
        }
    }
}
