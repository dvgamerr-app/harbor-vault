//! The page that lists weak, repeated and exposed login passwords.
use super::*;
use harbor_vault::locale::tr;
use harbor_vault::password_health::{self, Group, Login};
use harbor_vault::registration::{breach_client, password_breaches_with};
use harbor_vault::trf;

/// Requests to the breach service at the same time.
const PARALLEL: usize = 6;

#[derive(Default)]
pub(super) struct HealthUi {
    groups: Vec<Group>,
    /// Logins whose password this account may not read now.
    skipped: usize,
    /// Dropping it stops the work that is left.
    task: Option<gpui::Task<()>>,
    /// Passwords looked up so far; `None` while no lookup runs.
    progress: Option<usize>,
    looked_up: bool,
    error: String,
}

impl VaultUi {
    /// Rates the passwords again; breach results stay with passwords that did not change.
    pub(super) fn show_password_health(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let mut logins = Vec::new();
        let mut skipped = 0;
        for item in &self.data.items {
            if item.kind != Kind::Login || item.trash || item.archived {
                continue;
            }
            if !self
                .backend
                .as_ref()
                .is_some_and(|backend| backend.can_reveal(&item.id))
            {
                skipped += 1;
            } else if !item.secret.is_empty() {
                logins.push(Login {
                    id: item.id.clone(),
                    username: item.username.clone(),
                    password: Zeroizing::new(item.secret.clone()),
                });
            }
        }
        self.health.skipped = skipped;
        self.health.progress = None;
        self.health.error.clear();
        let work = cx
            .background_executor()
            .spawn(async move { password_health::assess(logins) });
        self.health.task = Some(cx.spawn_in(window, async move |weak, cx| {
            let result = work.await;
            // The window may have closed meanwhile; then nobody needs the answer.
            let _ = weak.update(cx, |this, cx| {
                this.health.task = None;
                match result {
                    Ok(mut groups) => {
                        for group in &mut groups {
                            group.breaches = this
                                .health
                                .groups
                                .iter()
                                .find(|old| old.password == group.password)
                                .and_then(|old| old.breaches);
                        }
                        this.health.looked_up = !groups.is_empty()
                            && groups.iter().all(|group| group.breaches.is_some());
                        this.health.groups = groups;
                    }
                    Err(error) => {
                        this.health.groups.clear();
                        this.health.error = format!("{error:#}");
                    }
                }
                cx.notify();
            });
        }));
    }

    fn look_up_breaches(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.health.task.is_some() {
            return;
        }
        self.health.error.clear();
        self.health.progress = Some(0);
        let passwords: Vec<_> = self
            .health
            .groups
            .iter()
            .map(|group| group.password.clone())
            .collect();
        let executor = cx.background_executor().clone();
        self.health.task = Some(cx.spawn_in(window, async move |weak, cx| {
            let result: Result<()> = async {
                let client = executor.spawn(async { breach_client() }).await?;
                let mut failed = 0;
                let mut reason = None;
                for (batch, passwords) in passwords.chunks(PARALLEL).enumerate() {
                    let requests: Vec<_> = passwords
                        .iter()
                        .map(|password| {
                            let (client, password) = (client.clone(), password.clone());
                            executor
                                .spawn(async move { password_breaches_with(&client, &password) })
                        })
                        .collect();
                    let mut answered = false;
                    for (offset, request) in requests.into_iter().enumerate() {
                        let count = match request.await {
                            Ok(count) => Some(count),
                            Err(error) => {
                                failed += 1;
                                reason.get_or_insert(error);
                                None
                            }
                        };
                        answered |= count.is_some();
                        let index = batch * PARALLEL + offset;
                        weak.update(cx, |this, cx| {
                            if let (Some(group), Some(count)) =
                                (this.health.groups.get_mut(index), count)
                            {
                                group.breaches = Some(count);
                            }
                            this.health.progress = Some(index + 1);
                            cx.notify();
                        })?;
                    }
                    // Without any answer the service is out of reach, so the rest would fail too.
                    if !answered {
                        break;
                    }
                }
                match reason {
                    Some(error) => Err(error.context(format!("{failed} lookups failed"))),
                    None => Ok(()),
                }
            }
            .await;
            // The window may have closed meanwhile; then nobody needs the answer.
            let _ = weak.update(cx, |this, cx| {
                this.health.task = None;
                this.health.progress = None;
                match result {
                    Ok(()) => this.health.looked_up = true,
                    Err(error) => this.health.error = format!("{error:#}"),
                }
                cx.notify();
            });
        }));
        cx.notify();
    }

    fn open_health_item(&mut self, id: &str, window: &mut Window, cx: &mut Context<Self>) {
        if !self.navigate(cx) {
            cx.notify();
            return;
        }
        self.health.task = None;
        self.health.progress = None;
        self.page = "Vault";
        // Nothing may filter out the item that was asked for.
        self.filter = Filter::All;
        self.vault_scope = VaultScope::All;
        self.selected_folders.clear();
        self.folder_in_view = None;
        self.reset_folder_options(window, cx);
        self.search
            .update(cx, |state, cx| state.set_value("", window, cx));
        self.apply_search(Zeroizing::new(String::new()), cx);
        self.select_item(Some(id.to_owned()));
        cx.notify();
    }

