//! Window shortcuts of the Bitwarden desktop menus.
use super::*;
use harbor_vault::locale::tr;
use harbor_vault::row_copy::Field as CopyField;

const MAIN: &str = if cfg!(target_os = "macos") {
    "Cmd"
} else {
    "Ctrl"
};

/// What the shortcuts page lists; `Main` stands for Ctrl, or Cmd on macOS.
const LIST: [(&str, &[(&str, &str)]); 3] = [
    (
        "Find and copy",
        &[
            ("Main+F", "Search the vault"),
            ("↓", "Go from the search to the first item"),
            ("Enter", "Open the first item found, or the marked one"),
            ("Main+U", "Copy the username of the open or marked item"),
            ("Main+P", "Copy the password of the open or marked item"),
            (
                "Main+T",
                "Copy the verification code of the open or marked item",
            ),
            ("Space", "Select the marked item"),
            ("Esc", "Close the open item"),
        ],
    ),
    (
        "Add an item",
        &[
            ("Main+N", "New login"),
            ("Main+Shift+C", "New card"),
            ("Main+Shift+I", "New identity"),
            ("Main+Shift+S", "New secure note"),
            ("Main+Shift+K", "New SSH key"),
        ],
    ),
    (
        "Application",
        &[
            ("Ctrl+L", "Lock now"),
            ("Main+G", "Open the generator"),
            ("Main+,", "Open settings"),
            ("Main++ / Main+- / Main+0", "Zoom in, out or back"),
            ("F1", "Show this list"),
        ],
    ),
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Shortcut {
    LockAll,
    New(Kind),
    Search,
    Generator,
    Settings,
    Copy(CopyField),
    Zoom(Option<i8>),
    AlwaysOnTop,
    Help,
}

impl Shortcut {
    pub(super) fn of(keystroke: &gpui::Keystroke) -> Option<Self> {
        let modifiers = keystroke.modifiers;
        if keystroke.key == "f1" && modifiers == gpui::Modifiers::default() {
            return Some(Self::Help);
        }
        if !modifiers.secondary()
            || modifiers.alt
            || modifiers.function
            || modifiers.control && modifiers.platform
        {
            // Ctrl+L also locks on macOS, where the other shortcuts use Cmd.
            return (keystroke.key == "l" && modifiers == gpui::Modifiers::control())
                .then_some(Self::LockAll);
        }
        Some(match (modifiers.shift, key_name(keystroke)) {
            (false, "l") => Self::LockAll,
            (false, "n") | (true, "l") => Self::New(Kind::Login),
            (true, "c") => Self::New(Kind::Card),
            (true, "i") => Self::New(Kind::Identity),
            (true, "s") => Self::New(Kind::Note),
            (true, "k") => Self::New(Kind::Ssh),
            (false, "f") => Self::Search,
            (false, "g") => Self::Generator,
            (false, ",") => Self::Settings,
            (false, "u") => Self::Copy(CopyField::Username),
            (false, "p") => Self::Copy(CopyField::Password),
            (false, "t") => Self::Copy(CopyField::Totp),
            (_, "=" | "+") => Self::Zoom(Some(1)),
            (_, "-" | "_") => Self::Zoom(Some(-1)),
            (false, "0") => Self::Zoom(None),
            (true, "t") if cfg!(target_os = "windows") => Self::AlwaysOnTop,
            _ => return None,
        })
    }
}

/// The key as US keyboards name it. Letters always are; layouts such as Thai give the digits and
/// signs other names.
fn key_name(keystroke: &gpui::Keystroke) -> &str {
    #[cfg(target_os = "windows")]
    if !keystroke.key.is_ascii() {
        use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
            GetKeyState, VK_0, VK_OEM_COMMA, VK_OEM_MINUS, VK_OEM_PLUS,
        };
        let pressed = [
            (VK_0, "0"),
            (VK_OEM_PLUS, "="),
            (VK_OEM_MINUS, "-"),
            (VK_OEM_COMMA, ","),
        ]
        .into_iter()
        // SAFETY: Reads the state of a key; a negative value means that it is down.
        .find(|(key, _)| unsafe { GetKeyState(i32::from(*key)) } < 0);
        if let Some((_, name)) = pressed {
            return name;
        }
    }
    &keystroke.key
}

