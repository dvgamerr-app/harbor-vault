//! Update check, notice and installation from the About page.
use super::*;
use harbor_vault::locale::{tr, tr_message};
use harbor_vault::trf;
use harbor_vault::updater::{self, Release, Source};

#[derive(Default)]
enum Step {
    #[default]
    Idle,
    Checking,
    Current,
    Available(Release),
    Downloading,
}

/// The offered release, if any. Without a source this build never contacts GitHub.
pub(super) struct UpdateUi {
    source: Option<Source>,
    step: Step,
    error: String,
}
impl UpdateUi {
    pub(super) fn new() -> Self {
        Self {
            source: Source::built_in(),
            step: Step::Idle,
            error: String::new(),
        }
    }
    pub(super) fn available(&self) -> bool {
        matches!(self.step, Step::Available(_))
    }
}

impl VaultUi {
    pub(super) fn check_update(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(source) = self.update.source.clone() else {
            return;
        };
        self.update.step = Step::Checking;
        self.update.error.clear();
        let work = cx.background_executor().spawn(async move {
            updater::clean();
            updater::check(&source)
        });
        cx.spawn_in(window, async move |weak, cx| {
            let result = work.await;
            // The window may have closed meanwhile; then nobody needs the answer.
            let _ = weak.update(cx, |this, cx| {
                this.update.step = match result {
                    Ok(Some(release)) => Step::Available(release),
                    Ok(None) => Step::Current,
                    Err(error) => {
                        this.update.error = format!("Cannot check for updates: {error:#}");
                        Step::Idle
                    }
                };
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }

    fn install_update(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let (Some(source), Step::Available(release)) = (&self.update.source, &self.update.step)
        else {
            return;
        };
        let (source, release) = (source.clone(), release.clone());
        let offered = release.clone();
        self.update.step = Step::Downloading;
        self.update.error.clear();
        let work = cx
            .background_executor()
            .spawn(async move { updater::download(&source, &release, &updater::folder()?) });
        cx.spawn_in(window, async move |weak, cx| {
            let result = work.await;
            let _ = weak.update(cx, |this, cx| {
                this.update.step = Step::Available(offered);
                // Unsaved edits or a running operation keep the program open.
                if result.is_ok() && !this.navigate(cx) {
                    this.update.error =
                        "Finish or cancel what is open, then install the update again.".into();
                } else {
                    match result.and_then(|setup| updater::install(&setup)) {
                        Ok(()) => {
                            // Quitting skips the window close handler that does this.
                            this.shutdown_agent();
                            this.clear_clipboard(cx);
                            cx.quit();
                        }
                        Err(error) => this.update.error = format!("Update failed: {error:#}"),
                    }
                }
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }

    pub(super) fn update_section(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let note = match &self.update.step {
            _ if self.update.source.is_none() => {
                tr("Updates are off in this copy. Install a published release to get them.").into()
            }
            Step::Idle => tr("Updates come from this project's GitHub releases.").into(),
            Step::Checking => tr("Checking for updates…").into(),
            Step::Current => tr("You have the latest version.").into(),
            Step::Available(release) => trf!(
                "Version {} is available. Harbor Vault closes, updates and opens again. Your vault files are kept.",
                release.version
            ),
            Step::Downloading => tr("Downloading the update…").into(),
        };
        div()
            .flex()
            .flex_col()
            .items_start()
            .gap(px(design::SPACE_3))
            .child(trf!("Version {}", env!("CARGO_PKG_VERSION")))
            .child(div().text_color(rgb(MUTED)).child(note))
            .when(!self.update.error.is_empty(), |el| {
                el.child(
                    div()
                        .text_color(rgb(0xa13333))
                        .child(tr_message(&self.update.error)),
                )
            })
            .when(self.update.source.is_some(), |el| match self.update.step {
                Step::Available(_) => el.child(
                    primary_action("update-install", tr("Install and restart")).on_click(
                        cx.listener(|this, _, window, cx| this.install_update(window, cx)),
                    ),
                ),
                Step::Idle | Step::Current => el
                    .child(action("update-check", tr("Check for updates")).on_click(
                        cx.listener(|this, _, window, cx| this.check_update(window, cx)),
                    )),
                Step::Checking | Step::Downloading => el,
            })
    }
}
