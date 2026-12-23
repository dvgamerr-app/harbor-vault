use chrono::Datelike;
use harbor_vault::{
    agent, design, document_date, server,
    structured::{Card, Details},
    vault,
};

use anyhow::{Context, Result};
use eframe::egui::{self, Color32, RichText};
use std::{
    path::PathBuf,
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};
use tokio::sync::mpsc;
use vault::{Item, Kind};
use zeroize::Zeroize;

const INK: Color32 = Color32::from_rgb(15, 23, 43);
const MUTED: Color32 = Color32::from_rgb(98, 116, 142);
const ACCENT: Color32 = Color32::from_rgb(23, 93, 220);
const PAPER: Color32 = Color32::WHITE;
const NAV: Color32 = Color32::from_rgb(22, 36, 85);
const AUTO_LOCK: Duration = Duration::from_secs(300);

struct VaultApp {
    path: PathBuf,
    unlocked: Option<vault::Unlocked>,
    master: String,
    confirmation: String,
    exists: bool,
    error: String,
    status: String,
    section: String,
    search: String,
    search_applied: String,
    search_deadline: Option<Instant>,
    search_cache: std::cell::RefCell<harbor_vault::advanced_search::Cache>,
    selected: Option<String>,
    editor: Option<Item>,
    document_dates: std::collections::HashMap<(String, &'static str), document_date::DateDraft>,
    reveal: bool,
    revealed_fields: std::collections::HashSet<&'static str>,
    revealed_custom_fields: std::collections::HashSet<usize>,
    shared: agent::Shared,
    approvals: mpsc::Receiver<agent::Approval>,
    pending: Option<agent::Approval>,
    last_input: Instant,
    generator: String,
    length: usize,
    screenshot: Option<PathBuf>,
    frames: usize,
    screenshot_sent: bool,
    _lock: Option<std::fs::File>,
    demo: bool,
    remote: Option<server::Session>,
    server_job: Option<std::sync::mpsc::Receiver<ServerResult>>,
    account_mode: bool,
    server_choice: String,
    server_url: String,
    email: String,
    otp: String,
    device: String,
    server_edit: Option<Item>,
    confirm_sign_out: bool,
    reprompt: String,
    verifying_item: bool,
    verification_cancelled: bool,
}
struct ServerResult {
    session: Option<server::Session>,
    result: Result<()>,
}

pub(super) fn run(options: harbor_vault::launch::PreviewOptions) -> Result<()> {
    let harbor_vault::launch::PreviewOptions { demo, screenshot } = options;
    let path = vault::path()?;
    let lock = if screenshot.is_none() && !demo {
        use fs2::FileExt;
        let file = std::fs::OpenOptions::new()
            .create(true)
            .truncate(false)
            .read(true)
            .write(true)
            .open(path.with_extension("lock"))?;
        file.try_lock_exclusive()
            .context("Another Harbor Vault window is already open")?;
        Some(file)
    } else {
        None
    };
    let mut viewport = egui::ViewportBuilder::default()
        .with_inner_size([1180.0, 780.0])
        .with_min_inner_size([1180.0, 680.0])
        .with_title("Harbor Vault / reference");
    if screenshot.is_some() {
        viewport = viewport.with_active(false);
        #[cfg(windows)]
        {
            viewport = viewport.with_window_level(egui::WindowLevel::AlwaysOnBottom);
        }
    }
    let mut options = eframe::NativeOptions {
        viewport,
        renderer: eframe::Renderer::Glow,
        ..Default::default()
    };
    #[cfg(target_os = "macos")]
    if screenshot.is_some() {
        use winit::platform::macos::EventLoopBuilderExtMacOS;
        options.event_loop_builder = Some(Box::new(|builder| {
            builder.with_activate_ignoring_other_apps(false);
        }));
    }
    #[cfg(not(target_os = "macos"))]
    let _ = &mut options;
    eframe::run_native(
        "Harbor Vault",
        options,
        Box::new(move |cc| {
            design::configure_egui(&cc.egui_ctx);
            let (tx, rx) = mpsc::channel(8);
            let shared = Arc::new(Mutex::new(agent::State::default()));
            // Screen capture and sample previews never expose an SSH endpoint.
            if screenshot.is_none() && !demo {
                agent::spawn(shared.clone(), tx);
            }
            let device = if demo || screenshot.is_some() {
                String::new()
            } else {
                server::device_id()?
            };
            let mut app = VaultApp {
                exists: path.exists(),
                path,
                unlocked: None,
                master: String::new(),
                confirmation: String::new(),
                error: String::new(),
                status: String::new(),
                section: "All items".into(),
                search: String::new(),
                search_applied: String::new(),
                search_deadline: None,
                search_cache: Default::default(),
                selected: None,
                editor: None,
                document_dates: Default::default(),
                reveal: false,
                revealed_fields: Default::default(),
                revealed_custom_fields: Default::default(),
                shared,
                approvals: rx,
                pending: None,
                last_input: Instant::now(),
                generator: vault::password(24),
                length: 24,
                screenshot,
                frames: 0,
                screenshot_sent: false,
                _lock: lock,
                demo,
                remote: None,
                server_job: None,
                account_mode: true,
                server_choice: "Bitwarden US".into(),
                server_url: String::new(),
                email: String::new(),
                otp: String::new(),
                device,
                server_edit: None,
                confirm_sign_out: false,
                reprompt: String::new(),
                verifying_item: false,
                verification_cancelled: false,
            };
            if demo {
                app.load_demo()?;
            }
            Ok(Box::new(app))
        }),
    )
    .map_err(|e| anyhow::anyhow!("{e}"))
}
impl VaultApp {
    fn refresh_display(&mut self) {
        self.revealed_custom_fields.clear();
        if let Some(session) = &self.remote {
            let data = session.display_contents();
            if let Some(opened) = &mut self.unlocked {
                opened.data = data;
            } else {
                self.unlocked = Some(vault::ephemeral(data));
            }
        }
    }

    fn select_item(&mut self, id: Option<String>) {
        if self.selected != id {
            self.reprompt.zeroize();
            self.status.clear();
            if self.verifying_item {
                self.verification_cancelled = true;
            }
        }
        if let Some(session) = &mut self.remote {
            session.select_item(id.as_deref());
        }
        self.selected = id;
        self.reveal = false;
        self.revealed_fields.clear();
        self.revealed_custom_fields.clear();
        self.refresh_display();
    }

    fn item_access(&self, id: &str) -> server::ItemAccess {
        if let Some(session) = &self.remote {
            session.item_access(id)
        } else if (!self.account_mode || self.demo)
            && self
                .unlocked
                .as_ref()
                .is_some_and(|v| v.data.items.iter().any(|i| i.id == id))
        {
            server::ItemAccess::Allowed
        } else {
            server::ItemAccess::Denied
        }
    }

