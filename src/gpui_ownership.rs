use super::*;
use harbor_vault::creation::MigrationInfo;
use harbor_vault::locale::{tr, tr_message};
use harbor_vault::trf;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Stage {
    Transfer,
    Leave,
}
struct Confirmation {
    account: ActiveAccount,
    info: MigrationInfo,
    stage: Stage,
    requires_password: bool,
    password: Entity<InputState>,
    focus: gpui::FocusHandle,
    review: bool,
}
pub(super) struct OwnershipUi {
    pub(super) needs_check: bool,
    generation: u64,
    confirmation: Option<Confirmation>,
    body: Option<Entity<Body>>,
    events_checked: Instant,
}
impl Default for OwnershipUi {
    fn default() -> Self {
        Self {
            needs_check: true,
            generation: 0,
            confirmation: None,
            body: None,
            events_checked: Instant::now(),
        }
    }
}
impl OwnershipUi {
    pub(super) fn is_open(&self) -> bool {
        self.body.is_some()
    }
    pub(super) fn invalidate(&mut self) -> bool {
        let open = self.body.take().is_some();
        self.confirmation = None;
        self.generation = self.generation.wrapping_add(1);
        self.needs_check = false;
        open
    }
}
struct Body {
    owner: gpui::WeakEntity<VaultUi>,
}
impl Render for Body {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let Some(owner) = self.owner.upgrade() else {
            return div().into_any_element();
        };
        owner.update(cx, |this, cx| this.ownership_body(window, cx))
    }
}
impl VaultUi {
    pub(super) fn poll_ownership_events(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.opened
            || !self.remote
            || self.job.is_some()
            || self.editor.is_some()
            || self.folders_open
            || self.ssh_dialog_open
            || self.generator_draft.is_some()
            || self.transfer_picker.is_some()
            || self.attachment_picker.task.is_some()
            || self.attachment_picker.upload.is_some()
            || self.delete_confirmation.is_some()
            || window.has_active_dialog(cx)
            || self.ownership.events_checked.elapsed() < Duration::from_secs(60)
        {
            return;
        }
        self.ownership.events_checked = Instant::now();
        if self
            .backend
            .as_ref()
            .is_some_and(|backend| backend.pending_ownership_event_count() > 0)
        {
            self.start_job(
                JobKind::UploadOwnershipEvents,
                DesktopVault::upload_ownership_events,
                cx,
            );
        }
    }
    fn ownership_context_current(&self) -> Result<()> {
        let confirmation = self
            .ownership
            .confirmation
            .as_ref()
            .context("Ownership confirmation closed")?;
        let backend = self.backend.as_ref().context("Vault is unavailable")?;
        anyhow::ensure!(
            self.opened && backend.active_account()? == confirmation.account,
            "The active account changed; reopen organization transfer"
        );
        anyhow::ensure!(
            backend.ownership_migration()?.as_ref() == Some(&confirmation.info),
            "Organization transfer requirements changed; Sync and review before continuing"
        );
        Ok(())
    }
    pub(super) fn poll_ownership(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.ownership.is_open() {
            if self.job.is_none()
                && let Err(error) = self.ownership_context_current()
            {
                let recheck = self.ownership.needs_check;
                if !recheck {
                    self.error.push_str(&format!("\n{error:#}"));
                }
                self.close_ownership(window, cx);
                self.ownership.needs_check = recheck;
            }
            return;
        }
        if !self.ownership.needs_check
            || !self.opened
            || !self.remote
            || self.job.is_some()
            || self.page != "Vault"
            || self.editor.is_some()
            || self.generator_draft.is_some()
            || self.folders_open
            || self.ssh_dialog_open
            || self.transfer_picker.is_some()
            || self.attachment_picker.upload.is_some()
            || window.has_active_dialog(cx)
        {
            return;
        }
        self.ownership.needs_check = false;
        let result = (|| -> Result<_> {
            let backend = self.backend.as_ref().context("Vault is unavailable")?;
            Ok((backend.active_account()?, backend.ownership_migration()?))
        })();
        let (account, info) = match result {
            Ok((_, None)) => return,
            Ok((account, Some(info))) => (account, info),
            Err(error) => {
                self.preference_notice
                    .push_str(&trf!("\nOrganization transfer: {error:#}"));
                cx.notify();
                return;
            }
        };
        if info.default_collection_id.is_none() {
            self.preference_notice.push_str("\nThe organization default collection is missing. Sync before transferring your items.");
            cx.notify();
            return;
        }
        let ids = self
            .data
            .items
            .iter()
            .filter(|item| {
                self.vault_directory
                    .matches(&VaultScope::Personal, &item.id)
            })
            .map(|item| item.id.clone())
            .collect::<Vec<_>>();
        let requires_password = self
            .backend
            .as_ref()
            .is_some_and(|backend| backend.batch_requires_password(&ids));
        self.error.clear();
        self.ownership.generation = self.ownership.generation.wrapping_add(1);
        let focus = cx.focus_handle();
        self.ownership.confirmation = Some(Confirmation {
            account,
            info,
            stage: Stage::Transfer,
            requires_password,
            password: input(window, cx, tr("Master password"), true),
            focus: focus.clone(),
            review: false,
        });
        let owner = cx.entity().downgrade();
        let body = cx.new(|_| Body { owner });
        self.ownership.body = Some(body.clone());
        self.show_ownership_dialog(window, cx);
        focus.focus(window);
        cx.notify();
    }
    fn show_ownership_dialog(&self, window: &mut Window, cx: &mut Context<Self>) {
        let (Some(confirmation), Some(body)) = (&self.ownership.confirmation, &self.ownership.body)
        else {
            return;
        };
        let title = if confirmation.stage == Stage::Transfer {
            trf!(
                "Transfer your items to {}",
                confirmation.info.organization_name
            )
        } else {
            tr("Are you sure you want to leave?").into()
        };
        let body = body.clone();
        window.open_dialog(cx, move |dialog, _, _| {
            dialog
                .title(title.clone())
                .w(px(560.))
                .close_button(false)
                .keyboard(false)
                .overlay_closable(false)
                .child(body.clone())
        });
    }
    fn close_ownership(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.ownership.invalidate() {
            window.close_all_dialogs(cx);
            self.item_list_focus.focus(window);
        }
        cx.notify();
    }
    fn ownership_stage(
        &mut self,
        generation: u64,
        stage: Stage,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.job.is_some() || generation != self.ownership.generation {
            return;
        }
        if let Err(error) = self.ownership_context_current() {
            self.error = format!("{error:#}");
            self.close_ownership(window, cx);
            return;
        }
        if let Some(confirmation) = self.ownership.confirmation.as_mut() {
            if confirmation.review {
                return;
            }
            confirmation.stage = stage;
            confirmation.password = input(window, cx, tr("Master password"), true);
            confirmation.focus.focus(window);
            self.ownership.generation = self.ownership.generation.wrapping_add(1);
        }
        window.close_all_dialogs(cx);
        self.show_ownership_dialog(window, cx);
        if let Some(confirmation) = &self.ownership.confirmation {
            confirmation.focus.focus(window);
        }
        if let Some(body) = &self.ownership.body {
            body.update(cx, |_, cx| cx.notify());
        }
        cx.notify();
    }
    fn submit_ownership(
        &mut self,
        generation: u64,
        stage: Stage,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.job.is_some() || generation != self.ownership.generation {
            return;
        }
        if let Err(error) = self.ownership_context_current() {
            self.error = format!("{error:#}");
            self.close_ownership(window, cx);
            return;
        }
        let Some(confirmation) = &self.ownership.confirmation else {
            return;
        };
        if confirmation.stage != stage || confirmation.review {
            return;
        }
        let expected = confirmation.info.clone();
        let password = Zeroizing::new(confirmation.password.read(cx).value().to_string());
        if stage == Stage::Transfer && confirmation.requires_password && password.is_empty() {
            self.error =
                "Enter your master password to verify protected items before transferring.".into();
            confirmation
                .password
                .update(cx, |state, cx| state.focus(window, cx));
            if let Some(body) = &self.ownership.body {
                body.update(cx, |_, cx| cx.notify());
            }
            return;
        }
        self.ownership
            .confirmation
            .as_mut()
            .expect("Open confirmation")
            .password = input(window, cx, tr("Master password"), true);
        window.blur();
        self.ownership.generation = self.ownership.generation.wrapping_add(1);
        let control = std::sync::Arc::new(vault_transfer::TransferControl::default());
        let worker = control.clone();
        self.start_job_result(
            if stage == Stage::Transfer {
                JobKind::TransferOwnership
            } else {
                JobKind::LeaveOwnership
            },
            Some(control),
            move |backend| {
                if stage == Stage::Transfer {
                    backend
                        .transfer_ownership(&expected, &password, &worker)
                        .map(|()| None)
                } else {
                    backend
                        .leave_ownership_organization(&expected, &worker)
                        .map(|()| None)
                }
            },
            cx,
        );
        if let Some(body) = &self.ownership.body {
            body.update(cx, |_, cx| cx.notify());
        }
    }
    fn review_ownership(&mut self, generation: u64, window: &mut Window, cx: &mut Context<Self>) {
        if self.job.is_some()
            || generation != self.ownership.generation
            || !self
                .ownership
                .confirmation
                .as_ref()
                .is_some_and(|c| c.review)
        {
            return;
        }
        self.close_ownership(window, cx);
        self.start_job(JobKind::Sync, DesktopVault::sync, cx);
    }
    pub(super) fn finish_ownership_job(
        &mut self,
        kind: JobKind,
        succeeded: bool,
        cancelled: bool,
        committed: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !matches!(kind, JobKind::TransferOwnership | JobKind::LeaveOwnership) {
            return;
        }
        if succeeded || cancelled || !self.opened {
            self.close_ownership(window, cx);
            return;
        }
        if let Some(c) = self.ownership.confirmation.as_mut() {
            c.review = committed;
            c.password = input(window, cx, tr("Master password"), true);
            if c.requires_password && c.stage == Stage::Transfer && !committed {
                c.password.update(cx, |state, cx| state.focus(window, cx));
            } else {
                c.focus.focus(window);
            }
        }
        if let Some(body) = &self.ownership.body {
            body.update(cx, |_, cx| cx.notify());
        }
    }
    fn ownership_body(&self, _window: &mut Window, cx: &mut Context<Self>) -> gpui::AnyElement {
        let Some(c) = &self.ownership.confirmation else {
            return div().into_any_element();
        };
        let busy = self.job.is_some();
        let generation = self.ownership.generation;
        let leaving = c.stage == Stage::Leave;
        let submit = cx.entity().downgrade();
        let change = submit.clone();
        let review = submit.clone();
        div().track_focus(&c.focus).key_context("HarborOwnership").on_action(|_:&CloseDetails,_,cx|cx.stop_propagation()).flex().flex_col().gap(px(design::SPACE_3))
            .child(gpui_component::Icon::new(gpui_component::IconName::TriangleAlert).size_6())
            .child(if leaving{tr("By declining, your personal items will stay in your account, but you'll lose access to shared items and organization features.").to_owned()}
                else{trf!("{} now requires all member items to be owned by the organization. Your personal items will move to a folder called My items that only you can see.",c.info.organization_name)})
            .when(leaving,|el|el.child(trf!("Leave {}? Contact your admin to regain access.",c.info.organization_name)))
            .child(text_link("ownership-help", if leaving{tr("How do I manage my vault?")}else{tr("Learn more")}).on_click(|_,_,cx|cx.open_url("https://bitwarden.com/help/transfer-ownership/")))
            .when(!leaving&&c.requires_password&&!c.review,|el|el.child(field_with_input(tr("Master password"),&c.password,text_input(&c.password).disabled(busy))))
            .when(!self.error.is_empty(),|el|el.child(div().text_color(rgb(0xb91c1c)).child(tr_message(&self.error))))
            .when(busy,|el|el.child(tr("Working…")))
            .when(c.review,|el|el.child(primary_action("ownership-review", tr("Sync and review")).disabled(busy).on_click(move|_,window,cx|{if let Err(error)=review.update(cx,|this,cx|this.review_ownership(generation,window,cx)){eprintln!("Ownership view closed: {error}");}})))
            .when(!c.review,|el|el.child(div().flex().flex_wrap().gap(px(design::SPACE_2))
                .child(confirm_action("ownership-submit", if leaving{tr("Leave organization")}else{tr("Accept transfer")}, leaving).disabled(busy).on_click(move|_,window,cx|{if let Err(error)=submit.update(cx,|this,cx|this.submit_ownership(generation,if leaving{Stage::Leave}else{Stage::Transfer},window,cx)){eprintln!("Ownership view closed: {error}");}}))
                .child(AppButton::new("ownership-back", if leaving{Look::Secondary}else{Look::DangerOutline}).label(if leaving{tr("Go back")}else{tr("Decline and leave")}).disabled(busy).on_click(move|_,window,cx|{if let Err(error)=change.update(cx,|this,cx|this.ownership_stage(generation,if leaving{Stage::Transfer}else{Stage::Leave},window,cx)){eprintln!("Ownership view closed: {error}");}}))))
            .into_any_element()
    }
}