    pub(super) fn password_health_page(&self, cx: &mut Context<Self>) -> gpui::AnyElement {
        let health = &self.health;
        let total: usize = health.groups.iter().map(|group| group.ids.len()).sum();
        let count = |wanted: fn(&Group) -> bool| -> usize {
            health
                .groups
                .iter()
                .filter(|group| wanted(group))
                .map(|group| group.ids.len())
                .sum()
        };
        let mut problems: Vec<_> = health
            .groups
            .iter()
            .filter(|group| group.weak || group.reused() || group.exposed())
            .collect();
        problems.sort_by_key(|group| (!group.exposed(), !group.reused()));
        let rows: Vec<_> = problems
            .into_iter()
            .flat_map(|group| group.ids.iter().map(move |id| (group, id)))
            .filter_map(|(group, id)| {
                let item = self.data.items.iter().find(|item| &item.id == id)?;
                Some(self.health_row(group, item, cx))
            })
            .collect();
        let rating = health.task.is_some() && health.progress.is_none();
        let clean = rows.is_empty() && !rating && health.error.is_empty();
        div()
            .id("password-health")
            .size_full()
            .overflow_y_scroll()
            .child(
                div()
                    .max_w(px(720.))
                    .flex()
                    .flex_col()
                    .gap(px(design::SPACE_4))
                    .child(div().text_color(rgb(MUTED)).child(tr(
                        "Weak and repeated passwords are found on this computer. Nothing is sent anywhere.",
                    )))
                    .child(
                        div()
                            .flex()
                            .flex_wrap()
                            .gap(px(design::SPACE_6))
                            .child(figure(tr("Weak"), count(|group| group.weak).to_string()))
                            .child(figure(tr("Reused"), count(Group::reused).to_string()))
                            .child(figure(
                                tr("Exposed"),
                                if health.looked_up || count(Group::exposed) > 0 {
                                    count(Group::exposed).to_string()
                                } else {
                                    "–".into()
                                },
                            )),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .items_start()
                            .gap(px(design::SPACE_2))
                            .child(
                                action(
                                    "look-up-breaches",
                                    match health.progress {
                                        Some(done) => {
                                            trf!("Checking {} of {}…", done, health.groups.len())
                                        }
                                        None => tr("Check for data breaches").into(),
                                    },
                                )
                                .disabled(health.task.is_some() || health.groups.is_empty())
                                .on_click(cx.listener(|this, _, window, cx| {
                                    this.look_up_breaches(window, cx)
                                })),
                            )
                            .child(
                                div()
                                    .text_size(px(design::FONT_CAPTION))
                                    .text_color(rgb(MUTED))
                                    .child(tr("Asks Have I Been Pwned over the internet. Only the first 5 characters of each password's SHA-1 hash are sent, never the password.")),
                            ),
                    )
                    .when(!health.error.is_empty(), |el| {
                        el.child(
                            div()
                                .text_color(rgb(0xa13333))
                                .child(trf!("Password check failed: {}", health.error)),
                        )
                    })
                    .when(rating, |el| {
                        el.child(div().text_color(rgb(MUTED)).child(tr("Checking passwords…")))
                    })
                    .when(clean && total > 0, |el| {
                        el.child(div().child(if health.looked_up {
                            tr("No weak, reused or exposed passwords.")
                        } else {
                            tr("No weak or reused passwords.")
                        }))
                    })
                    .when(clean && total == 0, |el| {
                        el.child(div().child(tr("There are no login passwords to check.")))
                    })
                    .when(health.skipped > 0, |el| {
                        el.child(div().text_color(rgb(MUTED)).child(trf!(
                            "Not checked: {} logins that ask for the master password or hide their password.",
                            health.skipped
                        )))
                    })
                    .children(rows),
            )
            .into_any_element()
    }

    fn health_row(
        &self,
        group: &Group,
        item: &Item,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let mut reasons = Vec::new();
        if let Some(times) = group.breaches.filter(|times| *times > 0) {
            reasons.push(trf!("Seen {} times in data breaches", times));
        }
        if group.reused() {
            reasons.push(trf!("Used by {} logins", group.ids.len()));
        }
        if group.weak {
            reasons.push(tr("Weak password").into());
        }
        let id = item.id.clone();
        div()
            .id(SharedString::from(format!("health-{id}")))
            .p(px(design::SPACE_3))
            .rounded(px(design::PANEL_RADIUS))
            .border_1()
            .border_color(rgb(LINE))
            .cursor_pointer()
            .hover(|style| style.bg(rgb(design::BRAND_SOFT)))
            .flex()
            .items_center()
            .gap(px(design::SPACE_4))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .child(
                        div()
                            .truncate()
                            .font_weight(gpui::FontWeight::MEDIUM)
                            .child(item.name.clone()),
                    )
                    .child(
                        div()
                            .truncate()
                            .text_size(px(design::FONT_CAPTION))
                            .text_color(rgb(MUTED))
                            .child(item.username.clone()),
                    ),
            )
            .child(
                div()
                    .flex_none()
                    .text_size(px(design::FONT_CAPTION))
                    .text_color(rgb(0xa13333))
                    .child(reasons.join(" · ")),
            )
            .on_click(
                cx.listener(move |this, _, window, cx| this.open_health_item(&id, window, cx)),
            )
    }
}

fn figure(label: &'static str, value: String) -> impl IntoElement {
    div()
        .flex()
        .flex_col()
        .child(
            div()
                .text_size(px(design::FONT_SUBHEADING))
                .font_weight(gpui::FontWeight::SEMIBOLD)
                .child(value),
        )
        .child(div().text_color(rgb(MUTED)).child(label))
}