    fn custom_field_details(&mut self, ui: &mut egui::Ui, item: &Item) {
        use harbor_vault::custom_fields::FieldType;
        let fields = match self
            .remote
            .as_ref()
            .map(|session| session.custom_fields(&item.id))
            .unwrap_or_else(|| Ok(item.custom_fields.clone().unwrap_or_default()))
        {
            Ok(fields) => fields,
            Err(error) => {
                ui.colored_label(Color32::RED, format!("Custom fields: {error:#}"));
                return;
            }
        };
        if !fields.is_empty() {
            ui.add_space(design::SPACE_3);
            ui.heading("Custom fields");
        }
        for (index, custom) in fields.iter().enumerate() {
            ui.push_id(("custom-field", index), |ui| {
                if custom.kind == FieldType::Unsupported {
                    ui.label("Unsupported custom field retained in the encrypted record.");
                    return;
                }
                let hidden = custom.kind == FieldType::Hidden;
                let mut revealed = self.revealed_custom_fields.contains(&index);
                match custom.kind {
                    FieldType::Boolean => {
                        let mut checked = custom.checked();
                        ui.add_enabled(false, egui::Checkbox::new(&mut checked, &custom.name));
                    }
                    FieldType::Linked => {
                        ui.label(format!("Linked: {}", custom.name));
                        ui.label(custom.linked_label(item.kind));
                    }
                    _ => {
                        ui.label(&custom.name);
                        let value = if hidden && !revealed {
                            if custom.value.as_ref().is_some_and(|value| value.is_empty()) {
                                ""
                            } else {
                                "••••••••"
                            }
                        } else {
                            custom.value.as_deref().unwrap_or_default()
                        };
                        ui.add(
                            egui::Label::new(if hidden {
                                RichText::new(value).monospace()
                            } else {
                                RichText::new(value)
                            })
                            .wrap(),
                        );
                    }
                }
                ui.horizontal_wrapped(|ui| {
                    if hidden
                        && custom.can_copy()
                        && ui
                            .checkbox(&mut revealed, format!("Show {}", custom.name))
                            .changed()
                        && self.can_reveal(&item.id)
                    {
                        if revealed {
                            self.revealed_custom_fields.insert(index);
                        } else {
                            self.revealed_custom_fields.remove(&index);
                        }
                    }
                    if custom.can_copy() && ui.button(format!("Copy {}", custom.name)).clicked() {
                        let result = if self.item_access(&item.id) != server::ItemAccess::Allowed {
                            Err(anyhow::anyhow!("Verify or unlock this item first"))
                        } else {
                            self.remote
                                .as_ref()
                                .map(|session| session.custom_fields(&item.id))
                                .unwrap_or_else(|| {
                                    Ok(item.custom_fields.clone().unwrap_or_default())
                                })
                        }
                        .and_then(|fields| {
                            let field =
                                fields.get(index).context("Custom field no longer exists")?;
                            anyhow::ensure!(field.can_copy(), "This custom field cannot be copied");
                            Ok(zeroize::Zeroizing::new(
                                field.value.clone().unwrap_or_default(),
                            ))
                        });
                        match result {
                            Ok(value) => ui.ctx().copy_text(value.to_string()),
                            Err(error) => self.error = format!("{error:#}"),
                        }
                    }
                });
                ui.add_space(design::SPACE_3);
            });
        }
    }

    fn can_reveal(&self, id: &str) -> bool {
        if let Some(session) = &self.remote {
            session.permits_sensitive_access(id)
        } else {
            self.item_access(id) == server::ItemAccess::Allowed
        }
    }

    fn can_edit(&self, id: &str) -> bool {
        if let Some(session) = &self.remote {
            session.permits_edit(id)
        } else {
            self.item_access(id) == server::ItemAccess::Allowed
        }
    }

    fn can_change_trash(&self, id: &str) -> bool {
        self.remote.as_ref().map_or_else(
            || self.item_access(id) == server::ItemAccess::Allowed,
            |session| session.permits_trash_change(id),
        )
    }

    fn reprompt_form(&mut self, ui: &mut egui::Ui, id: &str) {
        ui.heading("Verify your master password");
        ui.label("This item requires verification before it can be opened.");
        input_label(ui, "Master password");
        ui.add(text_input(&mut self.reprompt).password(true));
        if ui
            .add_enabled(self.server_job.is_none(), egui::Button::new("Verify"))
            .clicked()
        {
            let password = zeroize::Zeroizing::new(std::mem::take(&mut self.reprompt));
            let id = id.to_owned();
            self.verifying_item = true;
            self.verification_cancelled = false;
            self.start_server(move |session| session.verify_item(&id, &password));
            self.status = "Verifying master password…".into();
        }
        if ui
            .button(if self.editor.is_some() {
                "Discard draft"
            } else {
                "Cancel"
            })
            .clicked()
        {
            self.editor = None;
            self.select_item(None);
        }
    }

    fn start_server(
        &mut self,
        operation: impl FnOnce(&mut server::Session) -> Result<()> + Send + 'static,
    ) {
        let Some(mut session) = self.remote.take() else {
            return;
        };
        session.clear_search_cache();
        self.sync_agent();
        let (tx, rx) = std::sync::mpsc::channel();
        self.server_job = Some(rx);
        self.status = "Contacting server…".into();
        std::thread::spawn(move || {
            let result = operation(&mut session);
            let _ = tx.send(ServerResult {
                session: Some(session),
                result,
            });
        });
    }
    fn poll_server(&mut self, ctx: &egui::Context) {
        let Some(rx) = self.server_job.as_ref() else {
            return;
        };
        ctx.request_repaint_after(Duration::from_millis(100));
        let received = match rx.try_recv() {
            Ok(value) => value,
            Err(std::sync::mpsc::TryRecvError::Empty) => return,
            Err(_) => ServerResult {
                session: None,
                result: Err(anyhow::anyhow!("Server worker stopped; sign in again")),
            },
        };
        self.server_job = None;
        self.remote = received.session;
        let verified = std::mem::take(&mut self.verifying_item);
        let cancelled = std::mem::take(&mut self.verification_cancelled);
        if cancelled && let Some(session) = &mut self.remote {
            session.clear_item_verification();
        }
        self.refresh_display();
        self.sync_agent();
        if cancelled {
            self.error.clear();
            self.status = "Verification cancelled.".into();
            return;
        }
        if let Err(e) = received.result {
            self.error = format!("{e:#}");
            self.status.clear();
            if let Some(edit) = self.server_edit.take() {
                self.editor = Some(edit);
            }
            return;
        }
        self.server_edit = None;
        if let Some(remote) = self.remote.as_ref() {
            let data = remote.display_contents();
            if let Some(vault) = self.unlocked.as_mut() {
                vault.data = data;
            } else {
                self.unlocked = Some(vault::ephemeral(data));
            }
            self.status = if verified {
                "Item verified.".into()
            } else if remote.is_cached_unlock() {
                "Saved server vault unlocked locally. Sync to check for changes.".into()
            } else {
                format!(
                    "Server vault synced · {} items · {} unsupported or organization items not shown",
                    remote.data().items.len(),
                    remote.skipped
                )
            };
            self.error.clear();
            if !self.selected.as_ref().is_some_and(|id| {
                self.unlocked
                    .as_ref()
                    .is_some_and(|v| v.data.items.iter().any(|item| &item.id == id))
            }) {
                self.select_item(None);
            }
            self.last_input = Instant::now();
        }
    }
    fn open_account(&mut self, saved: bool) {
        if self.demo || self.screenshot.is_some() {
            self.error = "Server accounts are unavailable in sample previews.".into();
            return;
        }
        if self.server_job.is_some() || self.remote.is_some() {
            return;
        }
        let address = if self.server_choice == "Self-hosted" {
            self.server_url.clone()
        } else {
            self.server_choice.clone()
        };
        let email = self.email.clone();
        let password = zeroize::Zeroizing::new(std::mem::take(&mut self.master));
        let otp = zeroize::Zeroizing::new(std::mem::take(&mut self.otp));
        let device = self.device.clone();
        let base = self.path.clone();
        let (tx, rx) = std::sync::mpsc::channel();
        self.server_job = Some(rx);
        self.status = if saved {
            "Unlocking saved vault…"
        } else {
            "Signing in securely…"
        }
        .into();
        self.error.clear();
        std::thread::spawn(move || {
            let result = if saved {
                server::Session::unlock_saved(&base, &address, &email, &password)
            } else {
                server::Session::login(&address, &email, &password, &otp, &device).and_then(
                    |mut session| {
                        session.enable_cache(&base)?;
                        Ok(session)
                    },
                )
            };
            let value = match result {
                Ok(session) => ServerResult {
                    session: Some(session),
                    result: Ok(()),
                },
                Err(error) => ServerResult {
                    session: None,
                    result: Err(error),
                },
            };
            let _ = tx.send(value);
        });
    }

