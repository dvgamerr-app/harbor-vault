use super::*;
use gpui_component::menu::{DropdownMenu, PopupMenu, PopupMenuItem};
use harbor_vault::locale::{tr, tr_message};
use harbor_vault::row_actions::Action;
use harbor_vault::trf;

#[derive(Clone)]
struct Target {
    id: String,
    account: Option<ActiveAccount>,
    generation: u64,
}
pub(super) struct Pending {
    target: Target,
    action: Action,
}
pub(super) struct Attachments {
    target: Target,
    body: Entity<AttachmentBody>,
}
pub(super) struct AttachmentBody {
    owner: gpui::WeakEntity<VaultUi>,
}
#[derive(Default)]
pub(super) struct State {
    pub(super) pending: Option<Pending>,
    pub(super) attachments: Option<Attachments>,
    pub(super) premium: bool,
}
impl State {
    pub(super) fn proof_target(&self) -> Option<&str> {
        self.pending
            .as_ref()
            .map(|pending| pending.target.id.as_str())
    }
    pub(super) fn attachment_target(&self) -> Option<&str> {
        self.attachments
            .as_ref()
            .map(|dialog| dialog.target.id.as_str())
    }
    pub(super) fn notify(&self, cx: &mut App) {
        if let Some(dialog) = &self.attachments {
            dialog.body.update(cx, |_, cx| cx.notify());
        }
    }
}

fn popup(
    owner: gpui::WeakEntity<VaultUi>,
    target: Target,
    mut menu: PopupMenu,
    cx: &mut Context<PopupMenu>,
) -> PopupMenu {
    let Some(view) = owner.upgrade() else {
        return menu;
    };
    let this = view.read(cx);
    let Some(backend) = this.backend.as_ref().filter(|backend| {
        this.opened
            && this.job.is_none()
            && this.row_copy_generation == target.generation
            && backend.selected_account() == target.account
    }) else {
        return menu;
    };
    let favorite = this
        .data
        .items
        .iter()
        .any(|item| item.id == target.id && item.favorite);
    let actions = match backend.row_actions(&target.id) {
        Ok(actions) => actions,
        Err(error) => return menu.label(trf!("Actions unavailable: {error:#}")),
    };
    menu = menu.min_w(px(200.));
    for action in actions {
        let removes = matches!(action, Action::Trash | Action::Delete);
        if removes {
            menu = menu.separator();
        }
        let owner = owner.clone();
        let target = target.clone();
        let label = if action == Action::Archive && !backend.has_archive_entitlement() {
            tr("Archive · Premium")
        } else {
            action.label(favorite)
        };
        menu = menu.item(
            PopupMenuItem::element(move |_, _| {
                div()
                    .h(px(design::ROW_CONTROL_HEIGHT))
                    .flex()
                    .items_center()
                    .gap(px(design::SPACE_3))
                    .text_size(px(design::FONT_BODY))
                    .text_color(rgb(if removes {
                        design::DANGER
                    } else {
                        design::BODY
                    }))
                    .child(
                        gpui_component::Icon::default()
                            .path(format!("icons/row-menu-{}.svg", action.icon()))
                            .size(px(16.)),
                    )
                    .child(label)
            })
            .on_click(move |_, window, cx| {
                let _ = owner.update(cx, |this, cx| {
                    this.dispatch_row_action(&target, action, window, cx)
                });
            }),
        );
    }
    menu
}

pub(super) fn context_popup(
    owner: gpui::WeakEntity<VaultUi>,
    id: String,
    menu: PopupMenu,
    cx: &mut Context<PopupMenu>,
) -> PopupMenu {
    let Some(view) = owner.upgrade() else {
        return menu;
    };
    let target = {
        let this = view.read(cx);
        Target {
            id,
            account: this
                .backend
                .as_ref()
                .and_then(|backend| backend.selected_account()),
            generation: this.row_copy_generation,
        }
    };
    popup(owner, target, menu, cx)
}

impl VaultUi {
    pub(super) fn row_more_button(&self, item: &Item, cx: &mut Context<Self>) -> gpui::AnyElement {
        let target = Target {
            id: item.id.clone(),
            account: self
                .backend
                .as_ref()
                .and_then(|backend| backend.selected_account()),
            generation: self.row_copy_generation,
        };
        let owner = cx.entity().downgrade();
        let available = self.backend.as_ref().is_some_and(|backend| {
            backend
                .row_actions(&item.id)
                .is_ok_and(|actions| !actions.is_empty())
        });
        icon_button(
            format!("row-more-{}", item.id),
            "icons/row-menu-more-vertical.svg",
            tr("More options"),
        )
        .disabled(self.job.is_some() || !available)
        .dropdown_menu_with_anchor(gpui::Corner::TopRight, move |menu, _, cx| {
            popup(owner.clone(), target.clone(), menu, cx)
        })
        .into_any_element()
    }

