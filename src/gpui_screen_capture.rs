//! Windows capture preference and its reversible visible-window confirmation.
use super::*;
use harbor_vault::locale::{tr, tr_message};
use harbor_vault::screen_capture;
use harbor_vault::trf;

pub(super) struct CaptureUi {
    store: Option<screen_capture::Store>,
    prevent: bool,
    pub(super) confirming: bool,
    revision: u64,
    task: Option<Task<()>>,
    focus: gpui::FocusHandle,
    pub(super) error: String,
}
impl CaptureUi {
    pub(super) fn new(window: &Window, cx: &mut App) -> Self {
        let loaded = (|| -> Result<_> {
            let store =
                screen_capture::Store::new(harbor_vault::window_state::application_path()?)?;
            // Unreadable settings must not silently turn protection off.
            let (prevent, error) = match store.load() {
                Ok(prevent) => (prevent, String::new()),
                Err(error) => (
                    true,
                    trf!(
                        "Capture preference could not be read; screenshots are blocked: {error:#}"
                    ),
                ),
            };
            screen_capture::apply(window, prevent)?;
            Ok((store, prevent, error))
        })();
        let (store, prevent, error) = match loaded {
            Ok((store, prevent, error)) => (Some(store), prevent, error),
            Err(error) => (
                None,
                false,
                trf!("Capture preference could not be applied: {error:#}"),
            ),
        };
        Self {
            store,
            prevent,
            confirming: false,
            revision: 0,
            task: None,
            focus: cx.focus_handle(),
            error,
        }
    }
}

impl VaultUi {
    pub(super) fn capture_settings(&self, cx: &mut Context<Self>) -> impl IntoElement {
        div().flex().flex_col().gap(px(design::SPACE_2))
            .child(Checkbox::new("allow-screenshots").h(px(32.)).items_center()
                .label(tr("Allow screenshots")).checked(!self.capture.prevent)
                .disabled(self.job.is_some() || self.capture.store.is_none() || self.capture.confirming)
                .on_click(cx.listener(|this, allow: &bool, window, cx| this.change_capture_preference(!*allow, window, cx))))
            .child(div().text_size(px(design::FONT_BODY)).text_color(rgb(MUTED)).child(tr("Allow screenshots and screen recording of this app. Applies to all accounts on this device.")))
            .when(!self.capture.error.is_empty(), |view| {
                view.child(div().text_size(px(design::FONT_BODY)).text_color(rgb(0xb91c1c)).child(tr_message(&self.capture.error)))
            })
    }

    pub(super) fn change_capture_preference(
        &mut self,
        prevent: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.job.is_some()
            || !self.opened
            || !self.shows_app_settings()
            || self.capture.confirming
            || self.capture.prevent == prevent
        {
            return;
        }
        let result = (|| -> Result<()> {
            self.capture
                .store
                .as_ref()
                .context("Capture settings are unavailable")?;
            let revision = self
                .capture
                .revision
                .checked_add(1)
                .context("Capture preference revision exhausted")?;
            screen_capture::apply(window, prevent)?;
            self.capture.prevent = prevent;
            self.capture.revision = revision;
            if !prevent {
                if let Err(error) = self
                    .capture
                    .store
                    .as_ref()
                    .context("Capture settings are unavailable")?
                    .save(false)
                {
                    let rollback = screen_capture::apply(window, true);
                    if rollback.is_ok() {
                        self.capture.prevent = true;
                    }
                    return Err(match rollback {
                        Ok(()) => error,
                        Err(rollback) => error.context(trf!(
                            "Previous capture preference could not be restored: {rollback:#}"
                        )),
                    });
                }
                return Ok(());
            }
            self.capture.confirming = true;
            self.show_capture_confirmation(window, cx);
            self.capture.task = Some(cx.spawn_in(window, async move |weak, cx| {
                Timer::after(Duration::from_secs(10)).await;
                let _ = weak.update_in(cx, |this, window, cx| {
                    if this.capture.confirming && this.capture.revision == revision {
                        this.cancel_capture_confirmation(window, cx);
                    }
                });
            }));
            Ok(())
        })();
        self.capture.error = result
            .err()
            .map(|error| format!("Cannot change capture preference: {error:#}"))
            .unwrap_or_default();
        self.notify_folder_dialog(cx);
        cx.notify();
    }

    fn show_capture_confirmation(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let weak = cx.entity().downgrade();
        let focus = self.capture.focus.clone();
        window.open_dialog(cx, move |dialog, _, _| {
            let accept = weak.clone();let cancel = weak.clone();let click = weak.clone();
            dialog.title(tr("Can you still see this window?")).keyboard(false).close_button(false).overlay_closable(false)
                .w(px(520.)).child(div().key_context("HarborCaptureConfirmation").track_focus(&focus)
                    .flex().flex_col().gap(px(design::SPACE_4))
                    .on_action(move |_: &ConfirmCapture, window, cx| {if let Err(error)=accept.update(cx,|this,cx|this.confirm_capture_preference(window,cx)){eprintln!("Capture confirmation view closed: {error}");}})
                    .on_action(move |_: &CancelCapture, window, cx| {if let Err(error)=cancel.update(cx,|this,cx|this.cancel_capture_confirmation(window,cx)){eprintln!("Capture confirmation view closed: {error}");}})
                    .child(tr("Select OK within 10 seconds to keep screenshot protection. Otherwise screenshots will be allowed again."))
                    .child(primary_action("confirm-capture-visible",tr("OK")).on_click(move |_,window,cx|{if let Err(error)=click.update(cx,|this,cx|this.confirm_capture_preference(window,cx)){eprintln!("Capture confirmation view closed: {error}");}})))
                .footer(|_,_,_,_|Vec::<gpui::AnyElement>::new())
        });
        self.capture.focus.focus(window);
    }

    pub(super) fn confirm_capture_preference(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !self.capture.confirming {
            return;
        }
        match self
            .capture
            .store
            .as_ref()
            .context("Capture settings are unavailable")
            .and_then(|store| store.save(true))
        {
            Ok(()) => {
                self.capture.confirming = false;
                self.capture.task = None;
                window.close_dialog(cx);
                self.settings_focus.focus(window);
            }
            Err(error) => {
                self.cancel_capture_confirmation(window, cx);
                let rollback = std::mem::take(&mut self.capture.error);
                self.capture.error = format!("Cannot save capture preference: {error:#}{rollback}");
            }
        }
        self.notify_folder_dialog(cx);
        cx.notify();
    }

    pub(super) fn cancel_capture_confirmation(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !self.capture.confirming {
            return;
        }
        self.capture.confirming = false;
        self.capture.task = None;
        match screen_capture::apply(window, false) {
            Ok(()) => self.capture.prevent = false,
            Err(error) => {
                self.capture.error = format!(" Capture protection could not be reverted: {error:#}")
            }
        };
        window.close_dialog(cx);
        self.settings_focus.focus(window);
        self.notify_folder_dialog(cx);
        cx.notify();
    }
}