    fn server_login(&mut self, ui: &mut egui::Ui) {
        ui.add_space(design::SPACE_8);
        ui.heading("Connect your existing account");
        ui.label("Use Bitwarden or your self-hosted Vaultwarden server.");
        egui::ComboBox::from_label("Server")
            .selected_text(&self.server_choice)
            .show_ui(ui, |ui| {
                for name in ["Bitwarden US", "Bitwarden EU", "Self-hosted"] {
                    ui.selectable_value(&mut self.server_choice, name.into(), name);
                }
            });
        ui.add_enabled_ui(
            self.server_job.is_none() && !self.demo && self.screenshot.is_none(),
            |ui| {
                if self.server_choice == "Self-hosted" {
                    input_label(ui, "Server address (https://vault.example.com)");
                    ui.add(text_input(&mut self.server_url));
                }
                input_label(ui, "Email");
                ui.add(text_input(&mut self.email));
                input_label(ui, "Master password");
                ui.add(text_input(&mut self.master).password(true));
                input_label(ui, "Authenticator code (if enabled)");
                ui.add(text_input(&mut self.otp).password(true));
                if ui
                    .add_sized(
                        [420., 40.],
                        egui::Button::new(RichText::new("Sign in and sync").color(Color32::WHITE))
                            .fill(ACCENT),
                    )
                    .clicked()
                {
                    self.open_account(false);
                }
                if ui.button("Unlock saved vault").clicked() {
                    self.open_account(true);
                }
            },
        );
        ui.add_space(design::SPACE_4);
        ui.label("Your master password stays on this device. Only encrypted vault fields are sent to the server.");
        ui.label("Personal vault: password login, optional authenticator code, sync and login/note/Ed25519 key editing.");
        ui.label("Lock or five minutes of inactivity clears memory and retains an encrypted cache. Unlock saved vault works locally after a successful online sign-in. Sign out removes the saved account.");
        ui.label("Organization items, SSO, other two-step providers and OS passkey integration are not available yet.");
        if self.server_job.is_some() {
            ui.spinner();
            if ui.button("Cancel sign in").clicked() {
                self.lock();
            }
        }
    }
    fn load_demo(&mut self) -> Result<()> {
        let mut unlocked = vault::create("temporary-preview-only")?;
        for (kind, name, user, uri, folder) in [
            (
                Kind::Login,
                "Personal email",
                "alex@example.test",
                "https://mail.example.test",
                "Personal",
            ),
            (
                Kind::Login,
                "Cloud console",
                "alex@example.test",
                "https://cloud.example.test",
                "Work",
            ),
            (Kind::Note, "Recovery notes", "", "", "Personal"),
            (Kind::Card, "Travel card", "Alex Morgan", "", "Personal"),
            (
                Kind::Identity,
                "Personal profile",
                "Alex Morgan",
                "",
                "Personal",
            ),
        ] {
            let mut i = Item::new(kind);
            i.name = name.into();
            i.username = user.into();
            i.uri = uri.into();
            i.folder = folder.into();
            i.secret = "Sample data only".into();
            i.favorite = kind == Kind::Login;
            unlocked.data.items.push(i);
        }
        self.selected = unlocked.data.items.first().map(|i| i.id.clone());
        self.unlocked = Some(unlocked);
        Ok(())
    }
    fn sync_agent(&mut self) {
        let mut state = self.shared.lock().expect("Agent state poisoned");
        state.generation = state.generation.wrapping_add(1);
        state.remembered.clear();
        state.data = if self.demo {
            None
        } else {
            self.unlocked.as_ref().map(|v| vault::Contents {
                items: v
                    .data
                    .items
                    .iter()
                    .filter(|i| {
                        i.kind == Kind::Ssh
                            && !i.trash
                            && !i.archived
                            && agent::public_blob(&i.secret).is_ok()
                            && (!self.account_mode
                                || self.remote.as_ref().is_some_and(|session| {
                                    session.permits_unprompted_access(&i.id)
                                }))
                    })
                    .map(Item::without_transfer_metadata)
                    .collect(),
                folders: Vec::new(),
            })
        };
        if let Some(p) = self.pending.take() {
            let _ = p.reply.send(false);
        }
    }
    fn commit(&mut self, mut data: vault::Contents) -> Result<()> {
        self.search_cache.get_mut().clear();
        anyhow::ensure!(
            self.server_job.is_none(),
            "Wait for the server operation to finish"
        );
        if self.remote.is_some() {
            self.server_edit = data
                .items
                .iter()
                .find(|i| {
                    self.unlocked.as_ref().is_some_and(|v| {
                        v.data
                            .items
                            .iter()
                            .find(|old| old.id == i.id)
                            .is_none_or(|old| old != *i)
                    })
                })
                .cloned();
            let item = self
                .server_edit
                .as_ref()
                .context("No changed server item")?
                .clone();
            self.start_server(move |session| session.save(item));
            return Ok(());
        }
        anyhow::ensure!(
            !self.account_mode || self.demo,
            "Server session is unavailable; sign in again"
        );
        let v = self.unlocked.as_mut().context("Unlock the vault first")?;
        harbor_vault::vault_transfer::prepare_update(&v.data, &mut data, chrono::Utc::now())?;
        let old = std::mem::replace(&mut v.data, data);
        if !self.demo
            && let Err(e) = vault::save(&self.path, v)
        {
            v.data = old;
            return Err(e);
        }
        self.sync_agent();
        self.status = if self.demo {
            "Preview changes are temporary".into()
        } else {
            "Encrypted vault saved".into()
        };
        Ok(())
    }
    fn lock(&mut self) {
        self.search_cache.get_mut().clear();
        self.search_deadline = None;
        self.search.zeroize();
        self.search_applied.zeroize();
        let server_session = self.account_mode && !self.demo;
        self.remote = None;
        self.confirm_sign_out = false;
        self.reprompt.zeroize();
        self.verifying_item = false;
        self.verification_cancelled = false;
        self.server_job = None;
        self.server_edit = None;
        self.otp.zeroize();
        self.unlocked = None;
        self.editor = None;
        self.document_dates.clear();
        self.reveal = false;
        self.revealed_fields.clear();
        self.revealed_custom_fields.clear();
        self.master.zeroize();
        self.confirmation.zeroize();
        self.generator.zeroize();
        self.selected = None;
        self.sync_agent();
        self.status = if server_session {
            "Server vault locked. Unlock the saved vault with your master password, or sign in online. SSH signing is unavailable."
        } else {
            "Vault locked. SSH signing is unavailable."
        }
        .into();
    }
    fn open_vault(&mut self) -> Result<()> {
        let v = if self.exists {
            vault::load(&self.path, &self.master)?
        } else {
            anyhow::ensure!(self.master == self.confirmation, "Passwords do not match");
            let v = vault::create(&self.master)?;
            vault::save(&self.path, &v)?;
            v
        };
        self.unlocked = Some(v);
        self.exists = true;
        self.account_mode = false;
        self.master.zeroize();
        self.confirmation.zeroize();
        self.error.clear();
        self.last_input = Instant::now();
        self.sync_agent();
        Ok(())
    }
    fn outcome(&mut self, result: Result<()>) {
        if let Err(e) = result {
            self.error = format!("{e:#}");
        } else {
            self.error.clear();
        }
    }
    fn sidebar(&mut self, ui: &mut egui::Ui) {
        egui::Panel::left("navigation")
            .exact_size(260.0)
            .resizable(false)
            .frame(egui::Frame::new().fill(NAV).inner_margin(12))
            .show(ui, |ui| {
                egui::ScrollArea::vertical().show(ui, |ui| {
                    ui.visuals_mut().override_text_color = Some(Color32::from_rgb(221, 230, 237));
                    ui.add_space(design::SPACE_4);
                    ui.label(
                        RichText::new("Harbor Vault")
                            .size(design::FONT_HEADING)
                            .strong()
                            .color(Color32::WHITE),
                    );
                    ui.label(
                        RichText::new("PASSWORD MANAGER")
                            .size(design::FONT_CAPTION)
                            .color(Color32::from_rgb(135, 160, 177)),
                    );
                    ui.add_space(design::SPACE_8);
                    ui.label(
                        RichText::new("VAULTS")
                            .size(design::FONT_CAPTION)
                            .color(Color32::from_rgb(135, 160, 177)),
                    );
                    for (icon, label) in [
                        ("A", "All items"),
                        ("*", "Favorites"),
                        ("L", "Logins"),
                        (">_", "SSH keys"),
                        ("P", "Passkeys"),
                        ("N", "Secure notes"),
                        ("C", "Cards"),
                        ("I", "Identities"),
                        ("B", "Bank accounts"),
                        ("ID", "Licenses"),
                        ("PP", "Passports"),
                        ("□", "Archive"),
                        ("×", "Trash"),
                    ] {
                        let count = self
                            .unlocked
                            .as_ref()
                            .map(|v| {
                                v.data
                                    .items
                                    .iter()
                                    .filter(|i| self.matches(i, label))
                                    .count()
                            })
                            .unwrap_or(0);
                        let text = format!("{icon}   {label}   {count}");
                        let selected = self.section == label;
                        if ui
                            .add_sized(
                                [236.0, 36.0],
                                egui::Button::new(RichText::new(text).size(design::FONT_BODY))
                                    .fill(if selected {
                                        design::color(design::NAV_SELECTED)
                                    } else {
                                        NAV
                                    })
                                    .stroke(egui::Stroke::NONE),
                            )
                            .clicked()
                        {
                            self.section = label.into();
                            self.select_item(None);
                        }
                    }
                    ui.add_space(design::SPACE_6);
                    ui.separator();
                    ui.add_space(design::SPACE_3);
                    for (icon, label) in [("G", "Generator"), ("+", "Integrations"), ("?", "About")]
                    {
                        if ui
                            .add_sized(
                                [236.0, 36.0],
                                egui::Button::new(format!("{icon}   {label}"))
                                    .fill(NAV)
                                    .stroke(egui::Stroke::NONE),
                            )
                            .clicked()
                        {
                            self.section = label.into();
                            self.select_item(None);
                        }
                    }
                    ui.add_space(design::SPACE_6);
                });
            });
    }
    fn search_items(&self) -> Result<Vec<&Item>> {
        let candidates = self
            .unlocked
            .as_ref()
            .map(|vault| {
                vault
                    .data
                    .items
                    .iter()
                    .filter(|item| self.matches(item, &self.section))
                    .collect::<Vec<_>>()
            })
            .unwrap_or_default();
        let ids = candidates
            .iter()
            .map(|item| item.id.as_str())
            .collect::<Vec<_>>();
        let ranked = if let Some(session) = &self.remote {
            session.search(&self.search_applied, &ids)?
        } else if self.account_mode && !self.demo {
            harbor_vault::advanced_search::ranked(&self.search_applied, &candidates, |_| {
                anyhow::bail!("Search backend is busy")
            })?
        } else {
            self.search_cache
                .borrow_mut()
                .search(&self.search_applied, &ids, |id| {
                    let item = candidates
                        .iter()
                        .find(|item| item.id == id)
                        .context("Search item no longer exists")?;
                    harbor_vault::advanced_search::Document::local(item)
                })?
        };
        if let Some(ranked) = ranked {
            return Ok(ranked.into_iter().map(|index| candidates[index]).collect());
        }
        let query = harbor_vault::search::Query::new(&self.search_applied);
        candidates
            .into_iter()
            .try_fold(Vec::new(), |mut rows, item| {
                if query.matches(item, || {
                    if self.can_reveal(&item.id) {
                        if item.kind == Kind::Login
                            && item.username.is_empty()
                            && let Some(session) = &self.remote
                        {
                            session.login_subtitle(&item.id)
                        } else {
                            item.search_subtitle()
                        }
                    } else {
                        Ok(String::new())
                    }
                })? {
                    rows.push(item);
                }
                Ok(rows)
            })
    }