impl VaultUi {
    /// Runs a shortcut; false leaves the keystroke to the focused control.
    pub(super) fn run_shortcut(
        &mut self,
        shortcut: Shortcut,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        if shortcut == Shortcut::LockAll {
            // A half-finished sign-in has nothing to lock, only entries to lose.
            let signing_in = self.auth_route != AuthRoute::Credentials || self.login_step.is_some();
            if self.opened || self.job.is_some() || !signing_in {
                self.lock_all(window, cx);
            }
            return true;
        }
        match shortcut {
            Shortcut::Zoom(by) => {
                self.change_zoom(by, window, cx);
                return true;
            }
            Shortcut::AlwaysOnTop => {
                self.change_appearance(
                    |saved| saved.always_on_top = !saved.always_on_top,
                    window,
                    cx,
                );
                return true;
            }
            _ => {}
        }
        if !self.opened
            || self.pending_approval.is_some()
            || self.ssh_dialog_open
            || window.has_active_dialog(cx)
        {
            return false;
        }
        match shortcut {
            Shortcut::LockAll | Shortcut::Zoom(_) | Shortcut::AlwaysOnTop => {}
            Shortcut::New(kind) => {
                if self.job.is_none()
                    && self.vault_directory.shows_type(kind)
                    && self.creation_options.allows_kind(kind)
                    && self.show_vault_page(window, cx)
                {
                    self.begin_edit(Item::new(kind), window, cx);
                }
            }
            Shortcut::Search => {
                // Either way, typing starts a new search.
                if self.page == "Vault" {
                    self.search.update(cx, |state, cx| state.focus(window, cx));
                    window.dispatch_action(Box::new(gpui_component::input::SelectAll), cx);
                } else if self.show_vault_page(window, cx) {
                    // The field is not drawn yet, so its text cannot be selected.
                    self.search.update(cx, |state, cx| {
                        state.set_value("", window, cx);
                        state.focus(window, cx);
                    });
                    self.apply_search(Zeroizing::new(String::new()), cx);
                }
            }
            Shortcut::Help => self.show_shortcuts(window, cx),
            Shortcut::Generator => self.open_tool("Generator", window, cx),
            Shortcut::Settings => self.open_tool("Settings", window, cx),
            Shortcut::Copy(field) => {
                if self.editor.is_none()
                    // The marked row counts while the keyboard is in the list, even when another
                    // item is open beside it.
                    && let Some(id) = self
                        .item_cursor
                        .clone()
                        .filter(|_| self.item_list_focus.contains_focused(window, cx))
                        .or_else(|| self.selected.clone())
                {
                    let account = self
                        .backend
                        .as_ref()
                        .and_then(|backend| backend.selected_account());
                    self.begin_row_copy(&id, field, &account, self.row_copy_generation, window, cx);
                }
            }
        }
        cx.notify();
        true
    }

    /// The list of shortcuts on the settings page.
    pub(super) fn shortcuts_panel(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let row = |keys: String, label: &'static str| {
            div()
                .flex()
                .items_center()
                .gap(px(design::SPACE_4))
                .child(div().flex_1().min_w_0().child(tr(label)))
                .child(
                    div()
                        .flex_none()
                        .px(px(design::SPACE_2))
                        .py(px(design::SPACE_1))
                        .rounded(px(design::CONTROL_RADIUS))
                        .border_1()
                        .border_color(rgb(LINE))
                        .text_size(px(design::FONT_CAPTION))
                        .child(keys),
                )
        };
        let panel = div().flex().flex_col().gap(px(design::SPACE_6));
        #[cfg(target_os = "windows")]
        let panel = panel.child(self.hotkey_setting(cx));
        #[cfg(not(target_os = "windows"))]
        let _ = cx;
        panel.children(LIST.map(|(title, keys)| {
            div()
                .flex()
                .flex_col()
                .gap(px(design::SPACE_2))
                .child(
                    div()
                        .text_size(px(design::FONT_SECTION))
                        .font_weight(gpui::FontWeight::SEMIBOLD)
                        .child(tr(title)),
                )
                .children(
                    keys.iter()
                        .map(|(keys, label)| row(keys.replace("Main", MAIN), label)),
                )
                .when(
                    cfg!(target_os = "windows") && title == "Application",
                    |el| el.child(row("Ctrl+Shift+T".into(), "Keep the window on top")),
                )
        }))
    }

    fn show_vault_page(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        if !self.navigate(cx) {
            return false;
        }
        if self.page != "Vault" {
            self.page = "Vault";
            self.folder_in_view = None;
            self.reset_folder_options(window, cx);
            self.select_item(None);
        }
        true
    }

    /// Locks the open vault and every other unlocked account on this device.
    pub(super) fn lock_all(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.lock_by_user(window, cx);
        let locked = self.account_sessions.lock_all();
        self.expire_inactive(locked, cx);
    }
}
