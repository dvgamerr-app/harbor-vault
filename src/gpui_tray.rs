//! Tray preferences in App preferences and what the tray menu does.
use super::*;
use harbor_vault::locale::{tr, tr_message};
use harbor_vault::tray::{self, Options, Tray};

pub(super) struct TrayUi {
    /// The shared application settings path; `None` when it cannot be resolved.
    path: Option<PathBuf>,
    options: Options,
    icon: Option<Tray>,
    start_at_login: bool,
    /// Exit was chosen; the next close request must not hide the window.
    exiting: bool,
    pub(super) error: String,
}
impl TrayUi {
    pub(super) fn new(window: &Window) -> Self {
        let mut this = Self {
            path: None,
            options: Options::default(),
            icon: None,
            start_at_login: false,
            exiting: false,
            error: String::new(),
        };
        let loaded = (|| -> Result<()> {
            let path = harbor_vault::window_state::application_path()?;
            this.options = tray::load(&path)?;
            this.path = Some(path);
            if this.options.needs_tray() {
                let icon = this.icon.insert(Tray::start(window)?);
                if this.options.hotkey
                    && let Err(error) = icon.set_hotkey(true)
                {
                    this.error = format!("{error:#}");
                }
            }
            Ok(())
        })();
        if let Err(error) = loaded {
            this.error = format!("Tray is unavailable: {error:#}");
        }
        this
    }

    /// Public keys the SSH agent may list before the vault is opened.
    pub(super) fn known_keys(&mut self) -> Vec<Vec<u8>> {
        let Some(path) = self.path.as_ref().filter(|_| self.options.ssh_agent) else {
            return Vec::new();
        };
        agent::load_known(path).unwrap_or_else(|error| {
            self.error = format!("SSH agent: {error:#}");
            Vec::new()
        })
    }

    pub(super) fn remember_keys(&mut self, known: &[Vec<u8>]) {
        if let Some(path) = &self.path
            && let Err(error) = agent::save_known(path, known)
        {
            self.error = format!("SSH agent: {error:#}");
        }
    }

    /// Applies "start to tray" once, after the window has its saved placement.
    pub(super) fn hide_at_start(&self) {
        if self.options.start_to_tray
            && let Some(icon) = &self.icon
        {
            icon.hide();
        }
    }

    /// Handles a close request; true when the window went to the tray instead.
    pub(super) fn hide_on_close(&mut self) -> bool {
        !self.exiting
            && (self.options.close_to_tray || self.options.ssh_agent)
            && self.icon.as_ref().is_some_and(Tray::hide)
    }

    pub(super) fn is_exiting(&self) -> bool {
        self.exiting
    }

    /// Finishes a close request: an exit that was refused must show why.
    pub(super) fn finish_close(&mut self, closing: bool) {
        if closing {
            // Removes the icon before the application ends.
            self.icon = None;
        } else if std::mem::take(&mut self.exiting)
            && let Some(icon) = &self.icon
        {
            icon.reveal();
        }
    }

    /// Whether the SSH agent was left on.
    pub(super) fn keeps_agent(&self) -> bool {
        self.options.ssh_agent
    }

    pub(super) fn keep_agent(&mut self, enabled: bool, window: &Window) -> Result<()> {
        let options = Options {
            ssh_agent: enabled,
            ..self.options
        };
        self.change(options, window)
    }

    pub(super) fn ssh_prompt(&self) -> agent::Prompt {
        self.options.ssh_prompt
    }

    pub(super) fn keep_ssh_prompt(&mut self, prompt: agent::Prompt, window: &Window) -> Result<()> {
        let options = Options {
            ssh_prompt: prompt,
            ..self.options
        };
        self.change(options, window)
    }

    pub(super) fn reveal_hidden(&self) {
        if let Some(icon) = &self.icon {
            icon.reveal_hidden();
        }
    }

    pub(super) fn notify(&self, text: &str) {
        if let Some(icon) = &self.icon {
            icon.notify(text);
        }
    }

    pub(super) fn refresh_start_at_login(&mut self) {
        match tray::starts_at_login() {
            Ok(enabled) => self.start_at_login = enabled,
            Err(error) => self.error = format!("{error:#}"),
        }
    }