    fn matches(&self, i: &Item, section: &str) -> bool {
        if section == "Trash" {
            return i.trash;
        }
        if i.trash {
            return false;
        }
        if section == "Archive" {
            return i.archived;
        }
        if i.archived {
            return false;
        }
        match section {
            "All items" => true,
            "Favorites" => i.favorite,
            "Logins" => i.kind == Kind::Login,
            "SSH keys" => i.kind == Kind::Ssh,
            "Passkeys" => i.kind == Kind::Passkey,
            "Secure notes" => i.kind == Kind::Note,
            "Cards" => i.kind == Kind::Card,
            "Identities" => i.kind == Kind::Identity,
            "Bank accounts" => i.kind == Kind::BankAccount,
            "Licenses" => i.kind == Kind::DriversLicense,
            "Passports" => i.kind == Kind::Passport,
            _ => false,
        }
    }
    fn welcome(&mut self, ui: &mut egui::Ui) {
        ui.add_space(design::SPACE_6);
        ui.vertical_centered(|ui| {
            ui.label(RichText::new("Harbor Vault").size(design::FONT_TITLE).strong().color(INK));
            ui.label(RichText::new("Password Manager").color(MUTED));
            ui.add_space(design::SPACE_6);
            egui::ScrollArea::vertical().show(ui,|ui| {
                ui.with_layout(egui::Layout::top_down(egui::Align::Center), |ui| {
                    egui::Frame::new().fill(Color32::WHITE).stroke(egui::Stroke::new(1.,design::color(design::BORDER)))
                        .corner_radius(16).inner_margin(32).show(ui,|ui| {
                        ui.set_width(420.);
                        let previous_mode=self.account_mode;
                        ui.add_enabled_ui(self.server_job.is_none(),|ui| {ui.horizontal(|ui| {
                            ui.selectable_value(&mut self.account_mode,true,"Server account");
                            ui.selectable_value(&mut self.account_mode,false,"Local vault");
                        });});
                        if previous_mode!=self.account_mode {
                            self.status.clear();self.error.clear();
                            self.master.zeroize();self.confirmation.zeroize();self.otp.zeroize();
                        }
                        if self.account_mode { self.server_login(ui); } else {
                            ui.heading(if self.exists {"Unlock your vault"} else {"Create a local vault"});
                            input_label(ui,"Master password");
                            ui.add(text_input(&mut self.master).password(true).desired_width(420.));
                            if !self.exists {
                                input_label(ui,"Confirm master password");
                                ui.add(text_input(&mut self.confirmation).password(true).desired_width(420.));
                                ui.label(RichText::new("At least 12 characters. The password cannot be recovered.").size(design::FONT_CAPTION).color(MUTED));
                            }
                            if ui.add_sized([420.,40.],egui::Button::new(RichText::new(if self.exists {"Unlock vault"} else {"Create vault"}).color(Color32::WHITE)).fill(ACCENT)).clicked()
                                || ui.input(|i| i.key_pressed(egui::Key::Enter)) { let result=self.open_vault(); self.outcome(result); }
                        }
                    });
                });
            });
        });
    }
    fn integrations(&mut self, ui: &mut egui::Ui) {
        ui.add_space(design::SPACE_6);
        ui.heading("Integrations");
        ui.label(RichText::new("Use keys from your vault, with explicit approval.").color(MUTED));
        ui.add_space(design::SPACE_6);
        egui::Frame::new().fill(Color32::WHITE).corner_radius(10).inner_margin(24).show(ui,|ui|{
            ui.heading("SSH agent");
            let mut enabled=self.shared.lock().expect("Agent state poisoned").enabled;
            if ui.add_enabled(!self.demo && self.screenshot.is_none(),egui::Checkbox::new(&mut enabled,"Enable SSH agent")).changed() {
                self.shared.lock().expect("Agent state poisoned").enabled=enabled;self.sync_agent();
            }
            ui.label(self.shared.lock().expect("Agent state poisoned").status.clone());
            ui.label("Ed25519 · always ask before signing · 60 second approval window");
            ui.label(RichText::new("Locking removes keys from the agent. Forwarding, RSA and ECDSA are pending.").color(MUTED));
            ui.add_space(design::SPACE_3);
            ui.label("Agent endpoint");ui.code(agent::endpoint());
            #[cfg(windows)] ui.label("Windows OpenSSH uses this named pipe. If another agent owns it, this app reports the conflict.");
            #[cfg(unix)] ui.label(format!("Set SSH_AUTH_SOCK to {} in your shell.",agent::endpoint()));
            ui.label("Add the public key to your server, then use ssh normally. No private key file is required.");
        });
        ui.add_space(design::SPACE_6);
        egui::Frame::new().fill(Color32::WHITE).corner_radius(10).inner_margin(24).show(ui,|ui|{
            ui.heading("Passkeys");ui.colored_label(Color32::from_rgb(160,108,34),"OS PROVIDER NOT CONNECTED");
            ui.label("The Rust credential core creates ES256 credentials and signs assertions.");
            ui.label("Windows: packaged authenticator plugin and registration are still required.");
            ui.label("macOS: signed Credential Provider extension and entitlements are still required.");
            ui.label("Website passkey registration and sign-in do not work in this build.");
        });
        ui.add_space(design::SPACE_6);
        ui.heading("Server sync");
        if self.remote.is_some() {
            ui.label(format!("Connected as {}", self.email));
            if ui
                .add_enabled(self.server_job.is_none(), egui::Button::new("Sync now"))
                .clicked()
            {
                self.start_server(|session| session.sync());
            }
            if let Some(session) = &self.remote
                && session.skipped > 0
            {
                ui.label(format!(
                    "{} organization or unsupported items are not shown",
                    session.skipped
                ));
            }
        } else {
            ui.label("Choose Server account on the welcome screen for Bitwarden US/EU or your self-hosted Vaultwarden.");
        }
    }
    fn generator(&mut self, ui: &mut egui::Ui) {
        ui.add_space(design::SPACE_6);
        ui.heading("Password generator");
        ui.add_space(design::SPACE_6);
        ui.add(egui::Slider::new(&mut self.length, 16..=64).text("characters"));
        ui.add(
            text_input(&mut self.generator)
                .font(egui::TextStyle::Monospace)
                .desired_width(f32::INFINITY),
        );
        ui.horizontal(|ui| {
            if ui.button("Generate again").clicked() {
                self.generator = vault::password(self.length);
            }
            if ui.button("Copy password").clicked() {
                ui.ctx().copy_text(self.generator.clone());
                self.status = "Copied to clipboard. Clear it after use.".into();
            }
        });
        ui.label(RichText::new("Generated with the operating system random source.").color(MUTED));
    }
    fn library(&mut self, ui: &mut egui::Ui) {
        if self.selected.is_some() {
            egui::Panel::right("item-details").exact_size(380.).resizable(false).frame(egui::Frame::new().fill(design::color(design::BACKGROUND)).inner_margin(20)).show(ui,|ui|{
            if ui.button("Close").clicked() {self.select_item(None);}
            let item=self.unlocked.as_ref().and_then(|v|v.data.items.iter().find(|i|Some(&i.id)==self.selected.as_ref())).cloned();
            if let Some(item)=item {
                if self.server_job.is_some() {
                    ui.label("Working…");
                    if self.verifying_item && ui.button("Cancel verification").clicked() {
                        self.verification_cancelled=true;self.reprompt.zeroize();
                        if self.editor.is_none() {self.selected=None;}
                    }
                    return;
                }
                match self.item_access(&item.id) {server::ItemAccess::PasswordRequired=>{self.reprompt_form(ui,&item.id);return;},server::ItemAccess::Denied=>{ui.label("This item is missing or has an unsupported verification policy.");return;},server::ItemAccess::Allowed=>{}}
                let can_edit=self.can_edit(&item.id);let can_reveal=self.can_reveal(&item.id);
                ui.add_space(design::SPACE_4);
                ui.label(RichText::new(item.kind.label().to_uppercase()).size(design::FONT_CAPTION).color(ACCENT).strong());
                ui.add_space(design::SPACE_3);ui.label(RichText::new(&item.name).size(design::FONT_TITLE).strong());
                if matches!(item.kind,Kind::Card|Kind::Identity) && item.details.is_none() && can_reveal {ui.label("Legacy private value. This item keeps the earlier free-text format.");}
                ui.horizontal(|ui|{
                    if item.kind!=Kind::Passkey && ui.add_enabled(can_edit,egui::Button::new("Edit item")).clicked(){self.revealed_fields.clear();self.revealed_custom_fields.clear();self.editor=Some(item.clone());}
                    if ui.add_enabled(can_edit,egui::Button::new(if item.favorite {"* Favorited"}else{"* Favorite"})).clicked(){let mut data=self.unlocked.as_ref().expect("Vault is unlocked").data.clone();if let Some(i)=data.items.iter_mut().find(|i|i.id==item.id){i.favorite = !i.favorite;}let r=self.commit(data);self.outcome(r);}
                    if ui.add_enabled(self.can_change_trash(&item.id),egui::Button::new(if item.trash {"Restore"}else{"Move to trash"})).clicked(){let mut data=self.unlocked.as_ref().expect("Vault is unlocked").data.clone();if let Some(i)=data.items.iter_mut().find(|i|i.id==item.id){i.trash = !i.trash;}let r=self.commit(data);self.outcome(r);}
                });
                ui.add_space(design::SPACE_6);
                egui::ScrollArea::vertical().show(ui,|ui|{
                    egui::Frame::new().fill(Color32::WHITE).corner_radius(10).inner_margin(22).show(ui,|ui|{
                        ui.set_min_width((ui.available_width()-5.0).max(100.0));
                        if item.kind!=Kind::Note || !item.username.is_empty() {field(ui,if item.kind==Kind::Note {"LEGACY USERNAME / NAME"}else{"USERNAME / NAME"},&item.username,false);}
                        ui.add_space(design::SPACE_3);
                        if !can_reveal {ui.label("Password access is restricted by the server.");} else if item.kind==Kind::Ssh {
                            match agent::public_line(&item.secret,&item.name) {Ok(line)=>field(ui,"PUBLIC KEY",&line,false),Err(e)=>{ui.colored_label(Color32::RED,e.to_string());}}
                            ui.label("Private key stays inside your encrypted vault.");
                        } else if item.kind==Kind::Passkey {
                            field(ui,"RELYING PARTY",&item.uri,false);field(ui,"CREDENTIAL ID",&item.credential_id,false);
                            ui.label(format!("Signature counter: {}",item.counter));
                        } else if let Some(details)=&item.details {
                            let mut section="";
                            if details.kind()==Kind::Card {section="Card details";ui.heading(details.section_title(section));}
                            for descriptor in details.view_fields() {
                                let raw=zeroize::Zeroizing::new(details.copy_value(descriptor.key,chrono::Local::now().year()).expect("Known view field"));
                                if raw.is_empty() {continue;}
                                let value=zeroize::Zeroizing::new(details.display_value(descriptor.key,chrono::Local::now().year()).expect("Known view field"));
                                if value.is_empty() {continue;}
                                if section!=descriptor.section {section=descriptor.section;ui.add_space(design::SPACE_3);ui.heading(details.section_title(section));}
                                let mut revealed=self.revealed_fields.contains(descriptor.key);
                                ui.push_id(descriptor.key,|ui| {
                                    if descriptor.sensitive && ui.checkbox(&mut revealed,format!("Show {}",descriptor.label)).changed() {
                                        if revealed {self.revealed_fields.insert(descriptor.key);} else {self.revealed_fields.remove(descriptor.key);}
                                    }
                                    ui.label(RichText::new(descriptor.label).size(design::FONT_CAPTION).color(MUTED));
                                    ui.horizontal_wrapped(|ui| {
                                        ui.label(if descriptor.sensitive&&!revealed {"•".repeat(value.chars().count())} else {value.to_string()});
                                        if details.can_copy(descriptor.key) && ui.button("Copy").clicked()
                                            && let Some(raw)=details.copy_value(descriptor.key,chrono::Local::now().year()) {
                                            ui.ctx().copy_text(raw);
                                        }
                                    });
                                });
                                ui.add_space(design::SPACE_3);
                            }
                        } else if item.kind!=Kind::Note || !item.secret.is_empty() {
                            ui.horizontal(|ui|{ui.label(RichText::new(if item.kind==Kind::Note {"LEGACY PRIVATE VALUE"}else{"PASSWORD / SENSITIVE VALUE"}).size(design::FONT_CAPTION).color(MUTED));ui.checkbox(&mut self.reveal,"Show");});
                            field(ui,"",&item.secret,!self.reveal);
                        }
                        ui.add_space(design::SPACE_3);
                        if !item.uri.is_empty() && item.kind!=Kind::Passkey {field(ui,"WEBSITE / REFERENCE",&item.uri,false);}
                        if !item.folder.is_empty(){field(ui,"FOLDER",&item.folder,false);}
                        self.custom_field_details(ui,&item);
                        if !item.notes.is_empty(){field(ui,"NOTES",&item.notes,false);}
                    });
                    ui.add_space(design::SPACE_4);ui.label(RichText::new("Stored locally with authenticated encryption").size(design::FONT_CAPTION).color(MUTED));
                });
            } else {
                ui.add_space(100.0);ui.label(RichText::new("A place for everything private.").size(design::FONT_TITLE).strong());ui.label("Choose an item, or add your first one.");
                if self.section=="Passkeys" {ui.add_space(design::SPACE_4);ui.label("Passkeys are created by website registration requests.\nThe operating system provider is still pending in this build.");}
                else if ui.button("+ Add an item").clicked(){self.editor=Some(Item::new(Kind::Login));}
            }
        });
        }
        egui::CentralPanel::default()
            .frame(egui::Frame::new().fill(PAPER).inner_margin(32))
            .show(ui, |ui| {
                ui.label(
                    RichText::new(&self.section)
                        .size(design::FONT_HEADING)
                        .strong()
                        .color(INK),
                );
                ui.add_space(design::SPACE_6);
                egui::Frame::new()
                    .stroke(egui::Stroke::new(1., design::color(design::BORDER)))
                    .corner_radius(12)
                    .inner_margin(16)
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.horizontal(|ui| {
                            if ui
                                .add(
                                    text_input(&mut self.search)
                                        .hint_text("Search vault")
                                        .desired_width((ui.available_width() - 150.).max(120.)),
                                )
                                .changed()
                            {
                                self.search_deadline =
                                    Some(Instant::now() + Duration::from_millis(100));
                                ui.ctx().request_repaint_after(Duration::from_millis(100));
                            }
                            if ui
                                .add(
                                    egui::Button::new(
                                        RichText::new("+ Add item").color(Color32::WHITE),
                                    )
                                    .fill(ACCENT),
                                )
                                .clicked()
                            {
                                self.revealed_fields.clear();
                                self.revealed_custom_fields.clear();
                                self.editor = Some(Item::new(match self.section.as_str() {
                                    "SSH keys" => Kind::Ssh,
                                    "Secure notes" => Kind::Note,
                                    "Cards" => Kind::Card,
                                    "Identities" => Kind::Identity,
                                    "Bank accounts" => Kind::BankAccount,
                                    "Licenses" => Kind::DriversLicense,
                                    "Passports" => Kind::Passport,
                                    _ => Kind::Login,
                                }));
                            }
                        });
                        ui.separator();
                        let mut items = Vec::new();
                        let mut search_error = None;
                        match self.search_items() {
                            Err(error) => search_error = Some(format!("Search failed: {error:#}")),
                            Ok(rows) => {
                                for i in rows {
                                    items.push((
                                        i.id.clone(),
                                        i.name.clone(),
                                        i.kind,
                                        i.folder.clone(),
                                        i.favorite,
                                        if self.can_reveal(&i.id) {
                                            (if i.kind == Kind::Login
                                                && i.username.is_empty()
                                                && let Some(session) = &self.remote
                                            {
                                                session.login_subtitle(&i.id)
                                            } else {
                                                i.table_subtitle()
                                            })
                                            .unwrap_or_else(|error| {
                                                format!("Subtitle unavailable: {error}")
                                            })
                                        } else {
                                            String::new()
                                        },
                                    ));
                                }
                            }
                        }
                        if let Some(error) = &search_error {
                            ui.colored_label(egui::Color32::RED, error);
                        }
                        egui::ScrollArea::vertical().show(ui, |ui| {
                            let name_width = (ui.available_width() / 3. - 20.).max(80.);
                            egui::Grid::new("vault-table")
                                .num_columns(3)
                                .striped(true)
                                .min_col_width((ui.available_width() / 3. - 20.).max(80.))
                                .spacing([16., 12.])
                                .show(ui, |ui| {
                                    ui.strong("Name");
                                    ui.strong("Type");
                                    ui.strong("My folder");
                                    ui.end_row();
                                    for (id, name, kind, folder, favorite, subtitle) in &items {
                                        if table_item(ui, id, name, subtitle, *favorite, name_width)
                                            .clicked()
                                        {
                                            self.select_item(Some(id.clone()));
                                            self.reveal = false;
                                        }
                                        ui.label(kind.label());
                                        ui.label(if folder.is_empty() { "—" } else { folder });
                                        ui.end_row();
                                    }
                                });
                            if items.is_empty() && search_error.is_none() {
                                ui.add_space(design::SPACE_8);
                                ui.heading(if self.search_applied.is_empty() {
                                    "No items to display"
                                } else {
                                    "No results found"
                                });
                                ui.label("Add an item or choose another search or filter.");
                            }
                        });
                        ui.separator();
                        ui.label(RichText::new(format!("{} items", items.len())).color(MUTED));
                    });
            });
    }

    fn edit_window(&mut self, ctx: &egui::Context) {
        let active = self.editor.as_ref().map(|item| item.id.as_str());
        self.document_dates
            .retain(|(id, _), _| Some(id.as_str()) == active);
        if self.server_job.is_some() {
            return;
        }
        if let Some(id) = self.editor.as_ref().map(|item| item.id.clone())
            && self
                .remote
                .as_ref()
                .is_some_and(|session| session.data().items.iter().any(|item| item.id == id))
            && self.item_access(&id) != server::ItemAccess::Allowed
        {
            egui::Window::new("Verify before continuing this draft").collapsible(false).show(ctx,|ui|{
                if self.item_access(&id)==server::ItemAccess::PasswordRequired {self.reprompt_form(ui,&id);}
                else {ui.label("This item's verification policy is unsupported. The draft remains hidden.");if ui.button("Discard draft").clicked(){self.editor=None;self.select_item(None);}}
            });
            return;
        }
        let Some(mut item) = self.editor.take() else {
            return;
        };
        let hidden_secret = self.remote.is_some()
            && self
                .unlocked
                .as_ref()
                .is_some_and(|v| v.data.items.iter().any(|old| old.id == item.id))
            && !self.can_reveal(&item.id);
        let mut save = false;
        let mut cancel = false;
        egui::Window::new("Vault item")
            .id(egui::Id::unique("editor"))
            .collapsible(false)
            .resizable(true)
            .max_height((ctx.content_rect().height() - 80.).max(200.))
            .default_width(500.0)
            .show(ctx, |ui| {
                egui::ScrollArea::vertical()
                    .id_salt("editor-fields")
                    .max_height((ctx.content_rect().height() - 220.).max(120.))
                    .show(ui, |ui| {
                let previous_kind=item.kind;
                ui.add_enabled_ui(item.details.is_none() && self.remote.is_none(),|ui| {egui::ComboBox::from_label("Type")
                    .selected_text(item.kind.label())
                    .show_ui(ui, |ui| {
                        for kind in Kind::ALL.into_iter().filter(|k| *k != Kind::Passkey) {
                            ui.selectable_value(&mut item.kind, kind, kind.label());
                        }
                    });});
                if item.kind!=previous_kind {
                    item.details=Details::new(item.kind);
                    if let Some(details)=item.details.as_mut() {
                        let key=match item.kind {Kind::Card=>"cardholderName",Kind::BankAccount=>"bankName",Kind::Passport=>"givenName",_=>"firstName"};
                        details.set(key,item.username.clone()).expect("Primary structured field");
                    }
                }
                input_label(ui,"Name");
                ui.add(text_input(&mut item.name));
                if item.details.is_none() && (item.kind!=Kind::Note || !item.username.is_empty()) {
                    input_label(ui,if item.kind==Kind::Note {"Legacy username / label"}else{"Username / full name"});
                    ui.add(text_input(&mut item.username));
                }
                if hidden_secret {ui.label("The server hides this item’s private value. Saving metadata preserves it unchanged.");} else if let Some(details)=item.details.as_mut() {
                    let mut section="";
                    let mut detected_brand=None;
                    for descriptor in details.fields() {
                        if section!=descriptor.section {section=descriptor.section;ui.add_space(design::SPACE_4);ui.heading(section);}
                        ui.push_id(descriptor.key,|ui| {
                            if let Some(labels)=document_date::labels(descriptor.key) {
                                let value=details.value_mut(descriptor.key).expect("Known date field");
                                let draft=self.document_dates.entry((item.id.clone(),descriptor.key)).or_insert_with(||document_date::DateDraft::new(value));
                                document_date_group(ui,draft,labels);
                                value.zeroize();
                                *value=draft.value();
                                return;
                            }
                            input_label(ui,descriptor.label);
                            let value=details.value_mut(descriptor.key).expect("Known field");
                            let choices=Details::choices(descriptor.key);
                            if choices.is_empty() {
                                let mut visible=self.revealed_fields.contains(descriptor.key);
                                if descriptor.sensitive && ui.checkbox(&mut visible,format!("Show {}",descriptor.label)).changed() {
                                    if visible {self.revealed_fields.insert(descriptor.key);} else {self.revealed_fields.remove(descriptor.key);}
                                }
                                let response=ui.add(text_input(value).password(descriptor.sensitive&&!visible).font(if matches!(item.kind,Kind::Passport|Kind::DriversLicense) && descriptor.sensitive {egui::TextStyle::Monospace} else {egui::TextStyle::Body}).desired_width(f32::INFINITY));
                                if response.changed() && descriptor.key=="number" {detected_brand=Card::brand_for(value);}
                                if descriptor.key=="pin" {value.retain(|ch|ch.is_ascii_digit());}
                            } else {
                                egui::ComboBox::from_id_salt("choice").selected_text(Details::choice_label(descriptor.key,value)).show_ui(ui,|ui| {
                                    for choice in choices {ui.selectable_value(value,choice.to_string(),Details::choice_label(descriptor.key,choice));}
                                });
                            }
                        });
                    }
                    if let Some(brand)=detected_brand {details.set("brand",brand.into()).expect("Card brand field");}
                    item.username=details.summary().into();
                } else if item.kind == Kind::Ssh {
                    input_label(ui,"Private key (Ed25519 OpenSSH format)");
                    ui.add(
                        multiline_input(&mut item.secret)
                            .password(true)
                            .desired_rows(3)
                            .desired_width(f32::INFINITY),
                    );
                    if ui.button("Generate Ed25519 key").clicked() {
                        item.secret = agent::generate();
                    }
                } else if item.kind!=Kind::Note || !item.secret.is_empty() {
                    input_label(ui,if item.kind==Kind::Note {"Legacy private value"}else{"Password / card details / private value"});
                    ui.add(
                        text_input(&mut item.secret)
                            .password(true)
                            .desired_width(f32::INFINITY),
                    );
                    if item.kind == Kind::Login && ui.button("Generate password").clicked() {
                        item.secret = vault::password(24);
                    }
                }
                if item.details.is_some() && !item.secret.is_empty() {
                    input_label(ui,"Legacy private value (preserved)");
                    ui.add(multiline_input(&mut item.secret).password(true).desired_rows(3));
                }
                if (item.details.is_none() && item.kind!=Kind::Note) || !item.uri.is_empty() {
                    input_label(ui,if item.kind==Kind::Note {"Legacy URL"}else{"Website / reference"});
                    ui.add(text_input(&mut item.uri));
                }
                input_label(ui,"Folder");
                ui.add(text_input(&mut item.folder));
                input_label(ui,"Notes");
                ui.add(
                    multiline_input(&mut item.notes)
                        .desired_rows(4)
                        .desired_width(f32::INFINITY),
                );
                ui.checkbox(&mut item.favorite, "Favorite");
                    });
                ui.separator();
                ui.horizontal(|ui| {
                    save = ui
                        .add(
                            egui::Button::new(
                                RichText::new(if item.archived && self.remote.as_ref().is_some_and(|session| !session.has_archive_entitlement()) {"Unarchive and save"} else {"Save encrypted item"}).color(Color32::WHITE),
                            )
                            .fill(ACCENT),
                        )
                        .clicked();
                    cancel = ui.button("Cancel").clicked();
                });
            });
        if save {
            let result = (|| -> Result<()> {
                for ((_, key), draft) in &self.document_dates {
                    draft
                        .validate()
                        .map_err(|error| anyhow::anyhow!("{key}: {error}"))?;
                }
                item.update_primary_uri();
                if let Some(details) = item.details.as_mut() {
                    details.normalize(chrono::Local::now().year());
                }
                if self.remote.is_none() {
                    vault::validate(&item)?;
                }
                if self.remote.is_some() {
                    anyhow::ensure!(
                        self.server_job.is_none(),
                        "Wait for the server operation to finish"
                    );
                    self.server_edit = Some(item.clone());
                    self.selected = Some(item.id.clone());
                    let edited = item.clone();
                    self.start_server(move |session| session.save_edited(edited));
                    return Ok(());
                }
                let mut data = self
                    .unlocked
                    .as_ref()
                    .context("Vault is locked")?
                    .data
                    .clone();
                if let Some(existing) = data.items.iter_mut().find(|i| i.id == item.id) {
                    *existing = item.clone();
                } else {
                    data.items.push(item.clone());
                }
                self.commit(data)?;
                self.selected = Some(item.id.clone());
                Ok(())
            })();
            let failed = result.is_err();
            self.outcome(result);
            if failed {
                self.editor = Some(item);
            }
        } else if !cancel {
            self.editor = Some(item);
        }
        if self.editor.is_none() {
            self.document_dates.clear();
        }
    }
}
fn text_input(value: &mut dyn egui::TextBuffer) -> egui::TextEdit<'_> {
    egui::TextEdit::singleline(value)
        .font(egui::TextStyle::Body)
        .margin(egui::vec2(design::SPACE_3, design::SPACE_2))
        .min_size(egui::vec2(0., design::CONTROL_HEIGHT))
}

