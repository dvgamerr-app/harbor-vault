//! Settings page: preferences, vault import and export, and program information.
use super::*;

const TABS: [(&str, &str); 6] = [
    ("Security", "icons/lock.svg"),
    ("Account preferences", "icons/nav-person.svg"),
    ("App preferences", "icons/nav-settings.svg"),
    ("Import data", "icons/nav-import.svg"),
    ("Export vault", "icons/nav-export.svg"),
    ("About", "icons/info.svg"),
];
const APP: usize = 2;
const IMPORT: usize = 3;
const EXPORT: usize = 4;
const ABOUT: usize = 5;

impl VaultUi {
    pub(super) fn show_settings(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.settings_tab = 0;
        #[cfg(target_os = "windows")]
        self.tray.refresh_start_at_login();
        self.reset_timeout_controls(window, cx);
        self.quick.invalidate();
        self.settings_focus.focus(window);
    }

    #[cfg(target_os = "windows")]
    pub(super) fn shows_app_settings(&self) -> bool {
        self.page == "Settings" && self.settings_tab == APP
    }

    fn change_settings_tab(&mut self, index: usize, window: &mut Window, cx: &mut Context<Self>) {
        if !self.opened
            || index == self.settings_tab
            // A file operation keeps its form until it ends or is cancelled.
            || self.transfer_mode.is_some()
                && (self.job.is_some() || self.transfer_picker.is_some())
        {
            return;
        }
        self.settings_tab = index;
        self.error.clear();
        self.settings_focus.focus(window);
        match index {
            IMPORT => self.begin_transfer(TransferMode::Import, window, cx),
            EXPORT => self.begin_transfer(TransferMode::Export, window, cx),
            _ if self.transfer_mode.take().is_some() => self.finish_transfer(window, cx),
            _ => {}
        }
        cx.notify();
    }

    pub(super) fn settings_page(&self, cx: &mut Context<Self>) -> gpui::AnyElement {
        let (title, _) = TABS[self.settings_tab];
        div()
            .size_full()
            .flex()
            .gap(px(design::SPACE_6))
            .child(self.settings_tabs(cx))
            .child(
                div()
                    .id(("settings-panel", self.settings_tab))
                    .flex_1()
                    .min_w_0()
                    .h_full()
                    .overflow_y_scroll()
                    .child(
                        div()
                            .max_w(px(720.))
                            .p(px(design::SPACE_6))
                            .rounded(px(design::PANEL_RADIUS))
                            .border_1()
                            .border_color(rgb(LINE))
                            .flex()
                            .flex_col()
                            .gap(px(design::SPACE_6))
                            .child(
                                div()
                                    .text_size(px(design::FONT_SUBHEADING))
                                    .font_weight(gpui::FontWeight::SEMIBOLD)
                                    .child(title),
                            )
                            .child(match self.settings_tab {
                                IMPORT | EXPORT => self.transfer_view(cx).into_any_element(),
                                ABOUT => self.about_panel(cx).into_any_element(),
                                _ => self.preferences_panel(cx).into_any_element(),
                            }),
                    ),
            )
            .into_any_element()
    }

    fn settings_tabs(&self, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .id("settings-tabs")
            .track_focus(&self.settings_focus)
            .on_key_down(cx.listener(|this, event: &gpui::KeyDownEvent, window, cx| {
                if event.keystroke.modifiers != gpui::Modifiers::default() || event.is_held {
                    return;
                }
                let last = TABS.len() - 1;
                let index = match event.keystroke.key.as_str() {
                    "down" => (this.settings_tab + 1) % TABS.len(),
                    "up" => (this.settings_tab + last) % TABS.len(),
                    "home" => 0,
                    "end" => last,
                    _ => return,
                };
                cx.stop_propagation();
                this.change_settings_tab(index, window, cx);
            }))
            .w(px(220.))
            .flex_none()
            .flex()
            .flex_col()
            .gap(px(design::SPACE_1))
            .children(TABS.into_iter().enumerate().map(|(index, (label, icon))| {
                let selected = self.settings_tab == index;
                div()
                    .id(("settings-tab", index))
                    .h(px(design::CONTROL_HEIGHT))
                    .px(px(design::SPACE_3))
                    .rounded(px(design::CONTROL_RADIUS))
                    .flex()
                    .items_center()
                    .gap(px(design::SPACE_3))
                    .cursor_pointer()
                    .text_color(rgb(design::BODY))
                    .map(|el| {
                        if selected {
                            el.bg(rgb(design::BRAND_SOFT))
                                .text_color(rgb(design::BRAND))
                                .font_weight(gpui::FontWeight::SEMIBOLD)
                        } else {
                            el.hover(|style| style.bg(rgb(design::BACKGROUND)))
                        }
                    })
                    .child(gpui_component::Icon::default().path(icon).size(px(18.)))
                    .child(if index == ABOUT && self.update.available() {
                        "About · Update available"
                    } else {
                        label
                    })
                    .on_click(cx.listener(move |this, _, window, cx| {
                        this.change_settings_tab(index, window, cx)
                    }))
            }))
    }

