//! The small window in the corner of the screen where the user approves a request by another
//! program. The vault window stays where it is, also when it is hidden in the tray.
use super::*;
use gpui::{Pixels, point};

const WIDTH: f32 = 380.;

struct ApprovalWindow {
    ui: Entity<VaultUi>,
    /// The content height that the window was last fitted to.
    fitted: std::rc::Rc<std::cell::Cell<Pixels>>,
}
impl Render for ApprovalWindow {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let page = self.ui.update(cx, |ui, cx| ui.approval_content(cx));
        let fitted = self.fitted.clone();
        div()
            .size_full()
            .bg(rgb(0xffffff))
            .text_color(rgb(design::HEADING))
            .text_size(px(design::FONT_BODY))
            .flex()
            .flex_col()
            .on_children_prepainted(move |children, window, cx| {
                let Some(content) = children.first() else {
                    return;
                };
                if fitted.replace(content.size.height) != content.size.height {
                    fit(content.size.height, window, cx);
                }
            })
            .children(page)
    }
}

#[cfg(target_os = "windows")]
fn fit(height: Pixels, window: &Window, cx: &mut App) {
    let handle = match harbor_vault::window_placement::native_handle(window) {
        Ok(handle) => handle as usize,
        Err(error) => return eprintln!("Cannot place the approval window: {error:#}"),
    };
    // Resizing sends window messages, which must not arrive while the window is being drawn.
    cx.spawn(async move |_| {
        if let Err(error) =
            harbor_vault::window_placement::dock_bottom_right(handle, WIDTH, height.into())
        {
            eprintln!("Cannot place the approval window: {error:#}");
        }
    })
    .detach();
}
#[cfg(not(target_os = "windows"))]
fn fit(height: Pixels, window: &mut Window, _: &mut App) {
    window.resize(size(px(WIDTH), height));
}

impl VaultUi {
    /// Asks the user about the pending request.
    pub(super) fn open_approval(&mut self, cx: &mut Context<Self>) {
        self.ssh_dialog_open = true;
        self.ssh_shown = Instant::now();
        let ui = cx.entity();
        // Opening a window draws it at once, which reads this view.
        cx.defer(move |cx| {
            if !ui.read(cx).ssh_dialog_open {
                return;
            }
            let opened = Self::open_approval_window(&ui, cx);
            ui.update(cx, |this, cx| {
                match opened {
                    Ok(window) => this.approval_window = Some(window),
                    Err(error) => {
                        this.error = format!("Cannot ask for approval: {error:#}");
                        this.decline_pending(cx);
                    }
                }
                cx.notify();
            });
        });
    }

    fn open_approval_window(ui: &Entity<Self>, cx: &mut App) -> Result<gpui::AnyWindowHandle> {
        let screen = cx
            .primary_display()
            .context("No connected display is available")?
            .bounds();
        let size = size(px(WIDTH), px(300.));
        let origin = screen.bottom_right() - point(size.width + px(16.), size.height + px(64.));
        let ui = ui.clone();
        let handle = cx.open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(Bounds::new(origin, size))),
                kind: gpui::WindowKind::PopUp,
                titlebar: None,
                is_movable: false,
                is_resizable: false,
                is_minimizable: false,
                ..Default::default()
            },
            move |window, cx| {
                #[cfg(target_os = "windows")]
                if let Err(error) =
                    harbor_vault::screen_capture::apply(window, ui.read(cx).capture.prevent)
                {
                    eprintln!("Cannot protect the approval window: {error:#}");
                }
                ui.read(cx).ssh_focus.clone().focus(window);
                window.activate_window();
                let closing = ui.clone();
                window.on_window_should_close(cx, move |_, cx| {
                    closing.update(cx, |this, cx| this.decline_pending(cx));
                    true
                });
                let view = cx.new(|cx| {
                    cx.observe(&ui, |_, _, cx| cx.notify()).detach();
                    ApprovalWindow {
                        ui,
                        fitted: Default::default(),
                    }
                });
                cx.new(|cx| Root::new(view, window, cx))
            },
        )?;
        Ok(handle.into())
    }

    /// Closes the approval window, whatever the answer was.
    pub(super) fn leave_approval(&mut self, cx: &mut Context<Self>) {
        self.ssh_dialog_open = false;
        #[cfg(target_os = "windows")]
        self.passkey.leave();
        if let Some(window) = self.approval_window.take() {
            cx.defer(move |cx| {
                // The user may have closed the window already.
                let _ = window.update(cx, |_, window, _| window.remove_window());
            });
        }
    }

    fn decline_pending(&mut self, cx: &mut Context<Self>) {
        if self.pending_approval.is_some() {
            self.answer_approval(false, cx);
        } else {
            #[cfg(target_os = "windows")]
            self.answer_passkey(false, cx);
        }
    }

    fn approval_content(&self, cx: &mut Context<Self>) -> Option<gpui::AnyElement> {
        if !self.opened {
            return None;
        }
        if let Some(approval) = &self.pending_approval {
            return Some(self.ssh_approval_page(approval, cx).into_any_element());
        }
        self.passkey_page(cx)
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
        answer: fn(&mut Self, bool, &mut Context<Self>),
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        div()
            .id("ssh-approval")
            .key_context("HarborSshApproval")
            .on_action(cx.listener(move |this, _: &DeclineSsh, _, cx| {
                answer(this, false, cx);
                cx.stop_propagation();
            }))
            .flex_none()
            .w_full()
            .p(px(design::SPACE_4))
            .border_1()
            .border_color(rgb(LINE))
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
                    .child(
                        action("ssh-decline", "Decline")
                            .flex_1()
                            .on_click(cx.listener(move |this, _, _, cx| answer(this, false, cx))),
                    )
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
                            .bg(rgb(design::BRAND))
                            .hover(|style| style.bg(rgb(design::NAV_SELECTED)))
                            .text_color(rgb(0xffffff))
                            .child("Approve")
                            .on_click(cx.listener(move |this, _, _, cx| {
                                // Ignores a key already being pressed when the window appeared.
                                if this.ssh_shown.elapsed() > Duration::from_millis(500) {
                                    answer(this, true, cx);
                                }
                            })),
                    ),
            )
    }
}