fn multiline_input(value: &mut dyn egui::TextBuffer) -> egui::TextEdit<'_> {
    egui::TextEdit::multiline(value)
        .font(egui::TextStyle::Body)
        .margin(egui::vec2(design::SPACE_3, design::SPACE_2))
        .min_size(egui::vec2(0., design::CONTROL_HEIGHT))
}

fn input_label(ui: &mut egui::Ui, label: &str) {
    ui.add_space(design::SPACE_2);
    ui.label(
        RichText::new(label)
            .size(design::FONT_LABEL)
            .color(INK)
            .strong(),
    );
}

fn document_date_group(ui: &mut egui::Ui, draft: &mut document_date::DateDraft, labels: [&str; 3]) {
    ui.columns(3, |columns| {
        input_label(&mut columns[0], labels[0]);
        let current = draft
            .parts
            .month
            .parse::<usize>()
            .ok()
            .and_then(|n| document_date::MONTHS.get(n))
            .copied()
            .unwrap_or(&draft.parts.month);
        let mut month_changed = false;
        egui::ComboBox::from_id_salt("date-month")
            .width(columns[0].available_width())
            .truncate()
            .selected_text(current)
            .show_ui(&mut columns[0], |ui| {
                for (index, label) in document_date::MONTHS.iter().enumerate() {
                    let value = if index == 0 {
                        String::new()
                    } else {
                        index.to_string()
                    };
                    month_changed |= ui
                        .selectable_value(&mut draft.parts.month, value, *label)
                        .changed();
                }
            });
        if month_changed {
            draft.mark_edited();
        }
        input_label(&mut columns[1], labels[1]);
        if columns[1]
            .add(
                text_input(&mut draft.parts.day)
                    .char_limit(2)
                    .desired_width(f32::INFINITY),
            )
            .changed()
        {
            draft.mark_edited();
            draft.parts.day = document_date::numeric_edit(&draft.parts.day, 2);
        }
        input_label(&mut columns[2], labels[2]);
        if columns[2]
            .add(
                text_input(&mut draft.parts.year)
                    .char_limit(4)
                    .desired_width(f32::INFINITY),
            )
            .changed()
        {
            draft.mark_edited();
            draft.parts.year = document_date::numeric_edit(&draft.parts.year, 4);
        }
    });
    if let Err(error) = draft.validate() {
        ui.colored_label(egui::Color32::RED, error.to_string());
    }
}