    fn change(&mut self, options: Options, window: &Window) -> Result<()> {
        let path = self
            .path
            .as_ref()
            .context("Tray settings are unavailable")?;
        // The icon comes first, so a setting is never saved that cannot work.
        let created = if options.needs_tray() && self.icon.is_none() {
            Some(Tray::start(window)?)
        } else {
            None
        };
        let icon = created.as_ref().or(self.icon.as_ref());
        let rebind = options.hotkey != self.options.hotkey;
        if rebind && let Some(icon) = icon {
            icon.set_hotkey(options.hotkey)?;
        }
        if let Err(error) = tray::save(path, options) {
            if rebind && let Some(icon) = icon {
                icon.set_hotkey(self.options.hotkey)?;
            }
            return Err(error);
        }
        self.options = options;
        if !options.needs_tray() {
            self.icon = None;
        } else if created.is_some() {
            self.icon = created;
        }
        Ok(())
    }
}

impl VaultUi {
    pub(super) fn poll_tray(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(icon) = &self.tray.icon else {
            return;
        };
        icon.set_unlocked(self.opened);
        if self.tray.options.minimize_to_tray {
            icon.hide_if_minimized();
        }
        let lock = icon.take_lock();
        let search = icon.take_search();
        if icon.take_exit() {
            self.tray.exiting = true;
            if let Err(error) = icon.request_close() {
                self.tray.exiting = false;
                self.tray.error = format!("{error:#}");
                icon.reveal();
                cx.notify();
            }
        }
        if lock && self.opened {
            self.lock_by_user(window, cx);
        }
        if search {
            self.run_shortcut(Shortcut::Search, window, cx);
        }
    }

    /// The switch of the global shortcut, for the list of shortcuts.
    pub(super) fn hotkey_setting(&self, cx: &mut Context<Self>) -> impl IntoElement {
        Checkbox::new("global-shortcut")
            .h(px(32.))
            .items_center()
            .label(tr("Open Harbor Vault from any program with Ctrl+Alt+H"))
            .checked(self.tray.options.hotkey)
            .on_click(cx.listener(|this, checked: &bool, window, cx| {
                let options = Options {
                    hotkey: *checked,
                    ..this.tray.options
                };
                this.change_tray_options(options, window, cx)
            }))
    }

    fn change_tray_options(
        &mut self,
        options: Options,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.tray.error = self
            .tray
            .change(options, window)
            .err()
            .map(|error| format!("Cannot change tray preference: {error:#}"))
            .unwrap_or_default();
        self.notify_folder_dialog(cx);
        cx.notify();
    }

    fn change_start_at_login(&mut self, enabled: bool, cx: &mut Context<Self>) {
        self.tray.error = tray::set_start_at_login(enabled)
            .err()
            .map(|error| format!("{error:#}"))
            .unwrap_or_default();
        self.tray.refresh_start_at_login();
        self.notify_folder_dialog(cx);
        cx.notify();
    }

    pub(super) fn tray_settings(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let options = self.tray.options;
        let checkbox = |id: &'static str, label: &'static str, checked: bool| {
            Checkbox::new(id)
                .h(px(32.))
                .items_center()
                .label(label)
                .checked(checked)
        };
        div()
            .flex()
            .flex_col()
            .gap(px(design::SPACE_2))
            .child(
                checkbox(
                    "minimize-to-tray",
                    tr("Minimize to tray"),
                    options.minimize_to_tray,
                )
                .on_click(cx.listener(move |this, checked: &bool, window, cx| {
                    let options = Options {
                        minimize_to_tray: *checked,
                        ..this.tray.options
                    };
                    this.change_tray_options(options, window, cx)
                })),
            )
            .child(
                checkbox("close-to-tray", tr("Close to tray"), options.close_to_tray).on_click(
                    cx.listener(move |this, checked: &bool, window, cx| {
                        let options = Options {
                            close_to_tray: *checked,
                            ..this.tray.options
                        };
                        this.change_tray_options(options, window, cx)
                    }),
                ),
            )
            .child(
                checkbox("start-to-tray", tr("Start to tray"), options.start_to_tray).on_click(
                    cx.listener(move |this, checked: &bool, window, cx| {
                        let options = Options {
                            start_to_tray: *checked,
                            ..this.tray.options
                        };
                        this.change_tray_options(options, window, cx)
                    }),
                ),
            )
            .child(
                checkbox(
                    "start-at-login",
                    tr("Start automatically on login"),
                    self.tray.start_at_login,
                )
                .on_click(cx.listener(|this, checked: &bool, _, cx| {
                    this.change_start_at_login(*checked, cx)
                })),
            )
            .child(
                div()
                    .text_size(px(design::FONT_BODY))
                    .text_color(rgb(MUTED))
                    .child(tr("Applies to all accounts on this device.")),
            )
            .when(!self.tray.error.is_empty(), |view| {
                view.child(
                    div()
                        .text_size(px(design::FONT_BODY))
                        .text_color(rgb(0xb91c1c))
                        .child(tr_message(&self.tray.error)),
                )
            })
    }
}