    fn preferences_panel(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let panel = div().flex().flex_col().gap(px(design::SPACE_4));
        let panel = match self.settings_tab {
            0 => panel.child(div().text_size(px(design::FONT_SECTION)).font_weight(gpui::FontWeight::SEMIBOLD).child("Session timeout"))
                .child(self.timeout_settings(cx))
                .when(self.remote, |view| view.child(self.quick_unlock_settings(cx)))
                .child(detail("STORAGE", if self.remote { "Server account · encrypted local cache and HTTPS sync".into() } else { self.path.display().to_string() }))
                .when(self.remote, |view| view.child(action("review-login-requests", "Review login requests")
                    .disabled(self.job.is_some()).on_click(cx.listener(|this, _, _, cx| this.load_login_approval(cx))))),
            1 => panel.child(div().flex().flex_col().gap(px(design::SPACE_2))
                .child(field_label("Clear clipboard").on_mouse_down(gpui::MouseButton::Left, {
                    let state = self.clipboard_choice.clone(); move |_, window, cx| state.update(cx, |state, cx| state.focus(window, cx))
                }))
                .child(select_input(&self.clipboard_choice).w_full().disabled(self.job.is_some()))
                .child(div().text_size(px(design::FONT_BODY)).text_color(rgb(MUTED)).child("Clear copied values after this interval. Applies to future copies on this device; Lock also clears a value that still belongs to this app.")))
                .child(div().flex().flex_col().gap(px(design::SPACE_2))
                    .child(Checkbox::new("minimize-on-copy").h(px(32.)).items_center().label("Minimize when copying to clipboard").checked(self.minimize_on_copy)
                        .disabled(self.job.is_some()).on_click(cx.listener(|this, checked, window, cx| {
                            this.save_clipboard_options(clipboard::Options { delay: this.clipboard_delay, minimize_on_copy: *checked }, window, cx);
                        })))
                    .child(div().text_size(px(design::FONT_BODY)).text_color(rgb(MUTED)).child("Minimize application when copying an item's data to the clipboard.")))
                .child(self.row_copy_preference(cx)),
            _ => panel.child(div().text_size(px(design::FONT_SECTION)).font_weight(gpui::FontWeight::SEMIBOLD).child("SSH agent"))
                .child(detail("STATUS", self.agent_status.clone()))
                .child(action("toggle-ssh", if self.agent.lock().expect("Agent state poisoned").enabled { "Disable SSH agent" } else { "Enable SSH agent" })
                    .disabled(self.job.is_some()).on_click(cx.listener(|this, _, window, cx| {
                        let enabled = this.agent.lock().expect("Agent state poisoned").enabled; this.set_agent_enabled(!enabled, window, cx);
                    })))
                .child(detail("AGENT ENDPOINT", agent::endpoint()))
                .child("Ed25519, RSA and ECDSA · ask before every signature · 60 second approval window. Lock or a vault operation removes keys and cancels pending approvals.")
                .child("SSH asks you to unlock a locked vault. While the agent is on, closing the window keeps the app in the tray; choose Exit there to quit.")
        };
        // Browser registration status belongs to app settings, not to every page.
        let panel = panel.when(self.settings_tab == APP, |panel| {
            panel.child(detail(
                "BROWSER INTEGRATION",
                if self.browser_notice.is_empty() {
                    #[cfg(target_os = "windows")]
                    {
                        if self.browser_registration.is_some() {
                            "Connecting to supported browsers…".to_owned()
                        } else {
                            "Connected to supported browsers.".to_owned()
                        }
                    }
                    #[cfg(not(target_os = "windows"))]
                    {
                        "Browser connection is available on Windows.".to_owned()
                    }
                } else {
                    self.browser_notice.clone()
                },
            ))
        });
        #[cfg(target_os = "windows")]
        let panel = panel.when(self.settings_tab == APP, |panel| {
            panel
                .child(self.tray_settings(cx))
                .child(self.capture_settings(cx))
        });
        panel
    }

    fn about_panel(&self, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .flex()
            .flex_col()
            .gap(px(design::SPACE_4))
                .child("An independent native password manager.")
                .child(self.update_section(cx))
                .child("Interface based on the Bitwarden Desktop design and source components. Inter is licensed under the SIL Open Font License.")
                .child(div().text_color(rgb(MUTED)).child("Manage local and server vaults, organize items, generate passwords, and import or export vault data."))
    }
}