fn table_item(
    ui: &mut egui::Ui,
    id: &str,
    name: &str,
    subtitle: &str,
    favorite: bool,
    width: f32,
) -> egui::Response {
    let inner = ui.allocate_ui_with_layout(
        egui::vec2(width, 44.),
        egui::Layout::top_down(egui::Align::Min),
        |ui| {
            ui.set_min_width(width);
            ui.set_max_width(width);
            ui.set_min_height(44.);
            ui.add(
                egui::Label::new(
                    RichText::new(format!("{name}{}", if favorite { " ★" } else { "" }))
                        .size(design::FONT_BODY)
                        .color(ACCENT),
                )
                .truncate(),
            );
            if !subtitle.is_empty() {
                ui.add(
                    egui::Label::new(
                        RichText::new(subtitle)
                            .size(design::FONT_CAPTION)
                            .color(MUTED),
                    )
                    .truncate(),
                );
            }
        },
    );
    let response = ui
        .interact(
            inner.response.rect,
            ui.scope_id().with(("item", id)),
            egui::Sense::click(),
        )
        .on_hover_text(name);
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, ui.is_enabled(), name));
    if response.has_focus() {
        ui.painter().rect_stroke(
            response.rect,
            4.,
            egui::Stroke::new(1., ACCENT),
            egui::StrokeKind::Inside,
        );
    }
    response
}