    /// Direct buttons for the listed actions that this item offers.
    pub(super) fn item_action_buttons(
        &self,
        item: &Item,
        listed: &[Action],
        cx: &mut Context<Self>,
    ) -> Vec<AppButton> {
        let Some(backend) = &self.backend else {
            return Vec::new();
        };
        let target = Target {
            id: item.id.clone(),
            account: backend.selected_account(),
            generation: self.row_copy_generation,
        };
        backend
            .row_actions(&item.id)
            .unwrap_or_default()
            .into_iter()
            .filter(|action| listed.contains(action))
            .map(|action| {
                let label = if action == Action::Archive && !backend.has_archive_entitlement() {
                    tr("Archive · Premium")
                } else {
                    action.label(item.favorite)
                };
                let target = target.clone();
                toolbar_icon(
                    format!("item-action-{}", action.icon()),
                    format!("icons/row-menu-{}.svg", action.icon()),
                    label,
                )
                .disabled(self.job.is_some())
                .on_click(cx.listener(move |this, _, window, cx| {
                    this.dispatch_row_action(&target, action, window, cx)
                }))
            })
            .collect()
    }

    fn dispatch_row_action(
        &mut self,
        target: &Target,
        action: Action,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !self.opened
            || self.job.is_some()
            || target.generation != self.row_copy_generation
            || window.has_active_dialog(cx)
            || self.backend.as_ref().is_none_or(|backend| {
                backend.selected_account() != target.account
                    || !backend
                        .row_actions(&target.id)
                        .is_ok_and(|actions| actions.contains(&action))
            })
        {
            return;
        }
        if !self.navigate(cx) {
            cx.notify();
            return;
        }
        match action {
            Action::Favorite => {
                let id = target.id.clone();
                self.start_job(
                    JobKind::Action,
                    move |backend| backend.toggle_favorite(&id),
                    cx,
                );
            }
            Action::Edit | Action::Clone | Action::Attachments => {
                if self.backend.as_ref().is_some_and(|backend| {
                    backend.item_access(&target.id) == server::ItemAccess::PasswordRequired
                }) {
                    self.row_menu.pending = Some(Pending {
                        target: target.clone(),
                        action,
                    });
                    self.queue_reprompt(window, cx);
                } else {
                    self.complete_row_action(target, action, window, cx);
                }
            }
            Action::Archive
                if self
                    .backend
                    .as_ref()
                    .is_some_and(|backend| !backend.has_archive_entitlement()) =>
            {
                self.row_premium_prompt(target, window, cx)
            }
            _ => {
                let batch = match action {
                    Action::Archive => BatchAction::Archive,
                    Action::Unarchive => BatchAction::Unarchive,
                    Action::Restore => BatchAction::Lifecycle(server::BatchLifecycle::Restore),
                    Action::Trash => BatchAction::Lifecycle(server::BatchLifecycle::Trash),
                    Action::Delete => BatchAction::Lifecycle(server::BatchLifecycle::Delete),
                    Action::AssignCollections => BatchAction::Assign,
                    _ => return,
                };
                self.begin_item_batch_context(
                    batch,
                    vec![target.id.clone()],
                    Some(harbor_vault::assignment::Origin::Item),
                    window,
                    cx,
                );
            }
        }
        cx.notify();
    }

    fn complete_row_action(
        &mut self,
        target: &Target,
        action: Action,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(backend) = self.backend.as_ref().filter(|backend| {
            backend.selected_account() == target.account
                && backend.item_access(&target.id) == server::ItemAccess::Allowed
        }) else {
            return;
        };
        if !backend
            .row_actions(&target.id)
            .is_ok_and(|actions| actions.contains(&action))
        {
            return;
        }
        match action {
            Action::Edit => {
                if let Some(item) = backend
                    .contents()
                    .items
                    .iter()
                    .find(|item| item.id == target.id)
                    .cloned()
                {
                    self.begin_edit(item, window, cx);
                }
            }
            Action::Clone => self.begin_clone(&target.id, window, cx),
            Action::Attachments => match backend.attachment_dialog_entitled(&target.id) {
                Ok(true) => self.open_row_attachments(target.clone(), window, cx),
                Ok(false) => self.row_premium_prompt(target, window, cx),
                Err(error) => {
                    self.error = format!("Attachments unavailable: {error:#}");
                    cx.notify();
                }
            },
            _ => {}
        }
    }

    pub(super) fn finish_row_action(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(pending) = self.row_menu.pending.take() else {
            return;
        };
        if pending.target.generation != self.row_copy_generation
            || self.job.is_some()
            || !self.opened
        {
            return;
        }
        self.close_reprompt(window, cx);
        self.complete_row_action(&pending.target, pending.action, window, cx);
    }

    pub(super) fn attachment_target(&self) -> Option<&str> {
        self.row_menu
            .attachment_target()
            .or(self.selected.as_deref())
    }

