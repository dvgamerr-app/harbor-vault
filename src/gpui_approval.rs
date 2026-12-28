//! The page where the user approves a request by another program. While it is open, the vault
//! window shrinks into the corner of its display.
use super::*;
use harbor_vault::locale::tr;

const WIDTH: f32 = 440.;

#[cfg(any(target_os = "windows", target_os = "macos"))]
fn in_background(cx: &mut App, change: impl FnOnce() -> Result<()> + 'static) {
    // Moving the window sends it messages, which must not arrive while it is being updated.
    cx.spawn(async move |_| {
        if let Err(error) = change() {
            eprintln!("Cannot place the approval window: {error:#}");
        }
    })
    .detach();
}

impl VaultUi {
    /// Asks the user about the pending request.
    pub(super) fn open_approval(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.ssh_dialog_open = true;
        self.ssh_shown = Instant::now();
        self.ssh_return_focus = window.focused(cx);
        self.ssh_focus.focus(window);
        #[cfg(any(target_os = "windows", target_os = "macos"))]
        match harbor_vault::window_placement::Docked::new(window) {
            Ok(docked) => {
                self.approval_dock = Some(docked.clone());
                self.approval_height.set(px(0.));
                in_background(cx, move || docked.open(px(WIDTH).into()));
            }
            Err(error) => {
                self.error = format!("{error:#}");
                #[cfg(target_os = "windows")]
                self.tray.reveal_hidden();
                window.activate_window();
            }
        }
        #[cfg(not(any(target_os = "windows", target_os = "macos")))]
        window.activate_window();
        cx.notify();
    }

    /// Returns from the approval page to what it covered, whatever the answer was.
    pub(super) fn leave_approval(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.ssh_dialog_open = false;
        if let Some(focus) = self.ssh_return_focus.take() {
            focus.focus(window);
        }
        #[cfg(any(target_os = "windows", target_os = "macos"))]
        {
            self.passkey.leave();
            if let Some(docked) = self.approval_dock.take() {
                in_background(cx, move || docked.restore());
            }
        }
        cx.notify();
    }

    pub(super) fn decline_pending(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.pending_approval.is_some() {
            self.answer_approval(false, window, cx);
        } else {
            #[cfg(any(target_os = "windows", target_os = "macos"))]
            self.answer_passkey(false, window, cx);
        }
    }

    /// The page that replaces the vault while a request waits for an answer.
    pub(super) fn approval_content(&self, cx: &mut Context<Self>) -> Option<gpui::AnyElement> {
        if !self.opened {
            return None;
        }
        let page = if let Some(approval) = &self.pending_approval {
            self.ssh_approval_page(approval, cx).into_any_element()
        } else {
            self.passkey_page(cx)?
        };
        let view = div()
            .size_full()
            .bg(surface())
            .flex()
            .flex_col()
            .items_center();
        #[cfg(any(target_os = "windows", target_os = "macos"))]
        let view = view.when_some(self.approval_dock.clone(), |view, docked| {
            let fitted = self.approval_height.clone();
            view.on_children_prepainted(move |children, _, cx| {
                let Some(content) = children.first() else {
                    return;
                };
                let height = content.size.height;
                if fitted.replace(height) != height {
                    let docked = docked.clone();
                    in_background(cx, move || docked.fit(px(WIDTH).into(), height.into()));
                }
            })
        });
        Some(
            view.child(page)
                .id("approval")
                .overflow_y_scroll()
                .into_any_element(),
        )
    }

    #[expect(clippy::too_many_arguments, reason = "one page with two callers")]
    pub(super) fn approval_page(
        &self,
        icon: gpui_component::Icon,
        title: &'static str,
        subject: String,
        details: Vec<(&'static str, String)>,
        choices: Option<gpui::AnyElement>,
        note: String,
        answer: fn(&mut Self, bool, &mut Window, &mut Context<Self>),
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        div()
            .id("ssh-approval")
            .key_context("HarborSshApproval")
            .on_action(cx.listener(move |this, _: &DeclineSsh, window, cx| {
                answer(this, false, window, cx);
                cx.stop_propagation();
            }))
            .flex_none()
            .w(px(WIDTH))
            .p(px(design::SPACE_4))
            .flex()
            .flex_col()
            .gap(px(design::SPACE_3))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(design::SPACE_3))
                    .child(
                        div()
                            .size(px(36.))
                            .flex_none()
                            .rounded(px(design::CONTROL_RADIUS))
                            .bg(rgb(design::BRAND_SOFT))
                            .text_color(rgb(design::BRAND))
                            .flex()
                            .items_center()
                            .justify_center()
                            .child(icon.size(px(20.))),
                    )
                    .child(
                        div()
                            .min_w_0()
                            .child(
                                div()
                                    .text_size(px(design::FONT_SECTION))
                                    .font_weight(gpui::FontWeight::SEMIBOLD)
                                    .child(title),
                            )
                            .child(
                                div()
                                    .truncate()
                                    .text_size(px(design::FONT_CAPTION))
                                    .text_color(rgb(MUTED))
                                    .child(subject),
                            ),
                    ),
            )
            .children(details.into_iter().map(|(label, value)| {
                div()
                    .min_w_0()
                    .child(
                        div()
                            .text_size(px(design::FONT_CAPTION))
                            .text_color(rgb(MUTED))
                            .child(label),
                    )
                    .child(value)
            }))
            .children(choices)
            .child(
                div()
                    .text_size(px(design::FONT_CAPTION))
                    .text_color(rgb(MUTED))
                    .child(note),
            )
            .child(
                div()
                    .flex()
                    .gap(px(design::SPACE_3))
                    .child(action("ssh-decline", tr("Decline")).flex_1().on_click(
                        cx.listener(move |this, _, window, cx| answer(this, false, window, cx)),
                    ))
                    .child(
                        // A plain element, since Button does not accept a focus handle.
                        div()
                            .id("ssh-approve")
                            .track_focus(&self.ssh_focus)
                            .flex_1()
                            .h(px(design::CONTROL_HEIGHT))
                            .flex()
                            .items_center()
                            .justify_center()
                            .rounded(px(design::CONTROL_RADIUS))
                            .border_2()
                            .border_color(rgb(design::BRAND))
                            .focus(|style| style.border_color(rgb(design::NAV)))
                            .bg(fill(design::BRAND))
                            .hover(|style| style.bg(fill(design::NAV_SELECTED)))
                            .text_color(rgb(0xffffff))
                            .child(tr("Approve"))
                            .on_click(cx.listener(move |this, _, window, cx| {
                                // Ignores a key already being pressed when the window appeared.
                                if this.ssh_shown.elapsed() > Duration::from_millis(500) {
                                    answer(this, true, window, cx);
                                }
                            })),
                    ),
            )
    }
}