fn field(ui: &mut egui::Ui, label: &str, value: &str, hidden: bool) {
    if !label.is_empty() {
        ui.label(RichText::new(label).size(design::FONT_CAPTION).color(MUTED));
    }
    ui.horizontal_wrapped(|ui| {
        ui.label(if hidden {
            "••••••••••••••••"
        } else if value.is_empty() {
            "—"
        } else {
            value
        });
        if !value.is_empty() && ui.button("Copy").clicked() {
            ui.ctx().copy_text(value.to_string());
        }
    });
}
impl eframe::App for VaultApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        if let Some(deadline) = self.search_deadline {
            let now = Instant::now();
            if now >= deadline {
                self.search_deadline = None;
                if self.unlocked.is_some() && self.search_applied != self.search {
                    self.search_applied.zeroize();
                    self.search_applied.clone_from(&self.search);
                }
            } else {
                ctx.request_repaint_after(deadline - now);
            }
        }
        self.frames += 1;
        ctx.request_repaint_after(Duration::from_millis(if self.screenshot.is_some() {
            16
        } else {
            150
        }));
        if self.screenshot.is_some() {
            ctx.send_viewport_cmd(egui::ViewportCommand::RequestPaintWhileHidden);
        }
        if ctx.input(|i| !i.events.is_empty()) {
            self.last_input = Instant::now();
        }
        if self.unlocked.is_some()
            && !self.demo
            && (self.last_input.elapsed() > AUTO_LOCK
                || ctx.input(|i| i.modifiers.command && i.key_pressed(egui::Key::L)))
        {
            self.lock();
        }
        if self
            .pending
            .as_ref()
            .is_some_and(|p| p.created.elapsed() > Duration::from_secs(agent::APPROVAL_SECONDS))
        {
            self.pending = None;
        }
        if self.pending.is_none()
            && let Ok(p) = self.approvals.try_recv()
        {
            if p.created.elapsed() < Duration::from_secs(agent::APPROVAL_SECONDS)
                && p.generation == self.shared.lock().expect("Agent state poisoned").generation
            {
                self.pending = Some(p);
            } else {
                let _ = p.reply.send(false);
            }
        }
        self.poll_server(&ctx);
        if self.unlocked.is_some() {
            self.sidebar(ui);
        }
        egui::Panel::top("top")
            .frame(
                egui::Frame::new()
                    .fill(Color32::WHITE)
                    .inner_margin(egui::Margin::symmetric(24, 16)),
            )
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.label(RichText::new("Harbor Vault").strong());
                    ui.label(
                        RichText::new(if self.demo {
                            " /  SAMPLE PREVIEW"
                        } else {
                            if self.remote.is_some() {
                                " /  Server account"
                            } else {
                                " /  This device"
                            }
                        })
                        .color(MUTED),
                    );
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if self.unlocked.is_some() && ui.button("Lock vault").clicked() {
                            self.lock();
                        }
                        if self.remote.is_some()
                            && ui
                                .add_enabled(
                                    self.server_job.is_none(),
                                    egui::Button::new("Sign out"),
                                )
                                .clicked()
                        {
                            self.confirm_sign_out = true;
                        }
                        ui.label(
                            RichText::new(if self.unlocked.is_some() {
                                "Unlocked"
                            } else {
                                "Locked"
                            })
                            .size(design::FONT_CAPTION)
                            .color(ACCENT),
                        );
                    });
                });
            });
        egui::Panel::bottom("status")
            .frame(egui::Frame::new().fill(Color32::WHITE).inner_margin(12))
            .show(ui, |ui| {
                if !self.error.is_empty() {
                    ui.colored_label(Color32::from_rgb(175, 60, 50), &self.error);
                } else {
                    ui.label(
                        RichText::new(if self.status.is_empty() {
                            "Harbor Vault   ·   Native Rust desktop"
                        } else {
                            &self.status
                        })
                        .size(design::FONT_CAPTION)
                        .color(MUTED),
                    );
                }
            });
        if self.section == "Integrations" {
            egui::CentralPanel::default()
                .frame(egui::Frame::new().fill(PAPER).inner_margin(30))
                .show(ui, |ui| {
                    egui::ScrollArea::vertical().show(ui, |ui| self.integrations(ui));
                });
        } else if self.section == "About" {
            egui::CentralPanel::default().frame(egui::Frame::new().fill(PAPER).inner_margin(40)).show(ui,|ui|{
            ui.heading("Harbor Vault");ui.label("An independent native Rust desktop vault.");ui.label("Interface based on the Bitwarden Desktop design. Inter: SIL Open Font License.");
            ui.add_space(design::SPACE_4);ui.label("Reference desktop for local vaults, item editing, search and password generation.");
            ui.label("Use the main Harbor Vault application for account management, Send, attachments and import/export.");
        });
        } else if self.unlocked.is_none() {
            egui::CentralPanel::default()
                .frame(egui::Frame::new().fill(design::color(design::BACKGROUND)))
                .show(ui, |ui| {
                    self.welcome(ui);
                });
        } else if self.section == "Generator" {
            egui::CentralPanel::default()
                .frame(egui::Frame::new().fill(PAPER).inner_margin(40))
                .show(ui, |ui| {
                    egui::Frame::new()
                        .stroke(egui::Stroke::new(1., design::color(design::BORDER)))
                        .corner_radius(12)
                        .inner_margin(24)
                        .show(ui, |ui| self.generator(ui));
                });
        } else {
            self.library(ui);
        }
        if self.confirm_sign_out {
            egui::Window::new("Sign out of this account?").collapsible(false).resizable(false).show(&ctx,|ui| {
                ui.label("Remove this account's saved vault from this device? This does not revoke server sessions.");
                if ui.button("Confirm sign out").clicked() {
                    let result=self.remote.as_ref().context("No server account is open").and_then(|session| session.forget_cache());
                    match result {Ok(())=>{self.lock();self.status="Signed out. Saved account removed from this device.".into();},Err(error)=>self.error=format!("{error:#}")}
                }
                if ui.button("Cancel").clicked(){self.confirm_sign_out=false;}
            });
        }
        self.edit_window(&ctx);
        if let Some(p) = self.pending.as_ref() {
            let mut approved = None;
            egui::Window::new("Approve SSH signing")
                .collapsible(false)
                .resizable(false)
                .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
                .show(&ctx, |ui| {
                    ui.heading(&p.name);
                    ui.label("A local application requests a signature.");
                    ui.label(
                        "The requesting process is not identified. Check the host fingerprint below.",
                    );
                    ui.label(format!("Host: {}", p.host));
                    ui.code(&p.fingerprint);
                    ui.label("Payload SHA-256");
                    ui.code(&p.digest);
                    ui.label(format!(
                        "Expires in {} seconds",
                        agent::APPROVAL_SECONDS.saturating_sub(p.created.elapsed().as_secs())
                    ));
                    ui.horizontal(|ui| {
                        if ui.button("Decline").clicked() {
                            approved = Some(false);
                        }
                        if ui.button("Approve once").clicked() {
                            approved = Some(true);
                        }
                    });
                });
            if let Some(answer) = approved
                && let Some(p) = self.pending.take()
            {
                let _ = p.reply.send(answer);
            }
        }
        if let Some(path) = self.screenshot.as_ref() {
            if self.frames >= 120 && !self.screenshot_sent {
                let path = path.clone();
                let capture_ctx = ctx.clone();
                ctx.send_viewport_cmd(egui::ViewportCommand::Screenshot(
                    egui::ScreenshotCallback::new(move |image| {
                        let result = (|| -> Result<()> {
                            if let Some(parent) = path.parent() {
                                std::fs::create_dir_all(parent)?;
                            }
                            let bytes = image
                                .pixels
                                .iter()
                                .flat_map(|p| p.to_array())
                                .collect::<Vec<_>>();
                            image::save_buffer(
                                &path,
                                &bytes,
                                image.size[0] as u32,
                                image.size[1] as u32,
                                image::ColorType::Rgba8,
                            )?;
                            Ok(())
                        })();
                        if let Err(e) = result {
                            eprintln!("Screenshot failed: {e:#}");
                            std::process::exit(1);
                        }
                        capture_ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                        capture_ctx.request_repaint();
                    }),
                ));
                self.screenshot_sent = true;
            } else if self.frames > 600 {
                eprintln!("Screenshot timed out");
                std::process::exit(1);
            }
        }
    }
}