    fn open_row_attachments(
        &mut self,
        target: Target,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.clear_attachment_picker();
        let owner = cx.entity().downgrade();
        let cancel = owner.clone();
        let body = cx.new(|_| AttachmentBody { owner });
        self.row_menu.attachments = Some(Attachments {
            target,
            body: body.clone(),
        });
        let busy = self.job_running.clone();
        window.open_dialog(cx, move |dialog, _, _| {
            dialog
                .title(tr("Attachments"))
                .keyboard(!busy.get())
                // Without an answer the library closes the dialog on Enter.
                .on_ok(|_, _, _| false)
                .w(px(640.))
                .close_button(false)
                .overlay_closable(false)
                .child(body.clone())
                .on_cancel({
                    let cancel = cancel.clone();
                    move |_, window, cx| {
                        let _ =
                            cancel.update(cx, |this, cx| this.close_row_attachments(window, cx));
                        false
                    }
                })
                .footer(|_, _, _, _| Vec::<gpui::AnyElement>::new())
        });
        cx.notify();
    }

    fn close_row_attachments(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.job.is_some() {
            return;
        }
        if self.row_menu.attachments.take().is_some() {
            self.clear_attachment_picker();
            if let Some(backend) = &mut self.backend {
                backend.select_item(self.selected.as_deref());
                self.data = backend.contents();
            }
            window.close_dialog(cx);
            cx.notify();
        }
    }

    fn row_premium_prompt(&mut self, target: &Target, window: &mut Window, cx: &mut Context<Self>) {
        let Some(ActiveAccount::Saved(account)) = &target.account else {
            return;
        };
        let base = match account.address.as_str() {
            "Bitwarden US" => "https://vault.bitwarden.com",
            "Bitwarden EU" => "https://vault.bitwarden.eu",
            other => other,
        };
        let url = format!(
            "{}/#/settings/subscription/premium?callToAction=upgradeToPremium",
            base.trim_end_matches('/')
        );
        let owner = cx.entity().downgrade();
        let cancel = owner.clone();
        let target = target.clone();
        self.row_menu.premium = true;
        window.open_dialog(cx, move |dialog, _, _| {
            dialog
                .title(tr("Upgrade to Premium"))
                .w(px(480.))
            .child(tr("Premium includes file attachments and item archive. Manage your subscription in the web vault."))
                .ask(tr("Upgrade to Premium"), tr("Cancel"), false).on_ok({let owner = owner.clone();
                    let target = target.clone();
                    let url = url.clone();
                    move |_, _, cx| {
                        let _ = owner.update(cx, |this, cx| {
                            if this.opened
                                && this.job.is_none()
                                && this.row_copy_generation == target.generation
                                && this.backend.as_ref().is_some_and(|backend| {
                                    backend.selected_account() == target.account
                                })
                            {
                                cx.open_url(&url);
                            }
                            this.row_menu.premium = false;
                        });
                        true
                    }
                })
                .on_cancel({
                    let cancel = cancel.clone();
                    move |_, _, cx| {
                        let _ = cancel.update(cx, |this, _| this.row_menu.premium = false);
                        true
                    }
                }).dialog()
        });
    }
}

impl Render for AttachmentBody {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let Some(owner) = self.owner.upgrade() else {
            return div().into_any_element();
        };
        owner.update(cx, |this, cx| {
            let Some(dialog) = &this.row_menu.attachments else {
                return div().into_any_element();
            };
            let target = dialog.target.clone();
            let item = this
                .backend
                .as_ref()
                .filter(|backend| backend.selected_account() == target.account)
                .and_then(|backend| {
                    backend
                        .contents()
                        .items
                        .iter()
                        .find(|item| item.id == target.id)
                        .cloned()
                });
            let mut content = div().flex().flex_col().gap(px(design::SPACE_3));
            if this
                .job
                .as_ref()
                .is_some_and(|job| matches!(job.kind, JobKind::UploadAttachment))
            {
                content = content.child(this.attachment_upload_form(&target.id, cx));
            } else if let Some(item) = item {
                if this.backend.as_ref().is_some_and(|backend| {
                    backend.item_access(&item.id) == server::ItemAccess::PasswordRequired
                }) {
                    content = content
                        .child(tr(
                            "Confirm your master password to access these attachments.",
                        ))
                        .child(
                            action("verify-row-attachments", tr("Confirm master password"))
                                .on_click(cx.listener(move |this, _, window, cx| {
                                    this.close_row_attachments(window, cx);
                                    this.row_menu.pending = Some(Pending {
                                        target: Target {
                                            generation: this.row_copy_generation,
                                            ..target.clone()
                                        },
                                        action: Action::Attachments,
                                    });
                                    this.queue_reprompt(window, cx);
                                })),
                        );
                } else {
                    content = content.child(this.attachment_details(&item, cx));
                }
            } else {
                content = content.child(if this.job.is_some() {
                    tr("Working…")
                } else {
                    tr("This item is no longer available.")
                });
            }
            let _ = window;
            content
                .when(!this.error.is_empty(), |el| {
                    el.child(
                        div()
                            .text_color(rgb(0xa13333))
                            .child(tr_message(&this.error)),
                    )
                })
                .child(
                    action("close-row-attachments", tr("Close"))
                        .disabled(this.job.is_some())
                        .on_click(cx.listener(|this, _, window, cx| {
                            this.close_row_attachments(window, cx)
                        })),
                )
                .into_any_element()
        })
    }
}
