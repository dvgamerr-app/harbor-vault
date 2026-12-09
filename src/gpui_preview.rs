use anyhow::{Context as _, Result};
use chrono::Datelike;
use gpui::{
    App, Application, Bounds, ClipboardItem, Context, Entity, Focusable, IntoElement, KeyBinding,
    Render, SharedString, Subscription, Task, Timer, TitlebarOptions, Window, WindowBounds,
    WindowOptions, actions, div, prelude::*, px, rgb, size,
};
use gpui_component::{
    Disableable, Root, WindowExt,
    button::{Button, ButtonCustomVariant, ButtonVariants},
    checkbox::Checkbox,
    dialog::DialogButtonProps,
    input::{Input, InputEvent, InputState},
    menu::ContextMenuExt,
    popover::Popover,
    radio::Radio,
    scroll::{Scrollbar, ScrollbarShow},
    select::{SearchableVec, Select, SelectItem, SelectState},
    tab::{Tab, TabBar},
};
use harbor_vault::{
    account_state::{self, ActiveAccount},
    agent, clipboard, design,
    desktop::{DesktopVault, Filter, TransferSummary},
    document_date,
    folders::{FolderChoice, FolderScope, FolderSelection},
    generator, generator_history, generator_preferences,
    organizations::{ScopeDirectory, VaultScope},
    server, session_timeout,
    structured::{Card, Details, Field},
    vault::{self, Contents, Item, Kind, LoginUri},
    vault_transfer,
};
use std::{
    path::PathBuf,
    sync::mpsc::{self, Receiver, TryRecvError},
    time::{Duration, Instant},
};
use zeroize::{Zeroize, Zeroizing};
#[path = "gpui_accounts.rs"]
mod accounts_ui;
#[path = "gpui_assignment.rs"]
mod assignment_ui;
#[path = "gpui_attachment_upload.rs"]
mod attachment_upload_ui;
#[path = "gpui_attachments.rs"]
mod attachments_ui;
#[path = "gpui_ownership.rs"]
mod ownership_ui;
use assignment_ui::AssignmentUi;
#[path = "gpui_auth_requests.rs"]
mod auth_requests_ui;
#[path = "gpui_creation.rs"]
mod creation_ui;
#[path = "gpui_device_login.rs"]
mod device_login_ui;
#[path = "gpui_events.rs"]
mod events_ui;
#[path = "gpui_folder_filter.rs"]
mod folder_filter_ui;
#[path = "gpui_initial_password.rs"]
mod initial_password_ui;
#[path = "gpui_row_copy.rs"]
mod row_copy_ui;
#[path = "gpui_row_menu.rs"]
mod row_menu_ui;
#[path = "gpui_send.rs"]
mod send_ui;
#[path = "gpui_vault_scope.rs"]
mod vault_scope_ui;
use creation_ui::CreationUi;
use folder_filter_ui::FolderKeyboard;
#[path = "gpui_item_keyboard.rs"]
mod item_keyboard_ui;
use item_keyboard_ui::ItemMove;
#[cfg(target_os = "windows")]
#[path = "gpui_screen_capture.rs"]
mod capture_ui;
#[cfg(target_os = "windows")]
use capture_ui::CaptureUi;
#[path = "gpui_password_change.rs"]
mod password_change_ui;
#[path = "gpui_signup.rs"]
mod signup_ui;
#[path = "gpui_sso.rs"]
mod sso_ui;

const INK: u32 = design::HEADING;
const MUTED: u32 = design::MUTED;
const LINE: u32 = design::BORDER;
actions!(
    harbor_vault,
    [
        LockVault,
        CancelItemBatch,
        ConfirmItemBatch,
        CloseDetails,
        PreviousVaultRow,
        NextVaultRow,
        FirstVaultRow,
        LastVaultRow,
        OpenVaultRow,
        ToggleVaultRow
    ]
);
actions!(harbor_generator, [CancelGenerator]);
actions!(harbor_settings, [CancelSettings]);
#[cfg(target_os = "windows")]
actions!(harbor_capture, [ConfirmCapture, CancelCapture]);
actions!(harbor_login, [CancelLogin]);
actions!(harbor_auth_help, [CancelPasswordHint]);
actions!(harbor_signup, [CancelSignup]);
actions!(harbor_password_change, [CancelPasswordChange]);
actions!(harbor_sso, [CancelSso]);
actions!(harbor_login_approval, [CancelLoginApproval]);
actions!(harbor_reprompt, [CancelReprompt]);
actions!(harbor_custom_field, [CancelCustomField]);
actions!(harbor_transfer, [CancelTransfer]);
actions!(
    harbor_attachment_upload,
    [SubmitAttachmentUpload, CancelAttachmentUpload]
);
actions!(harbor_password_history, [ClosePasswordHistory]);
actions!(harbor_generated_history, [CloseGeneratedHistory]);
actions!(harbor_send, [SubmitSend, CancelSend]);
const FILTERS: [(Filter, &str); 13] = [
    (Filter::All, "All items"),
    (Filter::Favorites, "Favorites"),
    (Filter::Kind(Kind::Login), "Logins"),
    (Filter::Kind(Kind::Note), "Secure notes"),
    (Filter::Kind(Kind::Card), "Cards"),
    (Filter::Kind(Kind::Identity), "Identities"),
    (Filter::Kind(Kind::BankAccount), "Bank accounts"),
    (Filter::Kind(Kind::DriversLicense), "Licenses"),
    (Filter::Kind(Kind::Passport), "Passports"),
    (Filter::Kind(Kind::Ssh), "SSH keys"),
    (Filter::Kind(Kind::Passkey), "Passkeys"),
    (Filter::Archive, "Archive"),
    (Filter::Trash, "Trash"),
];

#[derive(Clone, Copy)]
enum JobKind {
    #[cfg(target_os = "windows")]
    SharedApply,
    Import,
    Export,
    BackgroundSync,
    CompleteLogin,
    ResendLoginCode,
    SelectLoginMethod,
    PasswordHint,
    ProbeServer,
    SignupLoad,
    SignupStart,
    SignupVerify,
    SignupSubmit,
    SignupConfirm,
    SignupBack,
    ChangeSubmit,
    ChangeConfirm,
    ChangeBack,
    ChangeLogout,
    SsoStart,
    DeviceStart,
    DeviceCheck,
    DeviceResend,
    SsoResume,
    SsoWait,
    SsoComplete,
    SsoSelect,
    SsoUseMasterPassword,
    SsoTrustChoice,
    SsoDeviceStart,
    SsoDeviceCheck,
    SsoDeviceResend,
    SsoDeviceBack,
    SsoResend,
    SsoUnlock,
    LoadLoginApproval,
    AnswerLoginApproval,
    Open,
    UnlockSaved,
    SwitchAccount,
    SignOut,
    VerifyItem,
    Save,
    Sync,
    Action,
    Delete,
    EmptyTrash,
    Archive,
    Unarchive,
    SaveFolder,
    DeleteFolder,
    VerifyBatch,
    ArchiveMany,
    UnarchiveMany,
    TrashMany,
    RestoreMany,
    DeleteMany,
    MoveMany,
    AssignCollections,
    FixAttachment,
    DownloadAttachment,
    UploadAttachment,
    DeleteAttachment,
    TransferOwnership,
    LeaveOwnership,
    UploadOwnershipEvents,
    SaveSend,
    FileSend,
    DeleteSend,
    RemoveSendAuth,
}

#[derive(Clone, Copy, Default, PartialEq, Eq)]
enum AuthRoute {
    #[default]
    Credentials,
    PasswordHint,
    Signup,
    PasswordChange,
    Sso,
    Device,
}
#[derive(Clone, Copy, PartialEq, Eq)]
enum SessionReset {
    Lock,
    Navigation,
}

#[derive(Clone, Copy)]
enum BatchAction {
    Move,
    Assign,
    Archive,
    Unarchive,
    Lifecycle(server::BatchLifecycle),
}
impl BatchAction {
    fn label(self) -> &'static str {
        match self {
            Self::Move => "Add to folder",
            Self::Assign => "Assign to Collections",
            Self::Archive => "Archive",
            Self::Unarchive => "Unarchive",
            Self::Lifecycle(server::BatchLifecycle::Trash) => "Move to Trash",
            Self::Lifecycle(server::BatchLifecycle::Restore) => "Restore",
            Self::Lifecycle(server::BatchLifecycle::Delete) => "Permanently delete",
        }
    }
    fn confirms(self) -> bool {
        !matches!(
            self,
            Self::Unarchive | Self::Lifecycle(server::BatchLifecycle::Restore)
        )
    }
    fn dangerous(self) -> bool {
        matches!(
            self,
            Self::Lifecycle(server::BatchLifecycle::Trash | server::BatchLifecycle::Delete)
        )
    }
    fn description(self) -> &'static str {
        match self {
            Self::Assign => "Choose the organization's collections for these items.",
            Self::Move => {
                "Choose a folder for all selected items. No folder removes their current folder assignment."
            }
            Self::Archive => {
                "These items will be hidden from active lists. Find them in Archive to unarchive them."
            }
            Self::Lifecycle(server::BatchLifecycle::Trash) => {
                "These items will move to Trash. You can restore them from Trash."
            }
            Self::Lifecycle(server::BatchLifecycle::Delete) => {
                "These selected items will be permanently deleted. This action cannot be undone. Unselected Trash items will remain."
            }
            _ => "",
        }
    }
    fn available(self, backend: &DesktopVault, ids: &[String]) -> bool {
        match self {
            Self::Move => backend.can_move_batch(ids),
            Self::Assign => backend
                .assignment_options(
                    ids,
                    &harbor_vault::assignment::Origin::Selection {
                        active_collection: None,
                    },
                )
                .is_ok_and(|options| {
                    options
                        .organizations
                        .iter()
                        .any(|owner| !owner.collections.is_empty())
                }),
            Self::Archive => backend.can_archive_batch(ids, true),
            Self::Unarchive => backend.can_archive_batch(ids, false),
            Self::Lifecycle(action) => backend.can_lifecycle_batch(ids, action),
        }
    }
    fn validate(self, backend: &mut DesktopVault, ids: &[String], password: &str) -> Result<()> {
        match self {
            Self::Move => backend.validate_move_batch(ids, password),
            Self::Assign => backend.validate_assignment(
                ids,
                &harbor_vault::assignment::Origin::Selection {
                    active_collection: None,
                },
                password,
            ),
            Self::Archive => backend.validate_archive_batch(ids, true, password),
            Self::Unarchive => backend.validate_archive_batch(ids, false, password),
            Self::Lifecycle(action) => backend.validate_lifecycle_batch(ids, action, password),
        }
    }
    fn execute(self, backend: &mut DesktopVault, ids: &[String], password: &str) -> Result<()> {
        match self {
            Self::Move => anyhow::bail!("Select a destination folder first"),
            Self::Assign => anyhow::bail!("Select destination collections first"),
            Self::Archive => backend.set_archived_many(ids, true, password),
            Self::Unarchive => backend.set_archived_many(ids, false, password),
            Self::Lifecycle(action) => backend.change_lifecycle_many(ids, action, password),
        }
    }
    fn job(self) -> JobKind {
        match self {
            Self::Move => JobKind::MoveMany,
            Self::Assign => JobKind::AssignCollections,
            Self::Archive => JobKind::ArchiveMany,
            Self::Unarchive => JobKind::UnarchiveMany,
            Self::Lifecycle(server::BatchLifecycle::Trash) => JobKind::TrashMany,
            Self::Lifecycle(server::BatchLifecycle::Restore) => JobKind::RestoreMany,
            Self::Lifecycle(server::BatchLifecycle::Delete) => JobKind::DeleteMany,
        }
    }
}

struct ItemBatch {
    assignment: Option<AssignmentUi>,
    ids: Vec<String>,
    action: BatchAction,
    item_origin: bool,
    requires_password: bool,
    confirmed_password: bool,
    password: Zeroizing<String>,
    focus: gpui::FocusHandle,
    folder: Option<Entity<SelectState<SearchableVec<FormChoice>>>>,
}
struct ItemBatchBody {
    owner: gpui::WeakEntity<VaultUi>,
}
impl Render for ItemBatchBody {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let Some(owner) = self.owner.upgrade() else {
            return div().into_any_element();
        };
        let this = owner.read(cx);
        let Some(batch) = &this.item_batch else {
            return div().into_any_element();
        };
        let verifying = batch.requires_password && !batch.confirmed_password;
        let busy = this.job.is_some();
        let cancel = self.owner.clone();
        let accept = self.owner.clone();
        let escape = self.owner.clone();
        let enter = self.owner.clone();
        div()
            .key_context("HarborItemBatch")
            .track_focus(&batch.focus)
            .on_action(move |_: &CancelItemBatch, window, cx| {
                let _ = escape.update(cx, |this, cx| this.cancel_item_batch(window, cx));
                cx.stop_propagation();
            })
            .on_action(move |_: &ConfirmItemBatch, window, cx| {
                let _ = enter.update(cx, |this, cx| this.submit_item_batch(window, cx));
                cx.stop_propagation();
            })
            .flex()
            .flex_col()
            .gap_3()
            .child(if verifying {
                "Verify your master password".to_string()
            } else if matches!(batch.action, BatchAction::Move) {
                format!("{} selected item(s) will be moved.", batch.ids.len())
            } else {
                format!(
                    "{} {} selected {}?",
                    batch.action.label(),
                    batch.ids.len(),
                    if batch.ids.len() == 1 {
                        "item"
                    } else {
                        "items"
                    }
                )
            })
            .when(verifying, |el| {
                el.child(field("Master password", &this.batch_password, busy))
            })
            .when(!verifying, |el| {
                el.child(batch.action.description()).when(
                    !matches!(batch.action, BatchAction::Move),
                    |el| {
                        el.child(
                            div()
                                .id("batch-archive-names")
                                .max_h(px(180.))
                                .overflow_y_scroll()
                                .children(
                                    batch
                                        .ids
                                        .iter()
                                        .filter_map(|id| {
                                            this.data.items.iter().find(|item| &item.id == id)
                                        })
                                        .map(|item| div().child(item.name.clone())),
                                ),
                        )
                    },
                )
            })
            .when(!verifying, |el| {
                if let Some(folder) = &batch.folder {
                    el.child(
                        div()
                            .child("Select folder")
                            .on_mouse_down(gpui::MouseButton::Left, {
                                let folder = folder.clone();
                                move |_, window, cx| {
                                    folder.update(cx, |state, cx| state.focus(window, cx))
                                }
                            }),
                    )
                    .child(
                        div()
                            .h(px(32.))
                            .flex_none()
                            .child(Select::new(folder).disabled(busy)),
                    )
                } else {
                    el
                }
            })
            .when(!verifying, |el| {
                if let Some(assignment) = &batch.assignment {
                    el.child(assignment.render(self.owner.clone(), busy))
                } else {
                    el
                }
            })
            .when(!this.error.is_empty(), |el| {
                el.child(div().text_color(rgb(0xa13333)).child(this.error.clone()))
            })
            .when(busy, |el| el.child("Working…"))
            .child(
                div()
                    .flex()
                    .justify_end()
                    .gap_2()
                    .child(
                        Button::new("cancel-archive-batch")
                            .label("Cancel")
                            .disabled(busy)
                            .on_click(move |_, window, cx| {
                                let _ = cancel
                                    .update(cx, |this, cx| this.cancel_item_batch(window, cx));
                            }),
                    )
                    .child(
                        Button::new("submit-item-batch")
                            .primary()
                            .when(!verifying && batch.action.dangerous(), |el| el.danger())
                            .label(if verifying {
                                "Verify"
                            } else if matches!(batch.action, BatchAction::Move) {
                                "Save"
                            } else if let Some(assignment) = &batch.assignment {
                                assignment.submit_label()
                            } else {
                                batch.action.label()
                            })
                            .disabled(busy)
                            .on_click(move |_, window, cx| {
                                let _ = accept
                                    .update(cx, |this, cx| this.submit_item_batch(window, cx));
                            }),
                    ),
            )
            .into_any_element()
    }
}

struct FolderEditor {
    id: Option<String>,
    original: String,
    name: Entity<InputState>,
    parent: Entity<SelectState<SearchableVec<FormChoice>>>,
}
enum FolderDialog {
    Edit(FolderEditor),
    Delete { folders: Vec<(String, String)> },
}
// The dialog layer is built while VaultUi is borrowed for rendering.
struct FolderDialogBody {
    owner: gpui::WeakEntity<VaultUi>,
}
impl Render for FolderDialogBody {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let Some(view) = self.owner.upgrade() else {
            return div().into_any_element();
        };
        let this = view.read(cx);
        let busy = this.job.is_some();
        let (deleting, body) = match &this.folder_dialog {
            Some(FolderDialog::Edit(editor)) => (false,
                div().flex().flex_col().gap_4()
                    .child(field("Folder name", &editor.name, busy))
                    .child(div().flex().flex_col().gap_2()
                        .child(div().text_xs().text_color(rgb(MUTED)).child("Nest folder under").on_mouse_down(gpui::MouseButton::Left, {
                            let parent=editor.parent.clone();
                            move |_,window,cx|parent.update(cx,|state,cx|state.focus(window,cx))
                        }))
                        .child(Select::new(&editor.parent).disabled(busy)))
                    .child(div().text_color(rgb(MUTED)).child("Renaming this folder does not rename nested folders."))),
            Some(FolderDialog::Delete { folders }) => (true,
                div().flex().flex_col().gap_3()
                    .child(if folders.len()==1 {folders[0].1.clone()} else {format!("Delete {} selected folders?",folders.len())})
                    .child(div().id("folder-delete-names").max_h(px(180.)).overflow_y_scroll()
                        .when(folders.len()>1,|el|el.children(folders.iter().map(|(_,name)|div().child(name.clone())))))
                    .child("Items in the selected folders will move to No folder. Your items and unselected nested folders will not be deleted.")),
            None => return div().into_any_element(),
        };
        let error = this.error.clone();
        let status = this.status.clone();
        let save = self.owner.clone();
        let cancel = self.owner.clone();
        div()
            .flex()
            .flex_col()
            .gap_4()
            .child(body)
            .when(!error.is_empty(), |el| {
                el.child(div().text_color(rgb(0xa13333)).child(error))
            })
            .when(busy, |el| el.child(div().child(status)))
            .child(
                div()
                    .flex()
                    .justify_end()
                    .gap_2()
                    .child(
                        Button::new("folder-cancel")
                            .label("Cancel")
                            .disabled(busy)
                            .on_click(move |_, window, cx| {
                                let _ = cancel.update(cx, |this, cx| {
                                    if this.job.is_none() {
                                        this.folder_dialog = None;
                                        this.folder_dialog_body = None;
                                        this.error.clear();
                                        window.close_dialog(cx);
                                        cx.notify();
                                    }
                                });
                            }),
                    )
                    .child(
                        Button::new("folder-submit")
                            .label(if deleting { "Delete" } else { "Save" })
                            .primary()
                            .when(deleting, |el| el.danger())
                            .disabled(busy)
                            .on_click(move |_, _, cx| {
                                let _ = save.update(cx, |this, cx| this.submit_folder(cx));
                            }),
                    ),
            )
            .into_any_element()
    }
}

#[derive(Clone, PartialEq, Eq)]
enum DeleteTarget {
    Item(String),
    Trash(Vec<String>),
    Attachment {
        account: harbor_vault::account_state::ActiveAccount,
        item_id: String,
        attachment_id: String,
        generation: u64,
    },
}
enum SshField {
    Private,
    Public,
    Fingerprint,
}
struct JobResult {
    backend: DesktopVault,
    result: Result<Option<TransferSummary>>,
    #[cfg(target_os = "windows")]
    sharing_snapshot: Result<Option<harbor_vault::shared_unlock_runtime::Snapshot>>,
}
struct Job {
    receiver: Receiver<JobResult>,
    kind: JobKind,
    preserve_batch_selection: bool,
    cancelled: bool,
    cancel_verification: bool,
    transfer: Option<std::sync::Arc<vault_transfer::TransferControl>>,
    navigation: Option<Receiver<harbor_vault::desktop::AccountSwitch>>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum TransferMode {
    Import,
    Export,
}
#[derive(Default)]
struct TransferPasswords {
    master: Zeroizing<String>,
    file: Zeroizing<String>,
}
impl TransferMode {
    fn title(self) -> &'static str {
        match self {
            Self::Import => "Import data",
            Self::Export => "Export vault",
        }
    }
}

struct Editor {
    creation: Option<CreationUi>,
    original: Item,
    clone_source: Option<String>,
    fields: [Entity<InputState>; 5],
    uris: Vec<UriInput>,
    uri_scroll: gpui::ScrollHandle,
    folder: Entity<SelectState<SearchableVec<FormChoice>>>,
    folder_names: std::collections::HashMap<String, String>,
    original_folder_choice: SharedString,
    totp: Entity<InputState>,
    details_fields: Vec<StructuredInput>,
    _details_subscriptions: Vec<Subscription>,
    revealed_fields: std::collections::HashSet<&'static str>,
    custom_fields: Vec<CustomInput>,
    next_custom_id: usize,
    confirm_discard: bool,
}

struct CustomInput {
    original: harbor_vault::custom_fields::Field,
    control: CustomControl,
    id: usize,
    revealed: bool,
    edited: std::rc::Rc<std::cell::Cell<bool>>,
    _subscriptions: Vec<Subscription>,
}
enum CustomControl {
    Text(Entity<InputState>),
    Boolean(bool),
    Linked(Entity<SelectState<SearchableVec<FormChoice>>>),
    Unsupported,
}
impl CustomInput {
    fn snapshot(&self, cx: &App) -> harbor_vault::custom_fields::Field {
        let mut field = self.original.clone();
        match &self.control {
            CustomControl::Text(state) => {
                let value = state.read(cx).value().to_string();
                if self.edited.get()
                    || value
                        != harbor_vault::custom_fields::single_line(
                            field.value.as_deref().unwrap_or_default(),
                        )
                {
                    field.value = Some(value);
                }
            }
            CustomControl::Boolean(checked) => {
                if *checked != field.checked() {
                    field.value = Some(checked.to_string());
                }
            }
            CustomControl::Linked(state) => {
                if let Some(value) = state.read(cx).selected_value() {
                    field.linked_id = value.parse().ok();
                }
            }
            CustomControl::Unsupported => {}
        }
        field
    }
}
struct CustomFieldDialog {
    index: Option<usize>,
    label: Entity<InputState>,
    kind: Entity<SelectState<SearchableVec<FormChoice>>>,
    focus: gpui::FocusHandle,
    error: String,
    edited: std::rc::Rc<std::cell::Cell<bool>>,
    _subscriptions: Vec<Subscription>,
}
struct CustomFieldDialogBody {
    owner: gpui::WeakEntity<VaultUi>,
}
impl Render for CustomFieldDialogBody {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let Some(owner) = self.owner.upgrade() else {
            return div().into_any_element();
        };
        owner.update(cx, |this, cx| {
            let Some(dialog) = &this.custom_field_dialog else {
                return div().into_any_element();
            };
            let kind = dialog.kind.read(cx).selected_value().map(|value| value.as_ref());
            let hint = match kind {
                Some("1") => "Use hidden fields for sensitive data like a password",
                Some("2") => "Use checkboxes if you'd like to autofill a form's checkbox, like a remember email",
                Some("3") => "Use a linked field when you are experiencing autofill issues for a specific website.",
                _ => "Use text fields for data like security questions",
            };
            div()
                .key_context("HarborCustomField")
                .track_focus(&dialog.focus)
                .on_action(cx.listener(|this, _: &CancelCustomField, window, cx| {
                    this.close_custom_field(window, cx);
                    cx.stop_propagation();
                }))
                .flex()
                .flex_col()
                .gap_4()
                .when(dialog.index.is_none(), |el| {
                    el.child(
                        div()
                            .flex()
                            .flex_col()
                            .gap_2()
                            .child("Field type")
                            .child(Select::new(&dialog.kind).w_full())
                            .child(div().text_sm().text_color(rgb(0x64748b)).child(hint)),
                    )
                })
                .child(field("Field label", &dialog.label, false))
                .when(dialog.index.is_none() && kind == Some("3"), |el| {
                    el.child(div().text_sm().text_color(rgb(0x64748b)).child(
                        "Enter the field's HTML id, name, aria-label, or placeholder.",
                    ))
                })
                .when(!dialog.error.is_empty(), |el| {
                    el.child(div().text_color(rgb(0xa13333)).child(dialog.error.clone()))
                })
                .child(
                    div()
                        .flex()
                        .flex_wrap()
                        .gap_2()
                        .child(
                            Button::new("custom-submit")
                                .label(if dialog.index.is_some() {
                                    "Save"
                                } else {
                                    "Add"
                                })
                                .primary()
                                .disabled(dialog.label.read(cx).value().is_empty())
                                .on_click(cx.listener(|this, _, window, cx| {
                                    this.submit_custom_field(false, window, cx)
                                })),
                        )
                        .child(action("custom-cancel", "Cancel").on_click(
                            cx.listener(|this, _, window, cx| this.close_custom_field(window, cx)),
                        ))
                        .when(dialog.index.is_some(), |el| {
                            el.child(
                                Button::new("custom-delete")
                                    .label("Delete field")
                                    .danger()
                                    .on_click(cx.listener(|this, _, window, cx| {
                                        this.submit_custom_field(true, window, cx)
                                    })),
                            )
                        }),
                )
                .into_any_element()
        })
    }
}
#[derive(Clone, Copy)]
enum EditorSecret {
    Password,
    Totp,
    Structured(&'static str),
}
impl EditorSecret {
    fn key(self) -> &'static str {
        match self {
            Self::Password => "password",
            Self::Totp => "totp",
            Self::Structured(key) => key,
        }
    }
    fn state(self, editor: &Editor) -> Option<&Entity<InputState>> {
        match self {
            Self::Password => Some(&editor.fields[2]),
            Self::Totp => Some(&editor.totp),
            Self::Structured(key) => editor.details_fields.iter().find_map(|field| {
                if field.field.key == key
                    && field.field.sensitive
                    && let StructuredControl::Text(state) = &field.control
                {
                    Some(state)
                } else {
                    None
                }
            }),
        }
    }
}
struct UriInput {
    original: LoginUri,
    state: Entity<InputState>,
    match_state: Entity<SelectState<Vec<FormChoice>>>,
    match_open: bool,
    _match_subscription: Subscription,
}
struct UriMatchConfirmation {
    row: Entity<SelectState<Vec<FormChoice>>>,
    value: i64,
}
#[derive(Clone, Copy)]
enum UriAction {
    Add,
    Remove(usize),
    Move { from: usize, to: usize },
}
#[derive(Clone)]
enum StructuredControl {
    Text(Entity<InputState>),
    Choice(Entity<SelectState<Vec<FormChoice>>>),
    Date(Box<DateInput>),
}
#[derive(Clone)]
struct DateInput {
    draft: document_date::DateDraft,
    month: Entity<SelectState<Vec<FormChoice>>>,
    day: Entity<InputState>,
    year: Entity<InputState>,
    edited: std::rc::Rc<std::cell::Cell<bool>>,
}
impl DateInput {
    fn new(value: &str, window: &mut Window, cx: &mut Context<VaultUi>) -> Self {
        let draft = document_date::DateDraft::new(value);
        let mut choices: Vec<FormChoice> = document_date::MONTHS
            .iter()
            .enumerate()
            .map(|(i, label)| FormChoice {
                value: if i == 0 {
                    SharedString::default()
                } else {
                    i.to_string().into()
                },
                label: (*label).into(),
            })
            .collect();
        if !choices
            .iter()
            .any(|c| c.value.as_ref() == draft.parts.month)
        {
            choices.push(FormChoice {
                value: draft.parts.month.clone().into(),
                label: draft.parts.month.clone().into(),
            });
        }
        let month = cx.new(|cx| {
            let mut state = SelectState::new(choices, None, window, cx);
            state.set_selected_value(&SharedString::from(draft.parts.month.clone()), window, cx);
            state
        });
        let day = input(window, cx, "Day", false);
        let year = input(window, cx, "Year", false);
        day.update(cx, |state, cx| {
            state.set_value(draft.parts.day.clone(), window, cx)
        });
        year.update(cx, |state, cx| {
            state.set_value(draft.parts.year.clone(), window, cx)
        });
        Self {
            draft,
            month,
            day,
            year,
            edited: Default::default(),
        }
    }
    fn snapshot(&self, cx: &App) -> document_date::DateDraft {
        let mut draft = self.draft.clone();
        draft.parts = document_date::DateParts {
            month: self
                .month
                .read(cx)
                .selected_value()
                .map(ToString::to_string)
                .unwrap_or_default(),
            day: self.day.read(cx).value().to_string(),
            year: self.year.read(cx).value().to_string(),
        };
        if self.edited.get() {
            draft.mark_edited();
        }
        draft
    }
    fn note_change(&self, cx: &App) {
        if self.snapshot(cx).changed() {
            self.edited.set(true);
        }
    }
    fn subscriptions(&self, window: &mut Window, cx: &mut Context<VaultUi>) -> Vec<Subscription> {
        let month_input = self.clone();
        let mut subscriptions = vec![cx.subscribe(
            &self.month,
            move |_, _, _: &gpui_component::select::SelectEvent<Vec<FormChoice>>, cx| {
                month_input.note_change(cx);
                cx.notify();
            },
        )];
        for (state, limit) in [(&self.day, 2), (&self.year, 4)] {
            let input = self.clone();
            subscriptions.push(cx.subscribe_in(
                state,
                window,
                move |_, state, event, window, cx| {
                    if matches!(event, InputEvent::Change) {
                        if !input.snapshot(cx).changed() {
                            return;
                        }
                        input.note_change(cx);
                        let value = state.read(cx).value();
                        let filtered = document_date::numeric_edit(&value, limit);
                        if filtered != value.as_ref() {
                            state.update(cx, |state, cx| state.set_value(filtered, window, cx));
                        }
                        cx.notify();
                    }
                },
            ));
        }
        subscriptions
    }
    fn form(&self, labels: [&'static str; 3], disabled: bool, cx: &App) -> gpui::AnyElement {
        let month = self.month.clone();
        let error = self.snapshot(cx).validate().err().map(|e| e.to_string());
        div()
            .flex()
            .flex_col()
            .gap_2()
            .child(
                div()
                    .flex()
                    .gap_2()
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .flex()
                            .flex_col()
                            .gap_2()
                            .child(div().text_sm().child(labels[0]).on_mouse_down(
                                gpui::MouseButton::Left,
                                move |_, window, cx| {
                                    month.update(cx, |state, cx| state.focus(window, cx))
                                },
                            ))
                            .child(Select::new(&self.month).w_full().disabled(disabled)),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .child(field(labels[1], &self.day, disabled)),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .child(field(labels[2], &self.year, disabled)),
                    ),
            )
            .when_some(error, |el, error| {
                el.child(div().text_xs().text_color(rgb(0xa13333)).child(error))
            })
            .into_any_element()
    }
}
#[derive(Clone)]
struct FormChoice {
    value: SharedString,
    label: SharedString,
}
impl SelectItem for FormChoice {
    type Value = SharedString;
    fn title(&self) -> SharedString {
        self.label.clone()
    }
    fn value(&self) -> &Self::Value {
        &self.value
    }
}
struct StructuredInput {
    field: &'static Field,
    control: StructuredControl,
}
#[derive(Clone)]
struct ClipboardChoice(clipboard::Delay);
impl SelectItem for ClipboardChoice {
    type Value = clipboard::Delay;
    fn title(&self) -> SharedString {
        self.0.label().into()
    }
    fn value(&self) -> &Self::Value {
        &self.0
    }
}
#[derive(Clone)]
struct TransferChoice(vault_transfer::TransferFormat);
impl SelectItem for TransferChoice {
    type Value = vault_transfer::TransferFormat;
    fn title(&self) -> SharedString {
        match self.0 {
            vault_transfer::TransferFormat::Json => "Bitwarden (.json)",
            vault_transfer::TransferFormat::Csv => "Bitwarden (.csv)",
            vault_transfer::TransferFormat::PasswordProtectedJson => {
                "Bitwarden (.json) — password protected"
            }
        }
        .into()
    }
    fn value(&self) -> &Self::Value {
        &self.0
    }
}
struct TimeoutUi {
    applied: session_timeout::Timeout,
    choice: Entity<SelectState<Vec<FormChoice>>>,
    hours: Entity<InputState>,
    minutes: Entity<InputState>,
    _subscriptions: Vec<Subscription>,
}
impl TimeoutUi {
    fn new(window: &mut Window, cx: &mut Context<VaultUi>) -> Self {
        let choice = cx.new(|cx| {
            let mut choices = session_timeout::PRESETS
                .into_iter()
                .map(|(value, label)| FormChoice {
                    value: value.to_string().into(),
                    label: label.into(),
                })
                .collect::<Vec<_>>();
            choices.push(FormChoice {
                value: "custom".into(),
                label: "Custom".into(),
            });
            let mut state = SelectState::new(choices, None, window, cx);
            state.set_selected_value(&SharedString::from("5"), window, cx);
            state
        });
        let hours = input(window, cx, "Hours", false);
        let minutes = input(window, cx, "Minutes", false);
        hours.update(cx, |state, cx| state.set_value("0", window, cx));
        minutes.update(cx, |state, cx| state.set_value("5", window, cx));
        let mut subscriptions =
            vec![
                cx.subscribe_in(&choice, window, |this, _, event, window, cx| {
                    if let gpui_component::select::SelectEvent::Confirm(Some(value)) = event {
                        this.change_timeout(value, window, cx);
                    }
                }),
            ];
        for state in [&hours, &minutes] {
            subscriptions.push(
                cx.subscribe_in(state, window, |this, _, event, window, cx| {
                    if matches!(event, InputEvent::Change) {
                        this.save_custom_timeout(window, cx);
                    }
                }),
            );
        }
        Self {
            applied: Default::default(),
            choice,
            hours,
            minutes,
            _subscriptions: subscriptions,
        }
    }
    fn custom(&self, cx: &App) -> bool {
        self.choice
            .read(cx)
            .selected_value()
            .is_some_and(|value| value.as_ref() == "custom")
    }
}
impl StructuredInput {
    fn value(&self, cx: &App) -> String {
        match &self.control {
            StructuredControl::Text(state) => state.read(cx).value().to_string(),
            StructuredControl::Choice(state) => state
                .read(cx)
                .selected_value()
                .map(ToString::to_string)
                .unwrap_or_default(),
            StructuredControl::Date(date) => date.snapshot(cx).value(),
        }
    }
}
impl Editor {
    fn item(&self, cx: &App) -> Item {
        let mut item = self.original.clone();
        item.name = self.fields[0].read(cx).value().to_string();
        item.username = self.fields[1].read(cx).value().to_string();
        item.secret = self.fields[2].read(cx).value().to_string();
        if item.kind == Kind::Login {
            let rows = self
                .uris
                .iter()
                .map(|input| {
                    let mut row = input.original.clone();
                    row.uri = input.state.read(cx).value().to_string();
                    row
                })
                .collect::<Vec<_>>();
            if rows != self.original.uri_rows() {
                item.set_uris(rows);
            }
        } else {
            item.uri = self.fields[3].read(cx).value().to_string();
        }
        item.notes = self.fields[4].read(cx).value().to_string();
        if let Some(value) = self.folder.read(cx).selected_value() {
            if value.as_ref() == "unfiled" {
                item.folder.clear();
            } else if let Some(name) = self.folder_names.get(value.as_ref()) {
                item.folder.clone_from(name);
            }
        }
        let seed = self.totp.read(cx).value().to_string();
        if item.kind == Kind::Login && (item.totp.is_some() || !seed.is_empty()) {
            zeroize::Zeroize::zeroize(&mut item.totp);
            item.totp = Some(seed);
        }
        if let Some(details) = item.details.as_mut() {
            for field in &self.details_fields {
                details
                    .set(field.field.key, field.value(cx))
                    .expect("Field belongs to this record");
            }
            item.username = details.summary().to_string();
        }
        if item.custom_fields.is_some() || !self.custom_fields.is_empty() {
            item.custom_fields = Some(
                self.custom_fields
                    .iter()
                    .map(|field| field.snapshot(cx))
                    .collect(),
            );
        }
        item
    }
    fn dirty(&self, cx: &App) -> bool {
        self.creation.as_ref().is_some_and(CreationUi::dirty) || self.item(cx) != self.original
            || self.folder.read(cx).selected_value() != Some(&self.original_folder_choice)
            || self.details_fields.iter().any(|field|matches!(&field.control,StructuredControl::Date(date) if date.snapshot(cx).changed()))
    }
    fn validate_dates(&self, cx: &App) -> Result<()> {
        for field in &self.details_fields {
            if let StructuredControl::Date(date) = &field.control {
                date.snapshot(cx)
                    .validate()
                    .map_err(|error| anyhow::anyhow!("{}: {error}", field.field.label))?;
            }
        }
        Ok(())
    }

    fn folder_choice(&self, cx: &App) -> Result<FolderChoice> {
        let value = self
            .folder
            .read(cx)
            .selected_value()
            .context("Choose a folder")?;
        match value.as_ref() {
            "keep" if self.original_folder_choice.as_ref() == "keep" => Ok(FolderChoice::Keep),
            "unfiled" => Ok(FolderChoice::Unfiled),
            value if self.folder_names.contains_key(value) => Ok(FolderChoice::Existing(
                value
                    .strip_prefix("folder:")
                    .context("Invalid folder selection")?
                    .to_owned(),
            )),
            _ => anyhow::bail!("The selected folder is unavailable; reopen the item form"),
        }
    }
}

struct VaultUi {
    #[cfg(target_os = "windows")]
    capture: CaptureUi,
    #[cfg(target_os = "windows")]
    sharing: Option<harbor_vault::shared_unlock_runtime::Runtime>,
    #[cfg(target_os = "windows")]
    sharing_effect: Option<Receiver<harbor_vault::shared_unlock_driver::Effect>>,
    #[cfg(target_os = "windows")]
    sharing_selected: Option<server::SavedAccount>,
    sharing_notice: String,
    #[cfg(target_os = "windows")]
    browser_registration: Option<Receiver<Result<harbor_vault::browser_host::Outcome>>>,
    browser_notice: String,
    window_notice: String,
    sharing_suppressed_until: Option<Instant>,
    code_second: i64,
    background_sync_checked: Instant,
    backend: Option<DesktopVault>,
    account_sessions: harbor_vault::desktop::AccountSessions,
    path: PathBuf,
    data: Contents,
    folders: FolderScope,
    vault_directory: ScopeDirectory,
    creation_options: harbor_vault::creation::Options,
    vault_scope: VaultScope,
    selected_folders: Vec<Option<String>>,
    managed_folder_selection: Vec<String>,
    selected_items: Vec<String>,
    item_scroll: gpui::UniformListScrollHandle,
    item_list_focus: gpui::FocusHandle,
    item_cursor: Option<String>,
    item_batch: Option<ItemBatch>,
    item_batch_body: Option<Entity<ItemBatchBody>>,
    batch_password: Entity<InputState>,
    folder_in_view: Option<String>,
    folder_cards_open: bool,
    folder_cards_expanded: bool,
    folder_card_ids: Vec<String>,
    folder_card_columns: usize,
    folder_grid_width: f32,
    folder_card_focus: Vec<gpui::FocusHandle>,
    folder_section_focus: gpui::FocusHandle,
    folder_overflow_focus: gpui::FocusHandle,
    folder_reveal_focus: Option<usize>,
    folders_open: bool,
    account_menu_open: bool,
    expanded_folder_options: std::collections::HashSet<String>,
    folder_option_search: Entity<InputState>,
    folder_keyboard: Entity<FolderKeyboard>,
    folder_dialog: Option<FolderDialog>,
    folder_dialog_body: Option<Entity<FolderDialogBody>>,
    folder_search: Entity<InputState>,
    opened: bool,
    online_account: Option<server::SavedAccount>,
    remote: bool,
    server_mode: bool,
    saved_mode: bool,
    auth_route: AuthRoute,
    signup_view: Option<harbor_vault::signup::View>,
    signup_name: Entity<InputState>,
    signup_hint: Entity<InputState>,
    signup_link: Entity<InputState>,
    signup_marketing: bool,
    signup_breaches: bool,
    signup_score: Option<u8>,
    change_view: Option<harbor_vault::password_change::View>,
    change_current: Entity<InputState>,
    change_current_visible: bool,
    sso_view: Option<harbor_vault::sso::View>,
    sso_focus: gpui::FocusHandle,
    device_view: Option<harbor_vault::device_login::View>,
    known_device: Option<server::SavedAccount>,
    known_lookup: Option<device_login_ui::KnownLookup>,
    login_step: Option<harbor_vault::login_challenge::LoginStep>,
    login_remember: bool,
    login_methods: Vec<harbor_vault::login_challenge::LoginStep>,
    login_email_hint: Option<String>,
    login_deadline: Option<Instant>,
    login_control: Option<std::sync::Arc<harbor_vault::login_challenge::LoginControl>>,
    saved_accounts: Vec<server::SavedAccount>,
    account_errors: Vec<String>,
    account_scan: Option<Receiver<Result<AccountScan>>>,
    accounts_reload: bool,
    restore_pending: bool,
    prefs_loaded: bool,
    host_ready: bool,
    preference_notice: String,
    server_choice: &'static str,
    local_exists: bool,
    job: Option<Job>,
    filter: Filter,
    page: &'static str,
    settings_tab: usize,
    settings_focus: gpui::FocusHandle,
    settings_dialog_body: Option<Entity<SettingsDialogBody>>,
    login_approval_review: Option<harbor_vault::auth_requests::Review>,
    login_approval_body: Option<Entity<auth_requests_ui::LoginApprovalBody>>,
    login_approval_focus: gpui::FocusHandle,
    history_dialog_body: Option<Entity<PasswordHistoryDialogBody>>,
    history_item: Option<String>,
    history_focus: gpui::FocusHandle,
    transfer_mode: Option<TransferMode>,
    transfer_dialog_body: Option<Entity<TransferDialogBody>>,
    transfer_picker: Option<Task<()>>,
    attachment_picker: attachments_ui::Picker,
    ownership: ownership_ui::OwnershipUi,
    transfer_generation: u64,
    transfer_path: Option<PathBuf>,
    transfer_format: Entity<SelectState<Vec<TransferChoice>>>,
    _transfer_format_subscription: Subscription,
    transfer_password: Entity<InputState>,
    transfer_password_visible: bool,
    transfer_focus: gpui::FocusHandle,
    transfer_subscriptions: Vec<Subscription>,
    transfer_file_password: Entity<InputState>,
    transfer_file_confirm: Entity<InputState>,
    transfer_file_visible: bool,
    generated: Zeroizing<String>,
    generator: GeneratorUi,
    generator_options: generator_preferences::Options,
    generator_settings_error: String,
    generator_history_error: String,
    generated_history_body: Option<Entity<GeneratedHistoryDialogBody>>,
    generated_history_account: Option<ActiveAccount>,
    generated_history_confirm: bool,
    generated_history_generation: u64,
    generated_history_focus: gpui::FocusHandle,
    generator_draft: Option<GeneratorDraft>,
    generator_dialog_body: Option<Entity<GeneratorDialogBody>>,
    uri_match_confirmation: Option<UriMatchConfirmation>,
    generator_error: String,
    _generator_subscriptions: Vec<Subscription>,
    selected: Option<String>,
    navigation_scroll: gpui::ScrollHandle,
    details_scroll: gpui::ScrollHandle,
    details_focus: gpui::FocusHandle,
    details_was_open: bool,
    revealed: bool,
    revealed_fields: std::collections::HashSet<&'static str>,
    revealed_custom_fields: std::collections::HashSet<usize>,
    counted_custom_fields: std::collections::HashSet<usize>,
    editor: Option<Editor>,
    custom_field_dialog: Option<CustomFieldDialog>,
    custom_field_dialog_body: Option<Entity<CustomFieldDialogBody>>,
    search_query: String,
    search_debounce: Option<Task<()>>,
    parsed_search: harbor_vault::search::Query,
    search: Entity<InputState>,
    email: Entity<InputState>,
    master: Entity<InputState>,
    confirm: Entity<InputState>,
    master_visible: bool,
    confirm_visible: bool,
    otp: Entity<InputState>,
    address: Entity<InputState>,
    reprompt: Entity<InputState>,
    reprompt_visible: bool,
    reprompt_focus: gpui::FocusHandle,
    reprompt_dialog_body: Option<Entity<RepromptDialogBody>>,
    _reprompt_subscription: Option<Subscription>,
    reprompt_for: Option<String>,
    pending_row_copy: Option<row_copy_ui::PendingCopy>,
    row_menu: row_menu_ui::State,
    send: send_ui::State,
    row_copy_menu: Option<String>,
    row_copy_generation: u64,
    copy_appearance: row_copy_ui::Appearance,
    status: String,
    error: String,
    confirm_sign_out: bool,
    delete_confirmation: Option<DeleteTarget>,
    archive_confirmation: Option<String>,
    agent: agent::Shared,
    approvals: tokio::sync::mpsc::Receiver<agent::Approval>,
    pending_approval: Option<agent::Approval>,
    ssh_dialog_open: bool,
    agent_status: String,
    clipboard: Option<clipboard::OwnedCopy>,
    clipboard_delay: clipboard::Delay,
    timeout: TimeoutUi,
    minimize_on_copy: bool,
    clipboard_choice: Entity<SelectState<Vec<ClipboardChoice>>>,
    _clipboard_subscription: Subscription,
    last_input: Instant,
    _search_subscription: Subscription,
    _folder_search_subscription: Subscription,
    _folder_option_search_subscription: Subscription,
    _folder_keyboard_subscription: Subscription,
    _keyboard_subscription: Subscription,
    _auth_subscriptions: Vec<Subscription>,
    _timer: Task<()>,
}

fn input(
    window: &mut Window,
    cx: &mut App,
    label: &'static str,
    masked: bool,
) -> Entity<InputState> {
    cx.new(|cx| {
        InputState::new(window, cx)
            .placeholder(label)
            .masked(masked)
    })
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum GeneratorMode {
    Password,
    Passphrase,
    Username,
}
#[derive(Clone, Copy)]
enum GeneratorToggle {
    Uppercase,
    Lowercase,
    Numbers,
    Special,
    AvoidAmbiguous,
    Capitalize,
    IncludeNumber,
    WordCapitalize,
    WordIncludeNumber,
}
struct GeneratorUi {
    mode: GeneratorMode,
    password: generator::PasswordOptions,
    passphrase: generator::PassphraseOptions,
    length: Entity<InputState>,
    min_numbers: Entity<InputState>,
    min_special: Entity<InputState>,
    words: Entity<InputState>,
    separator: Entity<InputState>,
    username_type: Entity<SelectState<Vec<FormChoice>>>,
    email: Entity<InputState>,
    domain: Entity<InputState>,
    word_capitalize: bool,
    word_include_number: bool,
    catchall_website: bool,
    catchall_focus: [gpui::FocusHandle; 2],
    last_numbers: usize,
    last_special: usize,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum GeneratorTarget {
    Username,
    Password,
}
impl GeneratorTarget {
    fn index(self) -> usize {
        match self {
            Self::Username => 1,
            Self::Password => 2,
        }
    }
}
struct GeneratorDraft {
    target: GeneratorTarget,
    id: String,
    existing: bool,
    website: String,
    focus: gpui::FocusHandle,
}
struct GeneratorDialogBody {
    owner: gpui::WeakEntity<VaultUi>,
}
struct SettingsDialogBody {
    owner: gpui::WeakEntity<VaultUi>,
}
struct TransferDialogBody {
    owner: gpui::WeakEntity<VaultUi>,
}
struct PasswordHistoryDialogBody {
    owner: gpui::WeakEntity<VaultUi>,
}
struct GeneratedHistoryDialogBody {
    owner: gpui::WeakEntity<VaultUi>,
}
impl Render for GeneratedHistoryDialogBody {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let Some(owner) = self.owner.upgrade() else {
            return div().into_any_element();
        };
        owner.update(cx, |this, cx| {
            this.generated_history_view(window, cx).into_any_element()
        })
    }
}
impl Render for PasswordHistoryDialogBody {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let Some(owner) = self.owner.upgrade() else {
            return div().into_any_element();
        };
        owner.update(cx, |this, cx| {
            this.password_history_view(window, cx).into_any_element()
        })
    }
}
impl Render for TransferDialogBody {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let Some(owner) = self.owner.upgrade() else {
            return div().into_any_element();
        };
        owner.update(cx, |this, cx| {
            this.transfer_view(window, cx).into_any_element()
        })
    }
}
struct RepromptDialogBody {
    owner: gpui::WeakEntity<VaultUi>,
}
impl Render for RepromptDialogBody {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let Some(owner) = self.owner.upgrade() else {
            return div().into_any_element();
        };
        owner.update(cx, |this, cx| this.reprompt_form(cx).into_any_element())
    }
}
impl Render for SettingsDialogBody {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let Some(owner) = self.owner.upgrade() else {
            return div().into_any_element();
        };
        owner.update(cx, |this, cx| {
            this.settings_view(window, cx).into_any_element()
        })
    }
}
impl Render for GeneratorDialogBody {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let Some(owner) = self.owner.upgrade() else {
            return div().into_any_element();
        };
        owner.update(cx, |this, cx| {
            let Some(draft) = &this.generator_draft else {
                return div().into_any_element();
            };
            let focus = draft.focus.clone();
            let target = draft.target;
            let label = match this.generator.mode {
                GeneratorMode::Password => "Use this password",
                GeneratorMode::Passphrase => "Use this passphrase",
                GeneratorMode::Username
                    if this
                        .generator
                        .username_type
                        .read(cx)
                        .selected_value()
                        .is_some_and(|v| v.as_ref() != "word") =>
                {
                    "Use this email"
                }
                GeneratorMode::Username => "Use this username",
            };
            div()
                .key_context("HarborGenerator")
                .track_focus(&focus)
                .on_action(cx.listener(|this, _: &CancelGenerator, window, cx| {
                    this.close_draft_generator(window, cx);
                    cx.stop_propagation();
                }))
                .flex()
                .flex_col()
                .gap_4()
                .child(
                    div()
                        .id("draft-generator-scroll")
                        .max_h((window.viewport_size().height - px(260.)).max(px(160.)))
                        .overflow_y_scroll()
                        .child(this.generator_view(cx)),
                )
                .child(
                    div()
                        .flex()
                        .gap_2()
                        .child(
                            primary_action("use-generated", label)
                                .disabled(
                                    this.generated.is_empty()
                                        || !this.generator_error.is_empty()
                                        || !this.login_generator_allowed(target),
                                )
                                .on_click(cx.listener(|this, _, window, cx| {
                                    this.apply_draft_generator(window, cx)
                                })),
                        )
                        .child(action("cancel-generator", "Cancel").on_click(cx.listener(
                            |this, _, window, cx| this.close_draft_generator(window, cx),
                        ))),
                )
                .into_any_element()
        })
    }
}
impl GeneratorUi {
    fn preferred_mode(options: &generator_preferences::Options) -> GeneratorMode {
        match options.selected {
            generator_preferences::GeneratorType::Username => GeneratorMode::Username,
            generator_preferences::GeneratorType::Password => match options.kind {
                generator_preferences::PasswordType::Password => GeneratorMode::Password,
                generator_preferences::PasswordType::Passphrase => GeneratorMode::Passphrase,
            },
        }
    }
    fn new(window: &mut Window, cx: &mut App) -> Self {
        Self::with_options(&generator_preferences::Options::default(), window, cx)
    }

    fn with_options(
        options: &generator_preferences::Options,
        window: &mut Window,
        cx: &mut App,
    ) -> Self {
        let value = |label, text: &str, window: &mut Window, cx: &mut App| {
            let state = input(window, cx, label, false);
            state.update(cx, |state, cx| state.set_value(text.to_owned(), window, cx));
            state
        };
        Self {
            mode: Self::preferred_mode(options),
            password: options.password,
            passphrase: options.passphrase.clone(),
            length: value("Length", &options.password.length.to_string(), window, cx),
            min_numbers: value(
                "Minimum numbers",
                &options.password.min_numbers.to_string(),
                window,
                cx,
            ),
            min_special: value(
                "Minimum special characters",
                &options.password.min_special.to_string(),
                window,
                cx,
            ),
            words: value(
                "Number of words",
                &options.passphrase.words.to_string(),
                window,
                cx,
            ),
            separator: value("Word separator", &options.passphrase.separator, window, cx),
            username_type: cx.new(|cx| {
                let choices = [
                    ("word", "Random word"),
                    ("plus", "Plus addressed email"),
                    ("catchall", "Catch-all email"),
                ]
                .into_iter()
                .map(|(value, label)| FormChoice {
                    value: value.into(),
                    label: label.into(),
                })
                .collect::<Vec<_>>();
                let mut state = SelectState::new(choices, None, window, cx);
                state.set_selected_value(
                    &SharedString::from(options.username.kind.ui_value()),
                    window,
                    cx,
                );
                state
            }),
            email: value("Email", &options.username.email, window, cx),
            domain: value("Domain name", &options.username.domain, window, cx),
            word_capitalize: options.username.word_capitalize,
            word_include_number: options.username.word_include_number,
            catchall_website: options.username.catchall_website,
            catchall_focus: [cx.focus_handle(), cx.focus_handle()],
            last_numbers: options.password.min_numbers.max(1),
            last_special: options.password.min_special.max(1),
        }
    }
}

struct AccountScan {
    catalog: server::SavedAccounts,
    active: Option<ActiveAccount>,
}

fn saved_account_scan(path: PathBuf) -> Receiver<Result<AccountScan>> {
    let (sender, receiver) = mpsc::channel();
    std::thread::spawn(move || {
        // A closed window no longer needs discovery results.
        let result = DesktopVault::known_accounts(&path).map(|mut catalog| {
            let active = match account_state::load(&path) {
                Ok(active) => account_state::resolve(active, &catalog.accounts, path.exists()),
                Err(error) => {
                    catalog
                        .errors
                        .push(format!("Cannot restore startup account: {error:#}"));
                    None
                }
            };
            AccountScan { catalog, active }
        });
        let _ = sender.send(result);
    });
    receiver
}

impl VaultUi {
    fn custom_input(
        original: harbor_vault::custom_fields::Field,
        id: usize,
        kind: Kind,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> CustomInput {
        use harbor_vault::custom_fields::FieldType;
        let mut subscriptions = Vec::new();
        let edited = std::rc::Rc::new(std::cell::Cell::new(false));
        let control = match original.kind {
            FieldType::Boolean => CustomControl::Boolean(original.checked()),
            FieldType::Linked => {
                let mut choices = harbor_vault::custom_fields::linked_options(kind)
                    .into_iter()
                    .map(|(id, label)| FormChoice {
                        value: id.to_string().into(),
                        label: label.into(),
                    })
                    .collect::<Vec<_>>();
                let selected = original
                    .linked_id
                    .map(|id| id.to_string())
                    .unwrap_or_default();
                if !choices
                    .iter()
                    .any(|choice| choice.value.as_ref() == selected)
                {
                    choices.push(FormChoice {
                        value: selected.clone().into(),
                        label: "Unavailable linked field (keep current)".into(),
                    });
                }
                let state = cx.new(|cx| {
                    let mut state = SelectState::new(SearchableVec::new(choices), None, window, cx);
                    state.set_selected_value(&SharedString::from(selected), window, cx);
                    state
                });
                subscriptions.push(cx.subscribe(
                    &state,
                    |_,
                     _,
                     _: &gpui_component::select::SelectEvent<SearchableVec<FormChoice>>,
                     cx| cx.notify(),
                ));
                CustomControl::Linked(state)
            }
            FieldType::Unsupported => CustomControl::Unsupported,
            _ => {
                let state = input(
                    window,
                    cx,
                    "Custom field value",
                    original.kind == FieldType::Hidden,
                );
                state.update(cx, |state, cx| {
                    state.set_value(
                        harbor_vault::custom_fields::single_line(
                            original.value.as_deref().unwrap_or_default(),
                        ),
                        window,
                        cx,
                    )
                });
                let initial = Zeroizing::new(harbor_vault::custom_fields::single_line(
                    original.value.as_deref().unwrap_or_default(),
                ));
                let changed = edited.clone();
                subscriptions.push(cx.subscribe_in(
                    &state,
                    window,
                    move |_, state, event, window, cx| {
                        if matches!(event, InputEvent::Change) {
                            let raw = Zeroizing::new(state.read(cx).value().to_string());
                            let clean =
                                Zeroizing::new(harbor_vault::custom_fields::single_line(&raw));
                            if clean.as_str() != initial.as_str() || raw.as_str() != clean.as_str()
                            {
                                changed.set(true);
                            }
                            if raw.as_str() != clean.as_str() {
                                state.update(cx, |state, cx| {
                                    state.set_value(clean.to_string(), window, cx)
                                });
                            }
                        }
                        cx.notify();
                    },
                ));
                CustomControl::Text(state)
            }
        };
        CustomInput {
            original,
            control,
            id,
            revealed: false,
            edited,
            _subscriptions: subscriptions,
        }
    }

    fn custom_sensitive(&self, editor: &Editor) -> bool {
        let source = editor
            .clone_source
            .as_deref()
            .unwrap_or(&editor.original.id);
        !self.remote
            || !self.data.items.iter().any(|item| item.id == source)
            || self
                .backend
                .as_ref()
                .is_some_and(|backend| backend.can_reveal(source))
    }

    fn close_custom_field(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let index = self
            .custom_field_dialog
            .take()
            .and_then(|dialog| dialog.index);
        self.custom_field_dialog_body = None;
        window.close_dialog(cx);
        if let Some(editor) = &self.editor {
            if let Some(CustomInput {
                control: CustomControl::Text(state),
                ..
            }) = index.and_then(|index| editor.custom_fields.get(index))
            {
                state.update(cx, |state, cx| state.focus(window, cx));
            } else {
                editor.fields[0].update(cx, |state, cx| state.focus(window, cx));
            }
        }
        cx.notify();
    }

    fn open_custom_field(
        &mut self,
        index: Option<usize>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        use harbor_vault::custom_fields::FieldType;
        let Some(editor) = &self.editor else {
            return;
        };
        if self.job.is_some() || self.custom_field_dialog.is_some() {
            return;
        }
        let sensitive = self.custom_sensitive(editor);
        if index.is_some_and(|index| {
            editor
                .custom_fields
                .get(index)
                .is_none_or(|field| !field.original.editable(sensitive))
        }) {
            return;
        }
        let choices = [
            FieldType::Text,
            FieldType::Hidden,
            FieldType::Boolean,
            FieldType::Linked,
        ]
        .into_iter()
        .filter(|kind| {
            (*kind != FieldType::Hidden || sensitive)
                && (*kind != FieldType::Linked
                    || !harbor_vault::custom_fields::linked_options(editor.original.kind)
                        .is_empty())
        })
        .map(|kind| FormChoice {
            value: kind.wire().unwrap().to_string().into(),
            label: kind.label().into(),
        })
        .collect::<Vec<_>>();
        let kind = cx.new(|cx| {
            let mut state = SelectState::new(SearchableVec::new(choices), None, window, cx);
            state.set_selected_value(&SharedString::from("0"), window, cx);
            state
        });
        let label = input(window, cx, "Field label", false);
        let edited = std::rc::Rc::new(std::cell::Cell::new(false));
        let initial = Zeroizing::new(
            index
                .and_then(|index| editor.custom_fields.get(index))
                .map(|field| harbor_vault::custom_fields::single_line(&field.original.name))
                .unwrap_or_default(),
        );
        if let Some(field) = index.and_then(|index| editor.custom_fields.get(index)) {
            label.update(cx, |state, cx| {
                state.set_value(
                    harbor_vault::custom_fields::single_line(&field.original.name),
                    window,
                    cx,
                )
            });
        }
        let changed = edited.clone();
        let subscription =
            cx.subscribe_in(&label, window, move |this, state, event, window, cx| {
                if matches!(event, InputEvent::Change) {
                    let raw = Zeroizing::new(state.read(cx).value().to_string());
                    let clean = Zeroizing::new(harbor_vault::custom_fields::single_line(&raw));
                    if clean.as_str() != initial.as_str() || clean.as_str() != raw.as_str() {
                        changed.set(true);
                    }
                    if clean.as_str() != raw.as_str() {
                        state.update(cx, |state, cx| {
                            state.set_value(clean.to_string(), window, cx)
                        });
                    }
                    if let Some(dialog) = &mut this.custom_field_dialog {
                        dialog.error.clear();
                    }
                    if let Some(body) = &this.custom_field_dialog_body {
                        body.update(cx, |_, cx| cx.notify());
                    }
                }
                if matches!(event, InputEvent::PressEnter { .. })
                    && state.read(cx).focus_handle(cx).is_focused(window)
                {
                    this.submit_custom_field(false, window, cx);
                }
            });
        let kind_subscription = cx.subscribe(&kind, |this, _, event, cx| {
            if matches!(event, gpui_component::select::SelectEvent::Confirm(_))
                && let Some(body) = &this.custom_field_dialog_body
            {
                body.update(cx, |_, cx| cx.notify());
            }
        });
        self.custom_field_dialog = Some(CustomFieldDialog {
            index,
            label: label.clone(),
            kind,
            focus: cx.focus_handle(),
            error: String::new(),
            edited,
            _subscriptions: vec![subscription, kind_subscription],
        });
        let owner = cx.entity().downgrade();
        let body = cx.new(|_| CustomFieldDialogBody {
            owner: owner.clone(),
        });
        self.custom_field_dialog_body = Some(body.clone());
        window.defer(cx, move |window, cx| {
            let _ = owner.update(cx, |this, cx| {
                if this.custom_field_dialog.is_none() {
                    return;
                }
                window.open_dialog(cx, move |dialog, _, _| {
                    dialog
                        .title(if index.is_some() {
                            "Edit field"
                        } else {
                            "Add field"
                        })
                        .w(px(520.))
                        .keyboard(false)
                        .close_button(false)
                        .overlay_closable(false)
                        .child(body.clone())
                        .footer(|_, _, _, _| Vec::<gpui::AnyElement>::new())
                });
                label.update(cx, |state, cx| state.focus(window, cx));
                cx.notify();
            });
        });
        cx.notify();
    }

    fn submit_custom_field(&mut self, delete: bool, window: &mut Window, cx: &mut Context<Self>) {
        let Some(dialog) = &self.custom_field_dialog else {
            return;
        };
        if self.job.is_some() {
            return;
        }
        let index = dialog.index;
        let mut name = dialog.label.read(cx).value().to_string();
        let kind = harbor_vault::custom_fields::FieldType::from_wire(
            dialog
                .kind
                .read(cx)
                .selected_value()
                .and_then(|value| value.parse().ok()),
        );
        let Some(editor) = &self.editor else {
            return;
        };
        if !dialog.edited.get()
            && let Some(field) = index.and_then(|index| editor.custom_fields.get(index))
        {
            name.clone_from(&field.original.name);
        }
        let sensitive = self.custom_sensitive(editor);
        let result = (|| -> Result<()> {
            anyhow::ensure!(delete || !name.is_empty(), "Field label is required");
            anyhow::ensure!(name.len() <= 1024, "Field label is too large");
            if let Some(index) = index {
                let field = editor
                    .custom_fields
                    .get(index)
                    .context("Custom field no longer exists")?;
                anyhow::ensure!(
                    field.original.editable(sensitive),
                    "This field cannot be changed"
                );
            } else {
                anyhow::ensure!(
                    !delete
                        && (kind != harbor_vault::custom_fields::FieldType::Hidden || sensitive),
                    "This field type is restricted"
                );
            }
            Ok(())
        })();
        if let Err(error) = result {
            self.custom_field_dialog.as_mut().unwrap().error = error.to_string();
            if let Some(body) = &self.custom_field_dialog_body {
                body.update(cx, |_, cx| cx.notify());
            }
            cx.notify();
            return;
        }
        let editor = self.editor.as_mut().unwrap();
        if let Some(index) = index {
            if delete {
                editor.custom_fields.remove(index);
            } else {
                editor.custom_fields[index].original.name = name;
            }
        } else {
            match harbor_vault::custom_fields::Field::new(kind, name, editor.original.kind) {
                Ok(field) => {
                    let id = editor.next_custom_id;
                    editor.next_custom_id += 1;
                    editor.custom_fields.push(Self::custom_input(
                        field,
                        id,
                        editor.original.kind,
                        window,
                        cx,
                    ));
                }
                Err(error) => {
                    self.custom_field_dialog.as_mut().unwrap().error = error.to_string();
                    if let Some(body) = &self.custom_field_dialog_body {
                        body.update(cx, |_, cx| cx.notify());
                    }
                    return;
                }
            }
        }
        self.close_custom_field(window, cx);
        if index.is_none()
            && let Some(CustomInput {
                control: CustomControl::Text(state),
                ..
            }) = self
                .editor
                .as_ref()
                .and_then(|editor| editor.custom_fields.last())
        {
            state.update(cx, |state, cx| state.focus(window, cx));
        }
        cx.notify();
    }

    fn custom_fields_editor(&self, editor: &Editor, cx: &mut Context<Self>) -> impl IntoElement {
        use harbor_vault::custom_fields::FieldType;
        let sensitive = self.custom_sensitive(editor);
        let busy = self.job.is_some();
        let mut form = div()
            .flex()
            .flex_col()
            .gap_3()
            .child(div().text_lg().child("Custom fields"));
        for (index, row) in editor.custom_fields.iter().enumerate() {
            let editable = row.original.editable(sensitive);
            let id = row.id;
            let focus = match &row.control {
                CustomControl::Text(state) => Some(state.read(cx).focus_handle(cx)),
                CustomControl::Linked(state) => Some(state.read(cx).focus_handle(cx)),
                _ => None,
            };
            let control = match &row.control {
                CustomControl::Text(state) => Input::new(state)
                    .disabled(busy || !editable)
                    .when(row.original.kind == FieldType::Hidden, |input| {
                        input.font_family("Consolas")
                    })
                    .into_any_element(),
                CustomControl::Boolean(checked) => {
                    Checkbox::new(SharedString::from(format!("custom-bool-{id}")))
                        .label(row.original.name.clone())
                        .checked(*checked)
                        .disabled(busy || !editable)
                        .on_click(cx.listener(move |this, checked, _, cx| {
                            if this.job.is_some() {
                                return;
                            }
                            if let Some(row) = this
                                .editor
                                .as_mut()
                                .and_then(|editor| editor.custom_fields.get_mut(index))
                            {
                                row.control = CustomControl::Boolean(*checked);
                            }
                            cx.notify();
                        }))
                        .into_any_element()
                }
                CustomControl::Linked(state) => Select::new(state)
                    .w_full()
                    .disabled(busy || !editable)
                    .into_any_element(),
                CustomControl::Unsupported => div()
                    .child("Unsupported custom field retained unchanged.")
                    .into_any_element(),
            };
            form = form.child(
                div()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .rounded_lg()
                    .border_1()
                    .border_color(rgb(LINE))
                    .p_3()
                    .when(row.original.kind != FieldType::Boolean, |el| {
                        el.child(
                            div()
                                .text_xs()
                                .child(row.original.name.clone())
                                .on_mouse_down(gpui::MouseButton::Left, move |_, window, _| {
                                    if let Some(focus) = &focus {
                                        focus.focus(window);
                                    }
                                }),
                        )
                    })
                    .child(control)
                    .child(
                        div()
                            .flex()
                            .flex_wrap()
                            .gap_2()
                            .when(row.original.kind == FieldType::Hidden && editable, |el| {
                                el.child(
                                    action(
                                        SharedString::from(format!("custom-eye-{id}")),
                                        if row.revealed { "Hide" } else { "Show" },
                                    )
                                    .disabled(busy)
                                    .on_click(cx.listener(
                                        move |this, _, window, cx| {
                                            if this.job.is_some() {
                                                return;
                                            }
                                            let allowed =
                                                this.editor.as_ref().is_some_and(|editor| {
                                                    editor.custom_fields.get(index).is_some_and(
                                                        |row| {
                                                            row.original.editable(
                                                                this.custom_sensitive(editor),
                                                            )
                                                        },
                                                    )
                                                });
                                            if allowed
                                                && let Some(row) =
                                                    this.editor.as_mut().and_then(|editor| {
                                                        editor.custom_fields.get_mut(index)
                                                    })
                                            {
                                                row.revealed = !row.revealed;
                                                if let CustomControl::Text(state) = &row.control {
                                                    state.update(cx, |state, cx| {
                                                        state.set_masked(!row.revealed, window, cx)
                                                    });
                                                }
                                                if row.revealed {
                                                    this.record_editor_event(Some(
                                                    server::CipherEventKind::HiddenFieldRevealed,
                                                ));
                                                }
                                            }
                                            cx.notify();
                                        },
                                    )),
                                )
                            })
                            .when(editable, |el| {
                                el.child(
                                    action(
                                        SharedString::from(format!("custom-label-{id}")),
                                        "Edit label",
                                    )
                                    .disabled(busy)
                                    .on_click(cx.listener(
                                        move |this, _, window, cx| {
                                            this.open_custom_field(Some(index), window, cx)
                                        },
                                    )),
                                )
                            })
                            .when(editable && editor.custom_fields.len() > 1, |el| {
                                el.children([false, true].into_iter().map(|down| {
                                    action(
                                        SharedString::from(format!("custom-move-{id}-{down}")),
                                        if down { "Move down" } else { "Move up" },
                                    )
                                    .disabled(
                                        busy || if down {
                                            index + 1 >= editor.custom_fields.len()
                                        } else {
                                            index == 0
                                        },
                                    )
                                    .on_click(cx.listener(
                                        move |this, _, _, cx| {
                                            if this.job.is_some() {
                                                return;
                                            }
                                            let allowed =
                                                this.editor.as_ref().is_some_and(|editor| {
                                                    editor.custom_fields.get(index).is_some_and(
                                                        |row| {
                                                            row.original.editable(
                                                                this.custom_sensitive(editor),
                                                            )
                                                        },
                                                    )
                                                });
                                            if allowed && let Some(editor) = &mut this.editor {
                                                let to = if down {
                                                    index + 1
                                                } else {
                                                    index.saturating_sub(1)
                                                };
                                                if to < editor.custom_fields.len() {
                                                    editor.custom_fields.swap(index, to);
                                                }
                                            }
                                            cx.notify();
                                        },
                                    ))
                                }))
                            }),
                    ),
            );
        }
        form.child(
            action("custom-add", "+ Add field").disabled(busy).on_click(
                cx.listener(|this, _, window, cx| this.open_custom_field(None, window, cx)),
            ),
        )
    }

    fn new(backend: DesktopVault, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let path = backend.path().to_path_buf();
        #[cfg(target_os = "windows")]
        let capture = CaptureUi::new(window, cx);
        #[cfg(target_os = "windows")]
        let (sharing, sharing_notice) = match harbor_vault::native_messaging::default_scope()
            .and_then(|scope| {
                harbor_vault::shared_unlock_runtime::Runtime::start(path.clone(), &scope)
            }) {
            Ok(runtime) => (Some(runtime), String::new()),
            Err(error) => (None, format!("Shared unlock is unavailable: {error:#}")),
        };
        #[cfg(not(target_os = "windows"))]
        let sharing_notice = String::new();
        #[cfg(target_os = "windows")]
        let browser_registration = {
            let (send, receive) = mpsc::channel();
            std::thread::spawn(move || {
                let _ = send.send(harbor_vault::browser_host::register_current());
            });
            Some(receive)
        };
        let local_exists = path.exists();
        let account_scan = Some(saved_account_scan(path.clone()));
        let (prefs, login_preference_notice) = match harbor_vault::login_prefs::load(&path) {
            Ok(prefs) => (prefs, String::new()),
            Err(error) => (None, format!("Cannot restore sign-in choice: {error:#}")),
        };
        let server_choice = prefs
            .as_ref()
            .map_or("Bitwarden US", |p| server_choice_of(&p.server_choice));
        let prefs_address = prefs.as_ref().map(|p| p.address.clone()).unwrap_or_default();
        let prefs_email = prefs.as_ref().map(|p| p.email.clone()).unwrap_or_default();
        let agent = std::sync::Arc::new(std::sync::Mutex::new(agent::State::default()));
        let (approval_tx, approvals) = tokio::sync::mpsc::channel(8);
        agent::spawn(agent.clone(), approval_tx);
        let search = input(window, cx, "Search vault", false);
        let transfer_format = cx.new(|cx| {
            let mut state = SelectState::new(
                vec![
                    TransferChoice(vault_transfer::TransferFormat::Json),
                    TransferChoice(vault_transfer::TransferFormat::Csv),
                    TransferChoice(vault_transfer::TransferFormat::PasswordProtectedJson),
                ],
                None,
                window,
                cx,
            );
            state.set_selected_value(&vault_transfer::TransferFormat::Json, window, cx);
            state
        });
        let transfer_format_subscription = cx.subscribe_in(
            &transfer_format,
            window,
            |this,
             _,
             event: &gpui_component::select::SelectEvent<Vec<TransferChoice>>,
             window,
             cx| {
                if matches!(event, gpui_component::select::SelectEvent::Confirm(_)) {
                    if this.transfer_mode == Some(TransferMode::Import) {
                        this.transfer_path = None;
                    }
                    this.reset_transfer_password(window, cx);
                    this.error.clear();
                    this.status.clear();
                    this.notify_folder_dialog(cx);
                    cx.notify();
                }
            },
        );
        let clipboard_choice = cx.new(|cx| {
            let mut state = SelectState::new(
                clipboard::Delay::ALL
                    .into_iter()
                    .map(ClipboardChoice)
                    .collect::<Vec<_>>(),
                None,
                window,
                cx,
            );
            state.set_selected_value(&clipboard::Delay::default(), window, cx);
            state
        });
        let clipboard_subscription =
            cx.subscribe_in(&clipboard_choice, window, |this, _, event, window, cx| {
                if let gpui_component::select::SelectEvent::Confirm(Some(delay)) = event {
                    this.save_clipboard_delay(*delay, window, cx);
                }
            });
        let timeout = TimeoutUi::new(window, cx);
        let search_subscription = cx.subscribe_in(&search, window, |this, state, event, _, cx| {
            if matches!(event, InputEvent::Change) {
                this.search_debounce = None;
                this.last_input = Instant::now();
                if this.opened && this.page == "Vault" {
                    let mut query = Zeroizing::new(state.read(cx).value().to_string());
                    this.search_debounce = Some(cx.spawn(async move |weak, cx| {
                        Timer::after(Duration::from_millis(100)).await;
                        let _ = weak.update(cx, |this, cx| {
                            if !this.opened
                                || this.search.read(cx).value().as_ref() != query.as_str()
                                || this.search_query == *query
                            {
                                return;
                            }
                            this.search_query.zeroize();
                            this.search_query = std::mem::take(&mut *query);
                            this.parsed_search =
                                harbor_vault::search::Query::new(&this.search_query);
                            this.reconcile_selection();
                            this.revealed = false;
                            this.revealed_fields.clear();
                            this.revealed_custom_fields.clear();
                            this.counted_custom_fields.clear();
                            cx.notify();
                        });
                    }));
                }
            }
        });
        let vault_window = window.window_handle().window_id();
        let folder_search = input(window, cx, "Search folders", false);
        let folder_search_subscription =
            cx.subscribe(&folder_search, |this, _, event: &InputEvent, cx| {
                if matches!(event, InputEvent::Change) {
                    this.last_input = Instant::now();
                    cx.notify();
                }
            });
        let keyboard_view = cx.entity().downgrade();
        let folder_keyboard = cx.new(|_| FolderKeyboard::default());
        let folder_keyboard_subscription = cx.observe(&folder_keyboard, |_, _, cx| cx.notify());
        let folder_option_search = input(window, cx, "Search folders", false);
        let folder_option_search_subscription =
            cx.subscribe(&folder_option_search, |this, _, event: &InputEvent, cx| {
                if matches!(event, InputEvent::Change) {
                    this.last_input = Instant::now();
                    cx.notify();
                }
            });
        let keyboard_subscription = cx.intercept_keystrokes(move |event, window, cx| {
            if window.window_handle().window_id() != vault_window {
                return;
            }
            let modifiers = event.keystroke.modifiers;
            let lock_shortcut = event.keystroke.key == "l"
                && (modifiers
                    == gpui::Modifiers {
                        control: true,
                        ..Default::default()
                    }
                    || (cfg!(target_os = "macos")
                        && modifiers
                            == gpui::Modifiers {
                                platform: true,
                                ..Default::default()
                            }));
            let _ = keyboard_view.update(cx, |this, cx| {
                this.restore_pending = false;
                this.last_input = Instant::now();
                if lock_shortcut {
                    this.lock(window, cx);
                    cx.stop_propagation();
                }
            });
        });
        let timer = cx.spawn_in(window, async move |weak, cx| {
            loop {
                Timer::after(Duration::from_millis(100)).await;
                if weak
                    .update_in(cx, |this, window, cx| {
                        this.poll(window, cx);
                        this.poll_accounts(window, cx);
                        #[cfg(target_os = "windows")]
                        this.poll_browser_registration(cx);
                        #[cfg(target_os = "windows")]
                        this.poll_sharing(cx);
                        this.poll_device_login(cx);
                        this.poll_sso_device(cx);
                        if this.job.is_none()
                            && this
                                .backend
                                .as_mut()
                                .is_some_and(|backend| backend.expire_login())
                        {
                            this.lock(window, cx);
                            this.error = "Login session expired. Sign in again.".into();
                        }
                        if this
                            .login_deadline
                            .is_some_and(|deadline| deadline < Instant::now())
                            && this
                                .login_control
                                .as_ref()
                                .is_none_or(|control| !control.has_token_response())
                        {
                            this.cancel_pending_login(window, cx);
                            this.error = "Login session expired. Sign in again.".into();
                        }
                        this.poll_ssh(window, cx);
                        if this
                            .clipboard
                            .as_ref()
                            .is_some_and(|owned| owned.expired(Instant::now()))
                        {
                            this.clear_clipboard(cx);
                        }
                        let second = chrono::Utc::now().timestamp();
                        if this.opened && this.selected.is_some() && this.code_second != second {
                            this.code_second = second;
                            cx.notify();
                        }
                        #[cfg(target_os = "windows")]
                        let shared_waiting = this
                            .job
                            .as_ref()
                            .is_some_and(|job| matches!(job.kind, JobKind::SharedApply));
                        #[cfg(not(target_os = "windows"))]
                        let shared_waiting = false;
                        if !shared_waiting
                            && this
                                .sharing_suppressed_until
                                .is_none_or(|until| until <= Instant::now())
                            && (this.opened || this.job.as_ref().is_some_and(|job| !job.cancelled))
                            && this
                                .timeout
                                .applied
                                .expired(this.last_input.elapsed(), window.is_window_active())
                        {
                            this.lock(window, cx);
                        }
                        this.poll_inactive_timeout(window, cx);
                        this.poll_background_sync(window, cx);
                        this.poll_ownership(window, cx);
                        this.poll_ownership_events(window, cx);
                    })
                    .is_err()
                {
                    break;
                }
            }
        });
        let mut this = Self {
            #[cfg(target_os = "windows")]
            capture,
            #[cfg(target_os = "windows")]
            sharing,
            #[cfg(target_os = "windows")]
            sharing_effect: None,
            #[cfg(target_os = "windows")]
            sharing_selected: None,
            sharing_notice,
            #[cfg(target_os = "windows")]
            browser_registration,
            browser_notice: String::new(),
            window_notice: String::new(),
            sharing_suppressed_until: None,
            code_second: 0,
            background_sync_checked: Instant::now(),
            account_sessions: backend.account_sessions(),
            backend: Some(backend),
            path,
            data: Contents::default(),
            folders: FolderScope::default(),
            vault_directory: ScopeDirectory::default(),
            creation_options: Default::default(),
            vault_scope: VaultScope::All,
            selected_folders: Vec::new(),
            managed_folder_selection: Vec::new(),
            selected_items: Vec::new(),
            item_scroll: gpui::UniformListScrollHandle::new(),
            item_list_focus: cx.focus_handle().tab_stop(true),
            item_cursor: None,
            item_batch: None,
            item_batch_body: None,
            batch_password: input(window, cx, "Master password", true),
            folder_in_view: None,
            folder_cards_open: true,
            folder_cards_expanded: false,
            folder_card_ids: Vec::new(),
            folder_card_columns: 3,
            folder_grid_width: 0.0,
            folder_card_focus: Vec::new(),
            folder_section_focus: cx.focus_handle(),
            folder_overflow_focus: cx.focus_handle(),
            folder_reveal_focus: None,
            folders_open: false,
            account_menu_open: false,
            expanded_folder_options: Default::default(),
            folder_option_search,
            folder_keyboard,
            folder_dialog: None,
            folder_dialog_body: None,
            folder_search,
            opened: false,
            online_account: None,
            remote: false,
            server_mode: prefs.as_ref().is_some_and(|p| p.server_mode),
            saved_mode: false,
            auth_route: AuthRoute::Credentials,
            signup_view: None,
            signup_name: input(window, cx, "Name (optional)", false),
            signup_hint: input(window, cx, "Master password hint (optional)", false),
            signup_link: input(window, cx, "Paste your email verification link", true),
            signup_marketing: true,
            signup_breaches: true,
            signup_score: None,
            change_view: None,
            change_current: input(window, cx, "Current master password", true),
            change_current_visible: false,
            sso_view: None,
            device_view: None,
            known_device: None,
            known_lookup: None,
            sso_focus: cx.focus_handle(),
            login_step: None,
            login_remember: false,
            login_methods: Vec::new(),
            login_email_hint: None,
            login_deadline: None,
            login_control: None,
            saved_accounts: Vec::new(),
            account_errors: Vec::new(),
            account_scan,
            accounts_reload: false,
            restore_pending: prefs.as_ref().is_none_or(|p| p.server_mode),
            prefs_loaded: prefs.is_some(),
            host_ready: server_choice == "Self-hosted" && !prefs_address.is_empty(),
            preference_notice: login_preference_notice,
            server_choice,
            local_exists,
            job: None,
            filter: Filter::All,
            page: "Vault",
            settings_tab: 0,
            settings_focus: cx.focus_handle(),
            settings_dialog_body: None,
            login_approval_review: None,
            login_approval_body: None,
            login_approval_focus: cx.focus_handle(),
            history_dialog_body: None,
            history_item: None,
            history_focus: cx.focus_handle(),
            transfer_mode: None,
            transfer_dialog_body: None,
            transfer_picker: None,
            attachment_picker: Default::default(),
            ownership: Default::default(),
            transfer_generation: 0,
            transfer_path: None,
            transfer_format,
            _transfer_format_subscription: transfer_format_subscription,
            transfer_password: input(window, cx, "Master password", true),
            transfer_password_visible: false,
            transfer_focus: cx.focus_handle(),
            transfer_subscriptions: Vec::new(),
            transfer_file_password: input(window, cx, "File password", true),
            transfer_file_confirm: input(window, cx, "Confirm file password", true),
            transfer_file_visible: false,
            generated: Zeroizing::new(String::new()),
            generator: GeneratorUi::new(window, cx),
            generator_options: Default::default(),
            generator_settings_error: String::new(),
            generator_history_error: String::new(),
            generated_history_body: None,
            generated_history_account: None,
            generated_history_confirm: false,
            generated_history_generation: 0,
            generated_history_focus: cx.focus_handle(),
            generator_draft: None,
            generator_dialog_body: None,
            uri_match_confirmation: None,
            generator_error: String::new(),
            _generator_subscriptions: Vec::new(),
            selected: None,
            navigation_scroll: gpui::ScrollHandle::new(),
            details_scroll: gpui::ScrollHandle::new(),
            details_focus: cx.focus_handle(),
            details_was_open: false,
            revealed: false,
            revealed_fields: Default::default(),
            revealed_custom_fields: Default::default(),
            counted_custom_fields: Default::default(),
            editor: None,
            custom_field_dialog: None,
            custom_field_dialog_body: None,
            search_query: String::new(),
            search_debounce: None,
            parsed_search: Default::default(),
            search,
            email: {
                let email = input(window, cx, "Email", false);
                if !prefs_email.is_empty() {
                    email.update(cx, |state, cx| state.set_value(prefs_email.clone(), window, cx));
                }
                email
            },
            master: input(window, cx, "Master password", true),
            confirm: input(window, cx, "Confirm master password", true),
            master_visible: false,
            confirm_visible: false,
            otp: input(window, cx, "Authenticator code (optional)", true),
            address: {
                let address = input(window, cx, "https://vault.example.com", false);
                if !prefs_address.is_empty() {
                    address.update(cx, |state, cx| state.set_value(prefs_address.clone(), window, cx));
                }
                address
            },
            reprompt: input(window, cx, "Master password", true),
            reprompt_visible: false,
            reprompt_focus: cx.focus_handle(),
            reprompt_dialog_body: None,
            _reprompt_subscription: None,
            reprompt_for: None,
            pending_row_copy: None,
            row_menu: row_menu_ui::State::default(),
            send: send_ui::State::default(),
            row_copy_menu: None,
            row_copy_generation: 0,
            copy_appearance: row_copy_ui::Appearance::new(),
            status: String::new(),
            error: String::new(),
            confirm_sign_out: false,
            delete_confirmation: None,
            archive_confirmation: None,
            agent,
            approvals,
            pending_approval: None,
            ssh_dialog_open: false,
            agent_status: "Disabled".into(),
            clipboard: None,
            clipboard_delay: clipboard::Delay::default(),
            timeout,
            minimize_on_copy: false,
            clipboard_choice,
            _clipboard_subscription: clipboard_subscription,
            last_input: Instant::now(),
            _search_subscription: search_subscription,
            _folder_search_subscription: folder_search_subscription,
            _folder_option_search_subscription: folder_option_search_subscription,
            _folder_keyboard_subscription: folder_keyboard_subscription,
            _keyboard_subscription: keyboard_subscription,
            _auth_subscriptions: Vec::new(),
            _timer: timer,
        };
        this.bind_auth_inputs(window, cx);
        this.bind_generator_inputs(window, cx);
        this
    }

    fn bind_auth_inputs(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self._auth_subscriptions = [
            self.email.clone(),
            self.address.clone(),
            self.master.clone(),
            self.confirm.clone(),
            self.otp.clone(),
            self.signup_name.clone(),
            self.signup_hint.clone(),
            self.signup_link.clone(),
            self.change_current.clone(),
        ]
        .into_iter()
        .map(|state| {
            cx.subscribe_in(
                &state,
                window,
                |this, state, event: &InputEvent, window, cx| {
                    let identity_input = state == &this.email || state == &this.address;
                    if identity_input && matches!(event, InputEvent::Change) {
                        this.clear_known_device_lookup();
                    }
                    if identity_input && matches!(event, InputEvent::Blur) {
                        this.check_known_device(cx);
                    }
                    if matches!(event, InputEvent::Change) {
                        this.restore_pending = false;
                        if this.auth_route == AuthRoute::Sso
                            && this.sso_view.as_ref().is_some_and(|view| {
                                view.step == harbor_vault::sso::Step::SetMasterPassword
                            })
                        {
                            this.refresh_initial_password_score(cx);
                        }
                        if this.auth_route == AuthRoute::Signup
                            || this.auth_route == AuthRoute::PasswordChange
                        {
                            this.refresh_signup_score(cx);
                        }
                        cx.notify();
                    }
                    if matches!(event, InputEvent::PressEnter { .. })
                        && !this.opened
                        && this.job.is_none()
                        && this.auth_route != AuthRoute::Device
                    {
                        if this.auth_route == AuthRoute::Sso {
                            this.submit_sso(window, cx);
                        } else if this.auth_route == AuthRoute::PasswordChange {
                            this.submit_password_change(window, cx);
                        } else if this.auth_route == AuthRoute::Signup {
                            this.submit_signup(window, cx);
                        } else if this.auth_route == AuthRoute::PasswordHint {
                            this.request_password_hint(window, cx);
                        } else if this.login_step.is_some() {
                            this.submit_login_code(window, cx);
                        } else {
                            this.unlock(window, cx);
                        }
                    }
                },
            )
        })
        .collect();
    }

    fn reconcile_selection(&mut self) {
        self.selected_items.retain(|id| {
            self.vault_directory.visible(id) && self.data.items.iter().any(|item| &item.id == id)
        });
        let roots = self
            .folders
            .rows(None, &self.data.items)
            .unwrap_or_default();
        self.managed_folder_selection
            .retain(|id| roots.iter().any(|row| &row.id == id));
        let selected = self.search_rows(true).map(|rows| {
            let contains = |id: &Option<String>| {
                id.as_ref()
                    .is_some_and(|id| rows.iter().any(|index| &self.data.items[*index].id == id))
            };
            let shown_detail = self.selected.as_ref().is_some_and(|id| {
                !self.vault_directory.visible(id)
                    && self.data.items.iter().any(|item| &item.id == id)
            });
            (
                contains(&self.selected) || shown_detail,
                contains(&self.item_cursor),
            )
        });
        match selected {
            Ok((selected, cursor)) => {
                if self.error.starts_with("Search failed: ") {
                    self.error.clear();
                }
                if !selected && self.selected.is_some() {
                    let cursor = self.item_cursor.take();
                    self.select_item(None);
                    self.item_cursor = cursor;
                }
                if !cursor {
                    self.item_cursor = None;
                }
            }
            Err(error) => {
                self.item_cursor = None;
                self.error = format!("Search failed: {error:#}");
            }
        }
    }

    fn search_rows(&self, selected_folders: bool) -> Result<Vec<usize>> {
        let candidates = self
            .data
            .items
            .iter()
            .enumerate()
            .filter(|(_, item)| {
                self.vault_directory.visible(&item.id)
                    && self.filter.matches_category(item)
                    && (matches!(self.filter, Filter::Trash | Filter::Archive)
                        || self.vault_directory.matches(&self.vault_scope, &item.id))
                    && self
                        .folder_in_view
                        .as_deref()
                        .is_none_or(|id| self.folders.in_folder(&item.id, id))
                    && (!selected_folders || self.folders.matches(&item.id, &self.selected_folders))
            })
            .map(|(index, _)| index)
            .collect::<Vec<_>>();
        let items = candidates
            .iter()
            .map(|index| &self.data.items[*index])
            .collect::<Vec<_>>();
        let ranked = if let Some(backend) = &self.backend {
            let ids = items
                .iter()
                .map(|item| item.id.as_str())
                .collect::<Vec<_>>();
            backend.search(&self.search_query, &ids)?
        } else {
            harbor_vault::advanced_search::ranked(&self.search_query, &items, |_| {
                anyhow::bail!("Search backend is busy")
            })?
        };
        if let Some(ranked) = ranked {
            return Ok(ranked.into_iter().map(|index| candidates[index]).collect());
        }
        candidates
            .into_iter()
            .try_fold(Vec::new(), |mut rows, index| {
                let item = &self.data.items[index];
                if self.parsed_search.matches(item, || {
                    if let Some(backend) = self
                        .backend
                        .as_ref()
                        .filter(|backend| backend.can_reveal(&item.id))
                    {
                        if item.kind == Kind::Login && item.username.is_empty() {
                            backend.login_subtitle(&item.id)
                        } else {
                            item.search_subtitle()
                        }
                    } else {
                        Ok(String::new())
                    }
                })? {
                    rows.push(index);
                }
                Ok(rows)
            })
    }

    #[cfg(target_os = "windows")]
    fn poll_browser_registration(&mut self, cx: &mut Context<Self>) {
        let Some(receive) = &self.browser_registration else {
            return;
        };
        let result = match receive.try_recv() {
            Ok(result) => result,
            Err(TryRecvError::Empty) => return,
            Err(TryRecvError::Disconnected) => {
                Err(anyhow::anyhow!("Browser connection worker stopped"))
            }
        };
        self.browser_registration = None;
        self.browser_notice = match result {
            Ok(harbor_vault::browser_host::Outcome::Ready) => String::new(),
            Ok(harbor_vault::browser_host::Outcome::Conflict(browsers)) => format!(
                "Browser integration is already configured by another app for {}. Its registration was kept.",
                browsers.join(", ")
            ),
            Err(error) => format!("Browser connection is unavailable: {error:#}"),
        };
        cx.notify();
    }
    #[cfg(target_os = "windows")]
    fn retained_sharing_accounts(&self) -> Vec<server::SavedAccount> {
        let mut retained = self.saved_accounts.clone();
        for account in self
            .account_sessions
            .inactive_unlocked()
            .into_iter()
            .filter_map(|account| match account {
                ActiveAccount::Saved(account) => Some(account),
                ActiveAccount::Local {} => None,
            })
        {
            if !retained.contains(&account) {
                retained.push(account);
            }
        }
        retained
    }
    #[cfg(target_os = "windows")]
    fn restart_sharing(&mut self) {
        if self
            .account_sessions
            .inactive_unlocked()
            .iter()
            .any(|account| matches!(account, ActiveAccount::Saved(_)))
        {
            if self.sharing_notice.is_empty() {
                self.sharing_notice="Shared unlock is unavailable. Restart the app before sharing retained sessions.".into();
            }
            return;
        }
        if let Some(runtime) = self.sharing.take()
            && let Err(error) = runtime.close()
        {
            self.sharing_notice = format!("Cannot restart shared unlock: {error:#}");
            return;
        }
        match harbor_vault::native_messaging::default_scope().and_then(|scope| {
            harbor_vault::shared_unlock_runtime::Runtime::start(self.path.clone(), &scope)
        }) {
            Ok(runtime) => {
                self.sharing = Some(runtime);
                self.sharing_notice.clear();
            }
            Err(error) => self.sharing_notice = format!("Shared unlock is unavailable: {error:#}"),
        }
    }
    #[cfg(target_os = "windows")]
    fn sharing_account(&self, cx: &App) -> Result<Option<server::SavedAccount>> {
        if let Some(backend) = &self.backend
            && let Some(account) = backend.shared_unlock_account()?
        {
            return Ok(Some(account));
        }
        if self.opened || !self.server_mode || self.auth_route != AuthRoute::Credentials {
            return Ok(None);
        }
        let Ok(endpoints) = server::Endpoints::new(&self.server_address(cx)) else {
            return Ok(None);
        };
        let Ok(candidate) =
            server::SavedAccount::from_endpoints(&endpoints, &self.email.read(cx).value())
        else {
            return Ok(None);
        };
        Ok(
            (self.saved_mode || self.sharing_selected.as_ref() == Some(&candidate))
                .then_some(candidate),
        )
    }
    #[cfg(target_os = "windows")]
    fn bind_sharing_account(&mut self, cx: &App) {
        let account = match self.sharing_account(cx) {
            Ok(account) => account,
            Err(error) => {
                self.sharing_notice = format!("Cannot select shared-unlock account: {error:#}");
                None
            }
        };
        let retained = self.retained_sharing_accounts();
        if let Some(runtime) = &self.sharing
            && let Err(error) = runtime.control().bind_accounts(account, &retained)
        {
            self.sharing_notice = format!("Shared unlock: {error:#}");
        }
    }
    #[cfg(target_os = "windows")]
    fn poll_sharing(&mut self, cx: &mut Context<Self>) {
        if let Some(runtime) = &mut self.sharing {
            if let Some(notice) = runtime.take_notice() {
                self.sharing_notice = notice;
                cx.notify();
            }
            if runtime.is_stopped() {
                if let Some(runtime) = self.sharing.take()
                    && let Err(error) = runtime.close()
                {
                    self.sharing_notice
                        .push_str(&format!("\nCannot close sharing: {error:#}"));
                }
                cx.notify();
                return;
            }
        }
        if self.job.is_some() {
            return;
        }
        self.bind_sharing_account(cx);
        if self.backend.is_none() {
            return;
        }
        let request = self
            .sharing
            .as_mut()
            .and_then(|runtime| runtime.try_request());
        if let Some(request) = request {
            let (send, receive) = mpsc::channel();
            self.sharing_effect = Some(receive);
            self.start_job(
                JobKind::SharedApply,
                move |backend| {
                    let effect = request.apply(backend)?;
                    let _ = send.send(effect);
                    Ok(())
                },
                cx,
            );
        }
    }

    fn refresh_accounts(&mut self) {
        if self.account_scan.is_some() {
            self.accounts_reload = true;
            return;
        }
        self.account_scan = Some(saved_account_scan(self.path.clone()));
    }

    fn poll_accounts(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(receiver) = &self.account_scan else {
            return;
        };
        let result = match receiver.try_recv() {
            Ok(result) => result,
            Err(TryRecvError::Empty) => return,
            Err(TryRecvError::Disconnected) => Err(anyhow::anyhow!(
                "Saved account discovery stopped unexpectedly"
            )),
        };
        self.account_scan = None;
        let stale = std::mem::take(&mut self.accounts_reload);
        if stale {
            self.refresh_accounts();
            cx.notify();
            return;
        }
        match result {
            Ok(AccountScan { catalog, active }) => {
                self.saved_accounts = catalog.accounts;
                self.account_errors = catalog.errors;
                if self.restore_pending && !self.opened && self.job.is_none() {
                    self.restore_pending = false;
                    match active {
                        Some(ActiveAccount::Saved(account)) => {
                            self.choose_saved(&account, window, cx)
                        }
                        Some(ActiveAccount::Local {}) if !self.prefs_loaded => {
                            self.server_mode = false;
                            self.saved_mode = false;
                            self.clear_passwords(window, cx);
                        }
                        _ => {}
                    }
                }
            }
            Err(error) => {
                self.saved_accounts.clear();
                self.account_errors = vec![format!("Cannot list saved accounts: {error}")];
            }
        }
        cx.notify();
    }

    fn choose_saved(
        &mut self,
        account: &server::SavedAccount,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.job.is_some() {
            return;
        }
        let retained = self
            .account_sessions
            .inactive_unlocked()
            .contains(&ActiveAccount::Saved(account.clone()));
        if self.opened || retained {
            self.switch_to_account(Some(ActiveAccount::Saved(account.clone())), window, cx);
            return;
        }
        #[cfg(target_os = "windows")]
        {
            self.sharing_selected = Some(account.clone());
        }
        self.restore_pending = false;
        self.clear_passwords(window, cx);
        self.server_mode = true;
        self.saved_mode = true;
        self.server_choice = match account.address.as_str() {
            "Bitwarden US" => "Bitwarden US",
            "Bitwarden EU" => "Bitwarden EU",
            _ => "Self-hosted",
        };
        self.host_ready = self.server_choice == "Self-hosted";
        self.email.update(cx, |state, cx| {
            state.set_value(account.email.clone(), window, cx)
        });
        self.address.update(cx, |state, cx| {
            state.set_value(
                if self.server_choice == "Self-hosted" {
                    account.address.clone()
                } else {
                    String::new()
                },
                window,
                cx,
            )
        });
        self.error.clear();
        self.status =
            "Enter this saved account's master password. Unlock does not connect to the server."
                .into();
        let address = account.address.clone();
        let email = account.email.clone();
        let control = std::sync::Arc::new(harbor_vault::login_challenge::LoginControl::default());
        self.login_control = Some(control.clone());
        let commit = std::sync::Arc::new(harbor_vault::vault_transfer::TransferControl::default());
        let worker = commit.clone();
        self.auth_route = AuthRoute::Sso;
        self.sso_view = None;
        self.sso_focus.focus(window);
        self.start_job_result(
            JobKind::SsoResume,
            Some(commit),
            move |backend| {
                backend
                    .resume_sso_controlled(&address, &email, control, &worker)
                    .map(|()| None)
            },
            cx,
        );
        cx.notify();
    }

    fn navigate(&mut self, cx: &App) -> bool {
        if self.row_menu.attachments.is_some()
            || self.row_menu.premium
            || self.ownership.is_open()
            || self.job.is_some()
            || self.generated_history_body.is_some()
            || self.history_dialog_body.is_some()
            || self.transfer_dialog_body.is_some()
            || self.transfer_picker.is_some()
            || self.folder_dialog.is_some()
            || self.custom_field_dialog.is_some()
            || self.item_batch.is_some()
            || self.generator_draft.is_some()
            || self.uri_match_confirmation.is_some()
            || self.settings_dialog_body.is_some()
            || self.login_approval_body.is_some()
            || self.reprompt_dialog_body.is_some()
            || self.delete_confirmation.is_some()
            || self.archive_confirmation.is_some()
        {
            return false;
        }
        if self.editor.as_ref().is_some_and(|editor| editor.dirty(cx)) {
            self.error = "Save your changes or choose Cancel before leaving this item.".into();
            return false;
        }
        if !self.send.navigating(cx) {
            self.error = "Save or discard your Send changes before leaving the drawer.".into();
            return false;
        }
        self.editor = None;
        self.folders_open = false;
        self.revealed = false;
        self.delete_confirmation = None;
        self.archive_confirmation = None;
        self.revealed_fields.clear();
        self.revealed_custom_fields.clear();
        self.counted_custom_fields.clear();
        self.clear_attachment_picker();
        self.error.clear();
        true
    }

    fn select_item(&mut self, id: Option<String>) {
        self.select_item_context(id, true);
    }

    fn select_item_context(&mut self, id: Option<String>, record_view: bool) {
        self.invalidate_row_copy();
        let opened_item = self.selected != id;
        self.details_scroll.set_offset(gpui::point(px(0.), px(0.)));
        self.delete_confirmation = None;
        self.archive_confirmation = None;
        if self.selected != id {
            self.clear_attachment_picker();
            self.status.clear();
        }
        if let Some(backend) = &mut self.backend {
            backend.select_item(id.as_deref());
            self.data = backend.contents();
            self.folders = backend.folder_scope();
        }
        self.item_cursor.clone_from(&id);
        self.selected = id;
        self.revealed = false;
        self.revealed_fields.clear();
        self.revealed_custom_fields.clear();
        self.counted_custom_fields.clear();
        if record_view
            && opened_item
            && self.opened
            && self.job.is_none()
            && let Some(id) = self.selected.as_deref()
            && self
                .data
                .items
                .iter()
                .any(|item| item.id == id && !item.decryption_failure)
            && let Some(backend) = self.backend.as_mut()
            && let Err(error) = backend.collect_cipher_event(server::CipherEventKind::Viewed, id)
        {
            self.error = format!("Cannot record item view: {error:#}");
        }
    }

    fn verify_item(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.job.is_some() || !self.needs_reprompt() {
            return;
        }
        let Some(id) = self.reprompt_target().map(str::to_owned) else {
            return;
        };
        if self.reprompt.read(cx).value().is_empty() {
            self.error = "Enter your master password.".into();
            self.status.clear();
            self.reprompt
                .update(cx, |state, cx| state.focus(window, cx));
            self.notify_folder_dialog(cx);
            cx.notify();
            return;
        }
        let password = Zeroizing::new(self.reprompt.read(cx).value().to_string());
        window.blur();
        self.reset_reprompt_input(window, cx);
        self.reprompt_focus.focus(window);
        self.start_job(
            JobKind::VerifyItem,
            move |backend| backend.verify_item(&id, &password),
            cx,
        );
    }

    fn poll_inactive_timeout(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let focus = if window.is_window_active() {
            harbor_vault::desktop::SessionFocus::Focused
        } else {
            harbor_vault::desktop::SessionFocus::Unfocused
        };
        let expired = self.account_sessions.expire(Instant::now(), focus);
        if expired.is_empty() {
            return;
        }
        #[cfg(target_os = "windows")]
        for account in &expired {
            if let ActiveAccount::Saved(account) = account
                && let Some(runtime) = &self.sharing
                && let Err(error) = runtime.control().expired(account)
            {
                self.sharing_notice = format!("Cannot announce expired account Lock: {error:#}");
            }
        }
        self.refresh_accounts();
        cx.notify();
    }
    fn poll_background_sync(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.opened
            || !self.remote
            || self.job.is_some()
            || self.editor.is_some()
            || self.folders_open
            || self.ssh_dialog_open
            || self.transfer_picker.is_some()
            || window.has_active_dialog(cx)
            || self.delete_confirmation.is_some()
            || self.archive_confirmation.is_some()
            || self.send.is_open()
            || self.background_sync_checked.elapsed()
                < harbor_vault::background_sync::CHECK_INTERVAL
        {
            return;
        }
        self.background_sync_checked = Instant::now();
        if self.backend.as_ref().is_some_and(|backend| {
            backend.background_sync_due(chrono::Utc::now().timestamp_millis())
        }) {
            self.start_job(JobKind::BackgroundSync, DesktopVault::background_sync, cx);
        }
    }

    fn start_job(
        &mut self,
        kind: JobKind,
        operation: impl FnOnce(&mut DesktopVault) -> Result<()> + Send + 'static,
        cx: &mut Context<Self>,
    ) {
        self.start_job_result(
            kind,
            None,
            move |backend| operation(backend).map(|()| None),
            cx,
        );
    }

    fn start_job_result(
        &mut self,
        kind: JobKind,
        transfer: Option<std::sync::Arc<vault_transfer::TransferControl>>,
        operation: impl FnOnce(&mut DesktopVault) -> Result<Option<TransferSummary>> + Send + 'static,
        cx: &mut Context<Self>,
    ) {
        if self.backend.is_none() {
            return;
        }
        if !matches!(kind, JobKind::VerifyItem) {
            self.invalidate_row_copy();
        }
        let upload = if matches!(kind, JobKind::VerifyItem) {
            (
                self.attachment_picker.upload.take(),
                self.attachment_picker.upload_focus.take(),
            )
        } else {
            (None, None)
        };
        self.clear_attachment_picker();
        self.attachment_picker.upload = upload.0;
        self.attachment_picker.upload_focus = upload.1;
        #[cfg(target_os = "windows")]
        let shared_apply = matches!(kind, JobKind::SharedApply);
        #[cfg(not(target_os = "windows"))]
        let shared_apply = false;
        #[cfg(target_os = "windows")]
        if !shared_apply && !matches!(kind, JobKind::SwitchAccount) {
            self.bind_sharing_account(cx);
        }
        #[cfg(target_os = "windows")]
        if !shared_apply
            && !matches!(kind, JobKind::SwitchAccount)
            && let Some(runtime) = &self.sharing
            && let Err(error) = runtime.control().suspend()
        {
            self.sharing_notice = format!("Shared unlock: {error:#}");
        }
        let Some(mut backend) = self.backend.take() else {
            return;
        };
        #[cfg(target_os = "windows")]
        backend.set_shared_unlock_control(self.sharing.as_ref().map(|runtime| runtime.control()));
        backend.clear_search_cache();
        if !shared_apply {
            self.delete_confirmation = None;
            self.archive_confirmation = None;
            self.folders_open = false;
        }
        self.refresh_agent();
        let (sender, receiver) = mpsc::channel();
        self.job = Some(Job {
            receiver,
            kind,
            preserve_batch_selection: false,
            cancelled: false,
            cancel_verification: false,
            transfer,
            navigation: None,
        });
        if !shared_apply
            && !matches!(
                kind,
                JobKind::BackgroundSync | JobKind::UploadOwnershipEvents
            )
        {
            self.error.clear();
            self.status = "Working…".into();
            self.last_input = Instant::now();
        }
        self.notify_folder_dialog(cx);
        std::thread::spawn(move || {
            #[cfg(target_os = "windows")]
            let was_open = backend.is_open();
            let result = operation(&mut backend);
            #[cfg(target_os = "windows")]
            let sharing_snapshot = if !shared_apply
                && (!was_open || matches!(kind, JobKind::SwitchAccount))
                && backend.is_open()
            {
                backend.shared_unlock_snapshot()
            } else {
                Ok(None)
            };
            // A closed window discards the result and drops the owned session.
            let _ = sender.send(JobResult {
                backend,
                result,
                #[cfg(target_os = "windows")]
                sharing_snapshot,
            });
        });
        cx.notify();
    }

    fn poll(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(job) = &self.job else {
            return;
        };
        let result = match job.receiver.try_recv() {
            Ok(result) => result,
            Err(TryRecvError::Empty) => {
                let progress = job
                    .transfer
                    .as_ref()
                    .and_then(|control| control.upload_progress());
                if matches!(job.kind, JobKind::FileSend) && self.send.progress_changed(progress) {
                    cx.notify();
                }
                if self.opened
                    && matches!(job.kind, JobKind::UploadAttachment)
                    && self.attachment_picker.progress != progress
                {
                    self.attachment_picker.progress = progress;
                    cx.notify();
                }
                return;
            }
            Err(TryRecvError::Disconnected) => {
                self.job = None;
                self.lock(window, cx);
                self.backend = match DesktopVault::new(self.path.clone()) {
                    Ok(backend) => {
                        self.account_sessions = backend.account_sessions();
                        Some(backend)
                    }
                    Err(error) => {
                        self.error = format!("Worker stopped; {error:#}");
                        None
                    }
                };
                if self.error.is_empty() {
                    self.error = "The worker stopped unexpectedly. Sign in again.".into();
                }
                cx.notify();
                return;
            }
        };
        let job = self
            .job
            .take()
            .expect("job remains present while receiving its result");
        #[cfg(target_os = "windows")]
        let shared_apply = matches!(job.kind, JobKind::SharedApply);
        #[cfg(not(target_os = "windows"))]
        let shared_apply = false;
        let JobResult {
            mut backend,
            result,
            #[cfg(target_os = "windows")]
            sharing_snapshot,
        } = result;
        #[cfg(target_os = "windows")]
        let sharing_effect = if matches!(job.kind, JobKind::SharedApply) {
            self.sharing_effect.take().and_then(|rx| rx.try_recv().ok())
        } else {
            None
        };
        #[cfg(target_os = "windows")]
        let shared_opened = !job.cancelled
            && matches!(
                sharing_effect,
                Some(harbor_vault::shared_unlock_driver::Effect::Unlocked)
            );
        #[cfg(not(target_os = "windows"))]
        let shared_opened = false;
        #[cfg(target_os = "windows")]
        if !job.cancelled {
            match sharing_effect {
                Some(harbor_vault::shared_unlock_driver::Effect::Locked) => {
                    self.clear_session(window, cx)
                }
                Some(harbor_vault::shared_unlock_driver::Effect::SuppressTimeout(duration)) => {
                    self.sharing_suppressed_until = Instant::now().checked_add(duration)
                }
                Some(harbor_vault::shared_unlock_driver::Effect::Unlocked) => {
                    self.last_input = Instant::now();
                    self.clear_passwords(window, cx);
                }
                _ => {}
            }
        }
        let background_signed_out =
            matches!(job.kind, JobKind::BackgroundSync) && !backend.is_open();
        let navigation = job
            .navigation
            .as_ref()
            .and_then(|receive| receive.try_recv().ok());
        let resume_selected = navigation == Some(harbor_vault::desktop::AccountSwitch::Locked)
            && !job.cancelled
            && result.is_ok();
        let previous_login_step = self.login_step;
        let background_status = (matches!(
            job.kind,
            JobKind::BackgroundSync | JobKind::UploadOwnershipEvents
        ) && !background_signed_out
            && !job.cancelled)
            .then(|| self.status.clone());
        if background_signed_out || (matches!(job.kind, JobKind::SignOut) && !backend.is_open()) {
            self.clear_session(window, cx);
            self.saved_mode = false;
            if background_signed_out {
                self.restore_pending = true;
            }
        }
        let verification_failed = matches!(job.kind, JobKind::VerifyItem) && result.is_err();
        let ownership_succeeded = result.is_ok();
        let ownership_check = !job.cancelled
            && result.is_ok()
            && backend.is_open()
            && (!self.opened
                || matches!(
                    job.kind,
                    JobKind::SwitchAccount | JobKind::Sync | JobKind::BackgroundSync
                ));
        if job.cancelled {
            backend.lock();
            self.status = "Session cleared on this device.".into();
            if job.transfer.is_some() {
                let password_update =
                    matches!(job.kind, JobKind::ChangeSubmit | JobKind::ChangeConfirm);
                let operation = if password_update {
                    "Password update"
                } else if matches!(job.kind, JobKind::AnswerLoginApproval) {
                    "Login request response"
                } else if matches!(
                    job.kind,
                    JobKind::SsoUnlock
                        | JobKind::SsoDeviceCheck
                        | JobKind::SsoResume
                        | JobKind::SsoWait
                        | JobKind::SsoComplete
                ) {
                    "SSO unlock/device trust update"
                } else if matches!(
                    job.kind,
                    JobKind::TransferOwnership | JobKind::LeaveOwnership
                ) {
                    "Organization operation"
                } else {
                    "File operation"
                };
                match result {
                    Ok(Some(_)) => {
                        self.status =
                            "The requested file operation completed. Your session is locked.".into()
                    }
                    Err(error)
                        if error
                            .downcast_ref::<vault_transfer::TransferCancelled>()
                            .is_some() =>
                    {
                        self.status = if matches!(
                            job.kind,
                            JobKind::SsoUnlock
                                | JobKind::SsoDeviceCheck
                                | JobKind::SsoResume
                                | JobKind::SsoWait
                                | JobKind::SsoComplete
                        ) && job
                            .transfer
                            .as_ref()
                            .is_some_and(|control| control.is_committed())
                        {
                            "Session locked. A device trust update already sent may still have completed.".into()
                        } else {
                            format!("{operation} cancelled. Your session is locked.")
                        }
                    }
                    Err(error) => self.error = format!("{operation} failed: {error:#}"),
                    Ok(None) if password_update => {
                        self.status =
                            "Password update completed. Sign in with your new password.".into()
                    }
                    Ok(None) if matches!(job.kind, JobKind::AnswerLoginApproval) => {
                        self.status = "Login request response sent. Your session is locked.".into()
                    }
                    Ok(None)
                        if matches!(
                            job.kind,
                            JobKind::SsoUnlock
                                | JobKind::SsoDeviceCheck
                                | JobKind::SsoResume
                                | JobKind::SsoWait
                                | JobKind::SsoComplete
                        ) =>
                    {
                        self.status = "SSO unlock completed. Your session is locked.".into()
                    }
                    _ => {}
                }
            }
        } else if job.cancel_verification {
            backend.select_item(None);
            self.error.clear();
            self.status = "Verification cancelled.".into();
        } else {
            match result {
                Ok(summary) => {
                    self.data = backend.contents();
                    self.opened = backend.is_open();
                    self.remote = backend.is_remote();
                    self.local_exists = self.path.exists();
                    if matches!(job.kind, JobKind::UploadAttachment) {
                        self.clear_attachment_picker();
                    }
                    if matches!(job.kind, JobKind::VerifyItem)
                        && let Some(focus) = &self.attachment_picker.upload_focus
                    {
                        focus.focus(window);
                    }
                    if matches!(job.kind, JobKind::PasswordHint) {
                        self.clear_passwords(window, cx);
                        self.email.update(cx, |state, cx| state.focus(window, cx));
                    }
                    if matches!(job.kind, JobKind::ProbeServer) {
                        self.host_ready = true;
                        self.save_login_prefs(cx);
                        self.email.update(cx, |state, cx| state.focus(window, cx));
                    }
                    if self.opened
                        && matches!(
                            job.kind,
                            JobKind::Open | JobKind::CompleteLogin | JobKind::UnlockSaved
                        )
                    {
                        self.save_login_prefs(cx);
                    }
                    if matches!(job.kind, JobKind::VerifyBatch)
                        && let Some(batch) = &mut self.item_batch
                    {
                        batch.confirmed_password = true;
                    }
                    if matches!(
                        job.kind,
                        JobKind::ArchiveMany
                            | JobKind::UnarchiveMany
                            | JobKind::TrashMany
                            | JobKind::RestoreMany
                            | JobKind::DeleteMany
                            | JobKind::MoveMany
                            | JobKind::AssignCollections
                    ) {
                        if !job.preserve_batch_selection {
                            self.selected_items.clear();
                        }
                        let had_dialog = self.item_batch.take().is_some();
                        self.item_batch_body = None;
                        self.batch_password = input(window, cx, "Master password", true);
                        if had_dialog {
                            window.close_dialog(cx);
                        }
                    }
                    if matches!(job.kind, JobKind::SignOut) {
                        self.restore_pending = true;
                        self.saved_mode = false;
                    }
                    if matches!(job.kind, JobKind::Save) {
                        self.editor = None;
                        self.details_focus.focus(window);
                    }
                    if matches!(job.kind, JobKind::SaveFolder | JobKind::DeleteFolder) {
                        match &self.folder_dialog {
                            Some(FolderDialog::Delete { folders })
                                if self.folder_in_view.as_ref().is_some_and(|id| {
                                    folders.iter().any(|(deleted, _)| deleted == id)
                                }) =>
                            {
                                self.folder_in_view = None;
                                self.page = "My folders";
                                self.folder_search
                                    .update(cx, |state, cx| state.set_value("", window, cx));
                            }
                            Some(FolderDialog::Edit(editor))
                                if !self.remote
                                    && editor.id.is_some()
                                    && self.folder_in_view == editor.id =>
                            {
                                let parent = editor
                                    .parent
                                    .read(cx)
                                    .selected_value()
                                    .map(|v| v.as_ref())
                                    .unwrap_or("");
                                if let Ok(name) = harbor_vault::folders::compose_name(
                                    &editor.name.read(cx).value(),
                                    parent,
                                ) {
                                    self.folder_in_view = Some(name);
                                }
                            }
                            _ => {}
                        }
                        self.folder_dialog = None;
                        self.folder_dialog_body = None;
                        window.close_dialog(cx);
                    }
                    self.reconcile_selection();
                    self.status = match job.kind {
                        JobKind::Open | JobKind::CompleteLogin
                            if backend.login_step().is_some() =>
                        {
                            "Enter the verification code to continue signing in."
                        }
                        JobKind::Open | JobKind::CompleteLogin => "Vault opened",
                        JobKind::ResendLoginCode => "Verification code sent.",
                        JobKind::SelectLoginMethod => {
                            "Enter the verification code to continue signing in."
                        }
                        JobKind::PasswordHint => {
                            "We've sent you an email with your master password hint."
                        }
                        JobKind::ProbeServer => "Server connected. Enter your email and password.",
                        JobKind::SignupLoad | JobKind::SignupBack => "",
                        JobKind::ChangeBack => "",
                        JobKind::SsoStart
                        | JobKind::DeviceStart
                        | JobKind::DeviceCheck
                        | JobKind::DeviceResend
                        | JobKind::SsoResume
                        | JobKind::SsoWait
                        | JobKind::SsoComplete
                        | JobKind::SsoSelect
                        | JobKind::SsoUseMasterPassword => "",
                        JobKind::SsoTrustChoice
                        | JobKind::SsoDeviceStart
                        | JobKind::SsoDeviceCheck
                        | JobKind::SsoDeviceResend
                        | JobKind::SsoDeviceBack => "",
                        JobKind::SsoResend => "Verification code sent.",
                        JobKind::LoadLoginApproval => {
                            if backend.login_request().is_some() {
                                ""
                            } else {
                                "No pending login requests."
                            }
                        }
                        JobKind::AnswerLoginApproval => "Login request response sent.",
                        JobKind::SsoUnlock => {
                            if backend.is_open() {
                                "Vault opened"
                            } else {
                                ""
                            }
                        }
                        JobKind::ChangeLogout => "Signed out. Sign in to continue.",
                        JobKind::ChangeSubmit | JobKind::ChangeConfirm => {
                            if backend.password_change_view().is_none() {
                                "Master password changed. Log in with your new password."
                            } else {
                                "Review your master password update."
                            }
                        }
                        JobKind::SignupStart => "Continue creating your account.",
                        JobKind::SignupVerify => "Email verified. Set your master password.",
                        JobKind::SignupSubmit | JobKind::SignupConfirm => {
                            if backend.is_open() {
                                "Vault opened"
                            } else if backend.login_step().is_some() {
                                "Enter the verification code to continue signing in."
                            } else {
                                "Review your signup details."
                            }
                        }
                        JobKind::UnlockSaved => {
                            "Saved server vault unlocked locally. Sync to check for changes."
                        }
                        JobKind::SignOut => "Signed out. Saved account removed from this device.",
                        JobKind::SwitchAccount => "Switched account.",
                        JobKind::VerifyItem => "Item verified.",
                        JobKind::Sync => "Sync complete",
                        JobKind::BackgroundSync if background_signed_out => {
                            "This account was removed from the server. Signed out on this device."
                        }
                        JobKind::BackgroundSync => self.status.as_str(),
                        JobKind::Delete => "Item permanently deleted.",
                        JobKind::EmptyTrash => "Confirmed trash items permanently deleted.",
                        JobKind::Archive => "Item archived.",
                        JobKind::Unarchive => "Item unarchived.",
                        JobKind::SaveFolder => "Folder saved.",
                        JobKind::VerifyBatch => "",
                        JobKind::ArchiveMany => "Selected items archived.",
                        JobKind::UnarchiveMany => "Selected items unarchived.",
                        JobKind::TrashMany => "Selected items moved to Trash.",
                        JobKind::RestoreMany => "Selected items restored.",
                        JobKind::DeleteMany => "Selected items permanently deleted.",
                        JobKind::MoveMany => "Selected items moved to folder.",
                        JobKind::AssignCollections => "Collections updated.",
                        JobKind::FixAttachment => "Attachment encryption updated.",
                        JobKind::DownloadAttachment => "Attachment saved.",
                        JobKind::UploadAttachment => "Attachment uploaded.",
                        JobKind::DeleteAttachment => "Attachment deleted.",
                        JobKind::TransferOwnership => "Items transferred.",
                        JobKind::LeaveOwnership => "Left organization.",
                        JobKind::UploadOwnershipEvents => "Ownership events uploaded.",
                        JobKind::DeleteFolder => {
                            "Selected folders deleted. Their items are now in No folder."
                        }
                        #[cfg(target_os = "windows")]
                        JobKind::SharedApply if shared_opened => {
                            "Server vault unlocked from a paired client."
                        }
                        #[cfg(target_os = "windows")]
                        JobKind::SharedApply => self.status.as_str(),
                        _ => "Vault saved",
                    }
                    .into();
                    if let Some(summary) = summary {
                        self.status = if matches!(job.kind, JobKind::Import) {
                            format!(
                                "Imported {} items. Processed {} folders.",
                                summary.items, summary.folders
                            )
                        } else {
                            format!(
                                "Exported {} items and {} folders.{}",
                                summary.items,
                                summary.folders,
                                if summary.excluded > 0 {
                                    format!(
                                        " Excluded {} restricted or limited-access items.",
                                        summary.excluded
                                    )
                                } else {
                                    String::new()
                                }
                            )
                        };
                        self.finish_transfer(window, cx);
                    }
                    if !shared_apply
                        && (!matches!(job.kind, JobKind::BackgroundSync)
                            || self.error.starts_with("Background sync failed:"))
                    {
                        self.error.clear();
                    }
                }
                Err(error) => {
                    if error
                        .downcast_ref::<vault_transfer::TransferCancelled>()
                        .is_some()
                    {
                        self.status = match job.kind {
                            JobKind::AnswerLoginApproval => "Login request response cancelled.",
                            JobKind::ChangeSubmit | JobKind::ChangeConfirm => {
                                "Password update cancelled."
                            }
                            JobKind::SsoUnlock
                            | JobKind::SsoDeviceCheck
                            | JobKind::SsoResume
                            | JobKind::SsoWait
                            | JobKind::SsoComplete => "SSO unlock cancelled.",
                            _ => "File operation cancelled.",
                        }
                        .into();
                        self.error.clear();
                    } else if shared_apply {
                        self.sharing_notice = format!("Shared unlock: {error:#}");
                    } else if matches!(job.kind, JobKind::BackgroundSync) {
                        self.error = format!("Background sync failed: {error:#}");
                    } else {
                        self.status.clear();
                        self.error = format!("{error:#}");
                    }
                    if matches!(
                        job.kind,
                        JobKind::VerifyBatch
                            | JobKind::ArchiveMany
                            | JobKind::UnarchiveMany
                            | JobKind::TrashMany
                            | JobKind::RestoreMany
                            | JobKind::DeleteMany
                            | JobKind::MoveMany
                            | JobKind::AssignCollections
                    ) && let Some(batch) = &mut self.item_batch
                    {
                        batch.password = Zeroizing::new(String::new());
                        batch.confirmed_password = !batch.requires_password;
                    }
                    if self.remote
                        && matches!(
                            job.kind,
                            JobKind::Save
                                | JobKind::Sync
                                | JobKind::Action
                                | JobKind::Delete
                                | JobKind::EmptyTrash
                                | JobKind::Archive
                                | JobKind::Unarchive
                                | JobKind::SaveFolder
                                | JobKind::DeleteFolder
                                | JobKind::ArchiveMany
                                | JobKind::UnarchiveMany
                                | JobKind::TrashMany
                                | JobKind::RestoreMany
                                | JobKind::DeleteMany
                                | JobKind::MoveMany
                                | JobKind::AssignCollections
                                | JobKind::FixAttachment
                                | JobKind::UploadAttachment
                                | JobKind::DeleteAttachment
                                | JobKind::TransferOwnership
                                | JobKind::LeaveOwnership
                        )
                    {
                        self.error
                            .push_str(" If the server result is uncertain, sync before retrying.");
                    }
                }
            }
        }
        self.revealed_custom_fields.clear();
        self.counted_custom_fields.clear();
        if matches!(job.kind, JobKind::SwitchAccount) {
            self.opened = backend.is_open();
            self.remote = backend.is_remote();
            self.configure_account_route(
                backend.selected_account().as_ref(),
                navigation,
                window,
                cx,
            );
        }
        self.data = backend.contents();
        self.login_step = backend.login_step();
        self.login_methods = backend.login_methods().to_vec();
        self.login_email_hint = backend.login_email_hint().map(str::to_owned);
        self.login_deadline = backend.login_deadline();
        if self.login_step != previous_login_step
            || matches!(job.kind, JobKind::SelectLoginMethod)
            || (self.opened && self.login_control.is_some())
        {
            self.login_remember = false;
            self.otp = input(
                window,
                cx,
                "Verification code",
                self.login_step == Some(harbor_vault::login_challenge::LoginStep::Yubikey),
            );
            self.bind_auth_inputs(window, cx);
            if self.login_step.is_some() {
                self.otp.update(cx, |state, cx| state.focus(window, cx));
            }
        }
        if self.login_step.is_none()
            && backend.sso_view().is_none()
            && backend.device_login_view().is_none()
        {
            self.login_control = None;
        }
        self.folders = backend.folder_scope();
        self.vault_directory = backend.scope_directory();
        self.creation_options = backend.creation_options();
        self.vault_scope = self.vault_directory.reconcile(&self.vault_scope);
        self.reconcile_selection();
        if matches!(
            job.kind,
            JobKind::Open
                | JobKind::CompleteLogin
                | JobKind::UnlockSaved
                | JobKind::SwitchAccount
                | JobKind::SignOut
                | JobKind::SignupSubmit
                | JobKind::SignupConfirm
                | JobKind::SsoStart
                | JobKind::DeviceStart
                | JobKind::DeviceCheck
                | JobKind::DeviceResend
                | JobKind::SsoWait
                | JobKind::SsoComplete
                | JobKind::SsoResume
                | JobKind::SsoUnlock
                | JobKind::SsoDeviceCheck
        ) || background_signed_out
            || shared_opened
        {
            self.preference_notice = backend.take_preference_notice().unwrap_or_default();
        }
        self.account_sessions = backend.account_sessions();
        self.backend = Some(backend);
        if matches!(job.kind, JobKind::VerifyItem)
            && !verification_failed
            && !job.cancel_verification
            && !job.cancelled
        {
            self.finish_row_copy(window, cx);
            self.finish_row_action(window, cx);
        }
        self.apply_signup_result(job.kind, job.cancelled, window, cx);
        self.apply_password_change_result(job.kind, job.cancelled, window, cx);
        self.apply_sso_result(job.kind, job.cancelled, window, cx);
        self.apply_device_login_result(job.kind, job.cancelled, window, cx);
        self.apply_login_approval_result(job.kind, job.cancelled, window, cx);
        self.online_account = self
            .backend
            .as_ref()
            .and_then(|backend| backend.online_account())
            .cloned();
        if self.reprompt_dialog_body.is_some() && !self.needs_reprompt() {
            self.close_reprompt(window, cx);
        } else if verification_failed
            && !job.cancel_verification
            && self.reprompt_dialog_body.is_some()
        {
            self.reprompt
                .update(cx, |state, cx| state.focus(window, cx));
        }
        if self.opened
            && (shared_opened
                || matches!(
                    job.kind,
                    JobKind::Open
                        | JobKind::CompleteLogin
                        | JobKind::UnlockSaved
                        | JobKind::SwitchAccount
                        | JobKind::SignupSubmit
                        | JobKind::SignupConfirm
                        | JobKind::SsoUnlock
                        | JobKind::SsoDeviceCheck
                        | JobKind::SsoWait
                        | JobKind::SsoResume
                        | JobKind::SsoComplete
                        | JobKind::DeviceCheck
                        | JobKind::DeviceStart
                ))
        {
            self.background_sync_checked = Instant::now();
            self.generator_history_error.clear();
            self.generator_settings_error.clear();
            self.generator_options = match self
                .backend
                .as_ref()
                .context("Vault is unavailable")
                .and_then(|backend| {
                    generator_preferences::load(&self.path, &backend.active_account()?)
                }) {
                Ok(options) => options,
                Err(error) => {
                    self.generator_settings_error = format!(
                        "Generator settings could not be loaded; using defaults: {error:#}"
                    );
                    self.preference_notice
                        .push_str(&format!("\n{}", self.generator_settings_error));
                    Default::default()
                }
            };
            self.generator = GeneratorUi::with_options(&self.generator_options, window, cx);
            self.bind_generator_inputs(window, cx);
            self.regenerate(window, cx);
            let result = self
                .backend
                .as_ref()
                .context("Vault is unavailable")
                .and_then(|backend| {
                    clipboard::load_options(&self.path, &backend.active_account()?)
                });
            let options = match result {
                Ok(options) => options,
                Err(error) => {
                    self.preference_notice.push_str(&format!(
                        "\nClipboard settings could not be loaded; using 5 minutes and minimize disabled: {error:#}"
                    ));
                    clipboard::Options::default()
                }
            };
            self.clipboard_delay = options.delay;
            self.minimize_on_copy = options.minimize_on_copy;
            self.clipboard_choice.update(cx, |state, cx| {
                state.set_selected_value(&self.clipboard_delay, window, cx)
            });
            let timeout = if self.remote {
                session_timeout::Timeout::default()
            } else {
                match session_timeout::load(&self.path, &ActiveAccount::Local {}) {
                    Ok(timeout) => timeout,
                    Err(error) => {
                        self.preference_notice.push_str(&format!(
                            "\nSession settings could not be loaded; using 5 minutes: {error:#}"
                        ));
                        session_timeout::Timeout::default()
                    }
                }
            };
            self.reset_timeout(timeout, window, cx);
        }
        self.selected_items.retain(|id| {
            self.backend
                .as_ref()
                .is_some_and(|backend| backend.can_select_batch_item(id))
        });
        if matches!(
            job.kind,
            JobKind::Open
                | JobKind::CompleteLogin
                | JobKind::UnlockSaved
                | JobKind::SwitchAccount
                | JobKind::ChangeSubmit
                | JobKind::ChangeConfirm
                | JobKind::ChangeLogout
                | JobKind::SsoUnlock
                | JobKind::SsoDeviceCheck
                | JobKind::SsoWait
                | JobKind::SsoResume
                | JobKind::SsoComplete
                | JobKind::DeviceCheck
                | JobKind::DeviceStart
        ) || background_signed_out
        {
            self.refresh_accounts();
        }
        self.refresh_agent();
        #[cfg(target_os = "windows")]
        {
            if matches!(job.kind, JobKind::SignOut) || background_signed_out {
                self.sharing_selected = None;
            }
            if self.opened
                && self.remote
                && let Some(backend) = &self.backend
                && let Ok(ActiveAccount::Saved(account)) = backend.active_account()
            {
                self.sharing_selected = Some(account);
            }
            if !matches!(job.kind, JobKind::SharedApply) {
                match sharing_snapshot {
                    Ok(Some(snapshot))
                        if !matches!(job.kind, JobKind::SwitchAccount) || job.cancelled =>
                    {
                        if self.sharing.is_none() {
                            self.restart_sharing();
                        }
                        if let Some(runtime) = &self.sharing {
                            let result = if job.cancelled {
                                runtime.control().locked(Some(snapshot.into_identity()))
                            } else {
                                runtime.control().unlocked(snapshot)
                            };
                            if let Err(error) = result {
                                self.sharing_notice = format!("Shared unlock: {error:#}");
                            }
                        }
                    }
                    Err(error) => {
                        self.sharing_notice =
                            format!("Vault opened, but shared unlock is unavailable: {error:#}")
                    }
                    _ => {}
                }
            }
        }
        self.finish_ownership_job(
            job.kind,
            ownership_succeeded,
            job.cancelled,
            job.transfer
                .as_ref()
                .is_some_and(|control| control.is_committed()),
            window,
            cx,
        );
        self.finish_send_job(job.kind, ownership_succeeded, job.cancelled, window, cx);
        if ownership_check {
            self.ownership.needs_check = true;
        }
        self.notify_folder_dialog(cx);
        if let Some(status) = background_status {
            self.status = status;
        }
        if resume_selected
            && let Some(ActiveAccount::Saved(account)) = self
                .backend
                .as_ref()
                .and_then(|backend| backend.selected_account())
        {
            self.choose_saved(&account, window, cx);
        }
        cx.notify();
    }

    fn clear_passwords(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.auth_route = AuthRoute::Credentials;
        if let Some(control) = self.login_control.take() {
            control.cancel();
        }
        if let Some(backend) = &mut self.backend {
            backend.cancel_login();
            backend.cancel_signup();
            backend.cancel_password_change();
        }
        self.clear_known_device_lookup();
        self.reset_auth_inputs(window, cx);
    }

    fn reset_auth_inputs(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.online_account = None;
        self.login_step = None;
        self.login_remember = false;
        self.login_methods.clear();
        self.login_email_hint = None;
        self.login_deadline = None;
        window.blur();
        self.master_visible = false;
        self.confirm_visible = false;
        // Replace the entities so undo cannot restore a previous credential.
        self.master = input(window, cx, "Master password", true);
        self.confirm = input(window, cx, "Confirm master password", true);
        self.signup_hint = input(window, cx, "Master password hint (optional)", false);
        self.signup_link = input(window, cx, "Paste your email verification link", true);
        self.signup_view = None;
        self.signup_score = None;
        self.change_view = None;
        self.sso_view = None;
        self.device_view = None;
        self.change_current_visible = false;
        self.change_current = input(window, cx, "Current master password", true);
        self.otp = input(window, cx, "Authenticator code (optional)", true);
        self.reset_reprompt_input(window, cx);
        self.bind_auth_inputs(window, cx);
    }

    /// One Sign in button: an account already cached on this device unlocks locally
    /// (background sync refreshes it); any other account signs in online.
    fn unlock(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let cached = self.server_mode
            && server::Endpoints::new(&self.server_address(cx))
                .and_then(|endpoints| {
                    server::SavedAccount::from_endpoints(
                        &endpoints,
                        self.email.read(cx).value().trim(),
                    )
                })
                .is_ok_and(|account| self.saved_accounts.contains(&account));
        self.open_credentials(self.saved_mode || cached, window, cx);
    }

    fn open_credentials(&mut self, saved: bool, window: &mut Window, cx: &mut Context<Self>) {
        if self.job.is_some() {
            return;
        }
        self.restore_pending = false;
        let password = Zeroizing::new(self.master.read(cx).value().to_string());
        let confirmation = Zeroizing::new(self.confirm.read(cx).value().to_string());
        let email = self.email.read(cx).value().to_string();
        let address = if self.server_choice == "Self-hosted" {
            self.address.read(cx).value().to_string()
        } else {
            self.server_choice.to_owned()
        };
        self.clear_passwords(window, cx);
        if self.server_mode {
            self.saved_mode = saved;
            let control =
                std::sync::Arc::new(harbor_vault::login_challenge::LoginControl::default());
            if !saved {
                self.login_control = Some(control.clone());
            }
            self.start_job(
                if saved {
                    JobKind::UnlockSaved
                } else {
                    JobKind::Open
                },
                move |backend| {
                    if saved {
                        backend.unlock_saved(&address, &email, &password)
                    } else {
                        backend.start_login_controlled(&address, &email, &password, "", control)
                    }
                },
                cx,
            );
        } else {
            let creating = !self.local_exists;
            self.start_job(
                JobKind::Open,
                move |backend| {
                    backend.open_local(&password, creating.then_some(confirmation.as_str()))
                },
                cx,
            );
        }
    }

    fn lock(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        #[cfg(target_os = "windows")]
        if !self
            .job
            .as_ref()
            .is_some_and(|job| matches!(job.kind, JobKind::SwitchAccount))
            && let Some(runtime) = &self.sharing
            && let Err(error) = runtime.control().locked(None)
        {
            self.sharing_notice = format!("Shared unlock: {error:#}");
        }
        self.clear_session(window, cx);
    }

    fn clear_session(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.reset_session_view(SessionReset::Lock, window, cx);
    }
    fn reset_session_view(
        &mut self,
        reset: SessionReset,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.reset_send_view(window, cx);
        self.invalidate_row_copy();
        #[cfg(target_os = "windows")]
        self.cancel_capture_confirmation(window, cx);
        self.sharing_suppressed_until = None;
        self.account_menu_open = false;
        let online_account = (reset == SessionReset::Lock)
            .then(|| self.online_account.clone())
            .flatten();
        let generated_history = self.generated_history_body.take().is_some();
        let ownership_dialog = self.ownership.invalidate();
        self.generated_history_account = None;
        self.generated_history_confirm = false;
        self.generated_history_generation = self.generated_history_generation.wrapping_add(1);
        self.generator_history_error.clear();
        let history_dialog = self.history_dialog_body.take().is_some();
        self.history_item = None;
        self.transfer_generation = self.transfer_generation.wrapping_add(1);
        self.transfer_picker = None;
        let row_dialog = self.row_menu.attachments.take().is_some() || self.row_menu.premium;
        self.row_menu.premium = false;
        self.row_menu.pending = None;
        self.clear_attachment_picker();
        self.transfer_mode = None;
        self.transfer_path = None;
        self.reset_transfer_password(window, cx);
        let transfer_dialog = self.transfer_dialog_body.take().is_some();
        let archive_dialog = self.archive_confirmation.take().is_some();
        let batch_dialog = self.item_batch.take().is_some();
        self.item_batch_body = None;
        self.batch_password = input(window, cx, "Master password", true);
        self.selected_items.clear();
        let custom_field_dialog = self.custom_field_dialog.take().is_some();
        self.custom_field_dialog_body = None;
        let folder_dialog = self.folder_dialog.take().is_some();
        self.folder_dialog_body = None;
        let generator_dialog = self.generator_draft.take().is_some();
        let uri_match_dialog = self.uri_match_confirmation.take().is_some();
        let settings_dialog = self.settings_dialog_body.take().is_some();
        let login_approval_dialog = self.login_approval_body.take().is_some();
        self.login_approval_review = None;
        let reprompt_dialog = self.reprompt_dialog_body.take().is_some();
        self.settings_tab = 0;
        self.generator_dialog_body = None;
        if self.delete_confirmation.take().is_some()
            || row_dialog
            || archive_dialog
            || custom_field_dialog
            || folder_dialog
            || batch_dialog
            || generator_dialog
            || uri_match_dialog
            || settings_dialog
            || login_approval_dialog
            || reprompt_dialog
            || transfer_dialog
            || history_dialog
            || generated_history
            || ownership_dialog
            || self.login_step.is_some()
            || self.auth_route == AuthRoute::Signup
            || self.auth_route == AuthRoute::PasswordChange
            || self.auth_route == AuthRoute::Sso
            || self.auth_route == AuthRoute::Device
        {
            window.close_all_dialogs(cx);
        }
        self.clear_clipboard(cx);
        if reset == SessionReset::Lock
            && let Some(job) = &mut self.job
        {
            if let Some(control) = &job.transfer {
                control.lock_session();
                control.cancel();
            }
            job.cancelled = true;
        }
        if reset == SessionReset::Lock
            && let Some(backend) = &mut self.backend
        {
            backend.lock();
            if let Some(notice) = backend.take_preference_notice() {
                self.preference_notice = notice;
            }
        }
        self.opened = false;
        self.confirm_sign_out = false;
        self.generated = Zeroizing::new(String::new());
        self.generator = GeneratorUi::new(window, cx);
        self.generator_options = Default::default();
        self.generator_settings_error.clear();
        self.generator_error.clear();
        self.bind_generator_inputs(window, cx);
        self.page = "Vault";
        self.data = Contents::default();
        self.folders = FolderScope::default();
        self.vault_directory = ScopeDirectory::default();
        self.creation_options = Default::default();
        self.vault_scope = VaultScope::All;
        self.selected_folders.clear();
        self.managed_folder_selection.clear();
        self.reset_folder_options(window, cx);
        self.folder_in_view = None;
        self.folder_cards_open = true;
        self.folders_open = false;
        self.folder_search
            .update(cx, |state, cx| state.set_value("", window, cx));
        self.editor = None;
        self.selected = None;
        self.item_cursor = None;
        self.revealed = false;
        self.revealed_fields.clear();
        self.revealed_custom_fields.clear();
        self.counted_custom_fields.clear();
        self.search_debounce = None;
        self.search_query.zeroize();
        self.parsed_search = Default::default();
        self.search
            .update(cx, |state, cx| state.set_value("", window, cx));
        self.clear_passwords(window, cx);
        self.online_account = online_account;
        self.error.clear();
        self.status = if self.job.is_some() {
            "Session hidden. Waiting for the current operation to finish; a request already sent cannot be undone."
        } else if self.remote { "Server vault locked. Unlock the saved vault with your master password, or sign in online." }
        else { "Vault locked. Enter your master password to reopen it." }.into();
        self.remote = false;
        self.refresh_accounts();
        self.refresh_agent();
        cx.notify();
    }

    fn refresh_agent(&mut self) {
        let enabled = self.agent.lock().expect("Agent state poisoned").enabled;
        let data = if enabled {
            self.backend.as_ref().and_then(DesktopVault::agent_contents)
        } else {
            None
        };
        {
            let mut state = self.agent.lock().expect("Agent state poisoned");
            state.generation = state.generation.wrapping_add(1);
            state.data = data;
        }
        self.pending_approval = None;
        while self.approvals.try_recv().is_ok() {}
    }

    fn approval_valid(&self, approval: &agent::Approval) -> bool {
        let state = self.agent.lock().expect("Agent state poisoned");
        self.opened
            && state.enabled
            && state.data.is_some()
            && state.generation == approval.generation
            && approval.created.elapsed() < Duration::from_secs(agent::APPROVAL_SECONDS)
            && !approval.reply.is_closed()
    }

    fn answer_approval(&mut self, approve: bool, cx: &mut Context<Self>) {
        self.ssh_dialog_open = false;
        if let Some(approval) = self.pending_approval.take() {
            let valid = self.approval_valid(&approval);
            let answer = approve && valid;
            self.status = if approval.reply.send(answer).is_err() {
                "SSH request has already ended."
            } else if answer {
                "SSH signing approved once."
            } else if !valid {
                "SSH request expired or the vault changed."
            } else {
                "SSH signing declined."
            }
            .into();
        }
        cx.notify();
    }

    fn poll_ssh(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        #[cfg(target_os = "windows")]
        if self.capture.confirming {
            return;
        }
        if self.delete_confirmation.is_some()
            || self.archive_confirmation.is_some()
            || self.folder_dialog.is_some()
        {
            return;
        }
        let status = self
            .agent
            .lock()
            .expect("Agent state poisoned")
            .status
            .clone();
        if self.agent_status != status {
            self.agent_status = status;
            self.notify_folder_dialog(cx);
            cx.notify();
        }
        if self
            .pending_approval
            .as_ref()
            .is_some_and(|approval| !self.approval_valid(approval))
        {
            self.pending_approval = None;
        }
        if self.pending_approval.is_none() && self.ssh_dialog_open {
            self.ssh_dialog_open = false;
            window.close_dialog(cx);
        }
        if self.pending_approval.is_some()
            || self.generated_history_body.is_some()
            || self.history_dialog_body.is_some()
            || self.transfer_dialog_body.is_some()
            || self.settings_dialog_body.is_some()
            || self.login_approval_body.is_some()
            || self.reprompt_dialog_body.is_some()
        {
            return;
        }
        while let Ok(approval) = self.approvals.try_recv() {
            if !self.approval_valid(&approval) {
                continue;
            }
            let name = approval.name.clone();
            let fingerprint = approval.fingerprint.clone();
            let digest = approval.digest.clone();
            let host = approval.host.clone();
            self.pending_approval = Some(approval);
            self.ssh_dialog_open = true;
            let weak = cx.entity().downgrade();
            window.open_dialog(cx,move |dialog,_,_| {
                let accept=weak.clone();let decline=weak.clone();
                dialog.title("Approve SSH signing").confirm().w(px(560.))
                    .button_props(DialogButtonProps::default().ok_text("Approve once").cancel_text("Decline"))
                    .child(div().flex().flex_col().gap_3()
                        .child(div().text_lg().child(name.clone()))
                        .child("A local application requests a signature. The requesting process is not identified.")
                        .child(div().child("Host / session binding").child(div().text_color(rgb(MUTED)).child(host.clone())))
                        .child(div().child("Key fingerprint").child(div().text_color(rgb(MUTED)).child(fingerprint.clone())))
                        .child(div().child("Payload SHA-256").child(div().text_color(rgb(MUTED)).child(digest.clone())))
                        .child(format!("Expires {} seconds after the request. Verify the host fingerprint before approving.",agent::APPROVAL_SECONDS)))
                    .on_ok(move |_,_,cx| {
                        if let Err(error)=accept.update(cx,|this,cx|this.answer_approval(true,cx)) {eprintln!("SSH approval view closed: {error}");}
                        true
                    })
                    .on_cancel(move |_,_,cx| {
                        if let Err(error)=decline.update(cx,|this,cx|this.answer_approval(false,cx)) {eprintln!("SSH approval view closed: {error}");}
                        true
                    })
            });
            window.activate_window();
            cx.notify();
            break;
        }
    }

    fn shutdown_agent(&mut self) {
        self.agent.lock().expect("Agent state poisoned").enabled = false;
        self.refresh_agent();
    }

    fn set_agent_enabled(&mut self, enabled: bool, cx: &mut Context<Self>) {
        if enabled && (!self.opened || self.job.is_some()) {
            self.error =
                "Unlock the vault and finish its current operation before enabling SSH.".into();
        } else {
            self.agent.lock().expect("Agent state poisoned").enabled = enabled;
            self.refresh_agent();
        }
        self.notify_folder_dialog(cx);
        cx.notify();
    }

    fn clear_clipboard(&mut self, cx: &App) {
        if let Some(owned) = self.clipboard.take()
            && owned.matches(
                cx.read_from_clipboard()
                    .and_then(|item| item.text())
                    .as_deref(),
            )
        {
            cx.write_to_clipboard(ClipboardItem::new_string(String::new()));
        }
    }

    fn copy_to_clipboard(&mut self, value: Zeroizing<String>, window: &mut Window, cx: &App) {
        cx.write_to_clipboard(ClipboardItem::new_string(value.to_string()));
        self.clipboard = Some(clipboard::OwnedCopy::new(
            value,
            self.clipboard_delay,
            Instant::now(),
        ));
        if self.minimize_on_copy {
            window.minimize_window();
        }
    }

    fn copy_username(&mut self, id: &str, window: &mut Window, cx: &mut Context<Self>) {
        if !self.opened
            || self.job.is_some()
            || self.selected.as_deref() != Some(id)
            || !self
                .backend
                .as_ref()
                .is_some_and(|backend| backend.item_access(id) == server::ItemAccess::Allowed)
        {
            return;
        }
        let Some(value) = self
            .data
            .items
            .iter()
            .find(|item| item.id == id && item.kind == Kind::Login && !item.username.is_empty())
            .map(|item| Zeroizing::new(item.username.clone()))
        else {
            return;
        };
        self.copy_to_clipboard(value, window, cx);
        self.error.clear();
        self.status = "Username copied to clipboard.".into();
        cx.notify();
    }

    fn save_clipboard_delay(
        &mut self,
        delay: clipboard::Delay,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.save_clipboard_options(
            clipboard::Options {
                delay,
                minimize_on_copy: self.minimize_on_copy,
            },
            window,
            cx,
        );
    }

    fn save_clipboard_options(
        &mut self,
        options: clipboard::Options,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let result = (|| {
            anyhow::ensure!(
                self.opened && self.job.is_none(),
                "Unlock the vault and finish its operation before changing preferences"
            );
            let account = self
                .backend
                .as_ref()
                .context("Vault is unavailable")?
                .active_account()?;
            clipboard::save_options(&self.path, &account, options)
        })();
        match result {
            Ok(()) => {
                self.clipboard_delay = options.delay;
                self.minimize_on_copy = options.minimize_on_copy;
                self.error.clear();
                self.status = "Clipboard preference saved for this account on this device.".into();
            }
            Err(error) => {
                self.status.clear();
                self.error = format!("Clipboard preference was not saved: {error:#}");
                self.clipboard_choice.update(cx, |state, cx| {
                    state.set_selected_value(&self.clipboard_delay, window, cx)
                });
            }
        }
        self.notify_folder_dialog(cx);
        cx.notify();
    }

    fn begin_edit(&mut self, item: Item, window: &mut Window, cx: &mut Context<Self>) {
        self.begin_editor(item, None, window, cx);
    }

    fn begin_clone(&mut self, id: &str, window: &mut Window, cx: &mut Context<Self>) {
        let draft = self
            .backend
            .as_ref()
            .context("Wait for the operation to finish")
            .and_then(|backend| backend.clone_draft(id));
        match draft {
            Ok(item) => self.begin_editor(item, Some(id.into()), window, cx),
            Err(error) => {
                self.error = error.to_string();
                cx.notify();
            }
        }
    }

    fn begin_editor(
        &mut self,
        mut item: Item,
        clone_source: Option<String>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !self.navigate(cx) {
            cx.notify();
            return;
        }
        let creation = if !self.data.items.iter().any(|old| old.id == item.id) {
            let (options, initial) = if let Some(source) = &clone_source {
                match self
                    .backend
                    .as_ref()
                    .context("Wait for the operation to finish")
                    .and_then(|backend| backend.clone_creation_options(source))
                {
                    Ok(clone) => (clone.options, Some(clone.initial)),
                    Err(error) => {
                        self.error = error.to_string();
                        cx.notify();
                        return;
                    }
                }
            } else {
                (
                    self.backend
                        .as_ref()
                        .map(DesktopVault::creation_options)
                        .unwrap_or_default(),
                    None,
                )
            };
            if clone_source.is_none() && !options.allows_kind(item.kind) {
                self.error = "Your organization policy restricts this item type.".into();
                cx.notify();
                return;
            }
            match CreationUi::new(options, &self.vault_scope, initial.as_ref(), window, cx) {
                Ok(creation) => Some(creation),
                Err(error) => {
                    self.error = error.to_string();
                    cx.notify();
                    return;
                }
            }
        } else {
            None
        };
        let source_id = clone_source.as_deref().unwrap_or(&item.id);
        self.select_item_context(Some(source_id.to_string()), false);
        if self.data.items.iter().any(|old| old.id == source_id)
            && let Err(error) = self
                .backend
                .as_ref()
                .context("Wait for the operation to finish")
                .and_then(|backend| backend.ensure_access(source_id))
        {
            self.error = error.to_string();
            cx.notify();
            return;
        }
        if self.data.items.iter().any(|old| old.id == source_id)
            && !self.backend.as_ref().is_some_and(|backend| {
                if clone_source.is_some() {
                    backend.can_clone(source_id)
                } else {
                    backend.can_edit(source_id)
                }
            })
        {
            self.error = "This item is read only.".into();
            cx.notify();
            return;
        }
        if item.kind == Kind::Passkey {
            self.error = "Passkeys must be managed by their credential provider.".into();
            cx.notify();
            return;
        }
        if item.kind == Kind::Ssh
            && item.secret.is_empty()
            && clone_source.is_none()
            && !self.data.items.iter().any(|old| old.id == item.id)
        {
            item.secret = agent::generate();
        }
        let folder_id = if self.data.items.iter().any(|old| old.id == source_id) {
            self.folders
                .folder_id(source_id)
                .flatten()
                .map(str::to_owned)
        } else {
            self.folder_in_view.clone()
        };
        let mut folder_names = std::collections::HashMap::new();
        let mut folder_choices = vec![FormChoice {
            value: "unfiled".into(),
            label: "No folder".into(),
        }];
        for option in self
            .folders
            .options
            .iter()
            .filter(|option| option.id.is_some())
        {
            let id = option.id.as_ref().expect("Folder has an ID");
            let value = format!("folder:{id}");
            let duplicate = self
                .folders
                .options
                .iter()
                .filter(|other| other.id.is_some() && other.name == option.name)
                .count()
                > 1;
            let name = if option.name.is_empty() {
                "—"
            } else {
                &option.name
            };
            let label = if duplicate {
                format!("{name} ({id})")
            } else {
                name.to_owned()
            };
            folder_names.insert(value.clone(), option.name.clone());
            folder_choices.push(FormChoice {
                value: value.into(),
                label: label.into(),
            });
        }
        let original_folder_choice: SharedString = match folder_id {
            Some(id) if folder_names.contains_key(&format!("folder:{id}")) => {
                let value = format!("folder:{id}");
                item.folder.clone_from(&folder_names[&value]);
                value.into()
            }
            Some(_) => {
                folder_choices.push(FormChoice {
                    value: "keep".into(),
                    label: "Unavailable folder (keep current)".into(),
                });
                "keep".into()
            }
            None => "unfiled".into(),
        };
        let folder = cx.new(|cx| {
            let mut state = SelectState::new(SearchableVec::new(folder_choices), None, window, cx)
                .searchable(true);
            state.set_selected_value(&original_folder_choice, window, cx);
            state
        });
        let custom_source = clone_source.as_deref().unwrap_or(&item.id).to_owned();
        if let Err(error) = self
            .backend
            .as_ref()
            .context("Wait for the operation to finish")
            .and_then(|backend| backend.populate_custom_fields(&mut item, &custom_source))
        {
            self.error = format!("{error:#}");
            cx.notify();
            return;
        }
        let custom_fields = item
            .custom_fields
            .clone()
            .unwrap_or_default()
            .into_iter()
            .enumerate()
            .map(|(id, field)| Self::custom_input(field, id, item.kind, window, cx))
            .collect::<Vec<_>>();
        let next_custom_id = custom_fields.len();
        let values = [
            &item.name,
            &item.username,
            &item.secret,
            &item.uri,
            &item.notes,
        ];
        let fields = std::array::from_fn(|index| {
            cx.new(|cx| {
                let mut state = InputState::new(window, cx).masked(index == 2);
                if index == 4 || (index == 2 && item.kind == Kind::Ssh) {
                    let rows = if index == 4 { 5 } else { 3 };
                    state = state.auto_grow(rows, rows);
                }
                state.set_value(values[index].clone(), window, cx);
                state
            })
        });
        let uris = if item.kind == Kind::Login {
            item.uri_rows()
                .into_iter()
                .map(|original| self.uri_input(original, window, cx))
                .collect()
        } else {
            Vec::new()
        };
        let form_details = item.details.clone().or_else(|| {
            if self.remote
                && self.data.items.iter().any(|old| old.id == item.id)
                && !self
                    .backend
                    .as_ref()
                    .is_some_and(|backend| backend.can_reveal(&item.id))
            {
                Details::new(item.kind)
            } else {
                None
            }
        });
        let details_fields = form_details
            .as_ref()
            .map(|details| {
                details
                    .fields()
                    .iter()
                    .map(|field| {
                        let value = details.value(field.key).expect("Known field");
                        let choices = Details::choices(field.key);
                        let control = if document_date::labels(field.key).is_some() {
                            StructuredControl::Date(Box::new(DateInput::new(value, window, cx)))
                        } else if choices.is_empty() {
                            StructuredControl::Text(cx.new(|cx| {
                                let mut state = InputState::new(window, cx).masked(field.sensitive);
                                let value = if field.key == "pin" {
                                    value.chars().filter(char::is_ascii_digit).collect()
                                } else {
                                    value.to_string()
                                };
                                state.set_value(value, window, cx);
                                state
                            }))
                        } else {
                            let mut choices: Vec<FormChoice> = choices
                                .iter()
                                .map(|choice| FormChoice {
                                    value: (*choice).into(),
                                    label: Details::choice_label(field.key, choice).into(),
                                })
                                .collect();
                            if !value.is_empty()
                                && !choices.iter().any(|choice| choice.value.as_ref() == value)
                            {
                                choices.push(FormChoice {
                                    value: value.to_string().into(),
                                    label: value.to_string().into(),
                                });
                            }
                            StructuredControl::Choice(cx.new(|cx| {
                                let mut state = SelectState::new(choices, None, window, cx);
                                state.set_selected_value(
                                    &SharedString::from(value.to_string()),
                                    window,
                                    cx,
                                );
                                state
                            }))
                        };
                        StructuredInput { field, control }
                    })
                    .collect::<Vec<_>>()
            })
            .unwrap_or_default();
        let mut details_subscriptions: Vec<Subscription> = details_fields
            .iter()
            .filter_map(|field| {
                if let StructuredControl::Choice(state) = &field.control {
                    Some(cx.subscribe(
                        state,
                        |_, _, _: &gpui_component::select::SelectEvent<Vec<FormChoice>>, cx| {
                            cx.notify()
                        },
                    ))
                } else {
                    None
                }
            })
            .collect();
        for field in &details_fields {
            if let StructuredControl::Date(date) = &field.control {
                details_subscriptions.extend(date.subscriptions(window, cx));
            }
        }
        details_subscriptions.push(cx.subscribe(
            &folder,
            |this, _, _: &gpui_component::select::SelectEvent<SearchableVec<FormChoice>>, cx| {
                if let Some(editor) = &mut this.editor {
                    editor.confirm_discard = false;
                }
                cx.notify();
            },
        ));
        if item.kind == Kind::Ssh {
            for index in [0, 2] {
                details_subscriptions.push(cx.subscribe(
                    &fields[index],
                    |_, _, event: &InputEvent, cx| {
                        if matches!(event, InputEvent::Change) {
                            cx.notify();
                        }
                    },
                ));
            }
        }
        if let Some(field) = details_fields.iter().find(|field| field.field.key == "pin")
            && let StructuredControl::Text(pin) = &field.control
        {
            details_subscriptions.push(cx.subscribe_in(
                pin,
                window,
                |_, state, event, window, cx| {
                    if matches!(event, InputEvent::Change) {
                        let value = state.read(cx).value();
                        let filtered: String = value.chars().filter(char::is_ascii_digit).collect();
                        if filtered != value.as_ref() {
                            state.update(cx, |state, cx| state.set_value(filtered, window, cx));
                        }
                    }
                },
            ));
        }
        let details_subscription = details_fields
            .iter()
            .find(|field| field.field.key == "number")
            .and_then(|field| {
                let StructuredControl::Text(number) = &field.control else {
                    return None;
                };
                Some(
                    cx.subscribe_in(number, window, |this, state, event, window, cx| {
                        if matches!(event, InputEvent::Change)
                            && let Some(brand) = Card::brand_for(state.read(cx).value().as_ref())
                            && let Some(editor) = &this.editor
                            && let Some(field) = editor
                                .details_fields
                                .iter()
                                .find(|field| field.field.key == "brand")
                            && let StructuredControl::Choice(choice) = &field.control
                        {
                            choice.update(cx, |state, cx| {
                                state.set_selected_value(&SharedString::from(brand), window, cx)
                            });
                            cx.notify();
                        }
                    }),
                )
            });
        if let Some(subscription) = details_subscription {
            details_subscriptions.push(subscription);
        }
        self.editor = Some(Editor {
            creation,
            totp: {
                let field = input(window, cx, "Base32 key or otpauth:// URI", true);
                field.update(cx, |state, cx| {
                    state.set_value(item.totp.clone().unwrap_or_default(), window, cx)
                });
                field
            },
            original: item,
            custom_fields,
            next_custom_id,
            clone_source,
            fields,
            uris,
            uri_scroll: gpui::ScrollHandle::new(),
            folder,
            folder_names,
            original_folder_choice,
            details_fields,
            _details_subscriptions: details_subscriptions,
            revealed_fields: Default::default(),
            confirm_discard: false,
        });
        cx.notify();
    }

    fn floating_details(&self, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .id("details-overlay")
            .track_focus(&self.details_focus)
            .absolute()
            .right_0()
            .top_0()
            .bottom_0()
            .w(px(460.))
            .flex()
            .flex_col()
            .occlude()
            .shadow_lg()
            .border_l_1()
            .border_color(rgb(LINE))
            .bg(rgb(design::BACKGROUND))
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .p_4()
                    .border_b_1()
                    .border_color(rgb(LINE))
                    .child(if self.editor.is_some() {
                        "Edit item"
                    } else {
                        "Item details"
                    })
                    .child(action("close-details", "Close").on_click(cx.listener(
                        |this, _, window, cx| {
                            if this.navigate(cx) {
                                this.select_item(None);
                                this.search.update(cx, |state, cx| state.focus(window, cx));
                            }
                            cx.notify();
                        },
                    ))),
            )
            .child(
                div()
                    .relative()
                    .flex_1()
                    .min_h_0()
                    .child(
                        div()
                            .id("details")
                            .size_full()
                            .overflow_y_scroll()
                            .track_scroll(&self.details_scroll)
                            .p_5()
                            .pr_6()
                            .child(self.details(cx)),
                    )
                    .child(
                        div().absolute().inset_0().child(
                            Scrollbar::vertical(&self.details_scroll)
                                .scrollbar_show(ScrollbarShow::Always),
                        ),
                    ),
            )
    }

    fn sidebar(&self, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .w(px(260.))
            .h_full()
            .flex_none()
            .p_3()
            .flex()
            .flex_col()
            .gap_1()
            .bg(rgb(design::NAV))
            .text_color(rgb(0xffffff))
            .child(
                div()
                    .px_4()
                    .py_5()
                    .text_xl()
                    .font_weight(gpui::FontWeight::SEMIBOLD)
                    .child("Harbor Vault"),
            )
            .child(
                div()
                    .relative()
                    .flex_1()
                    .min_h_0()
                    .child(
                        div()
                            .id("navigation")
                            .size_full()
                            .pr_2()
                            .track_scroll(&self.navigation_scroll)
                            .overflow_y_scroll()
                            .flex()
                            .flex_col()
                            .gap_1()
                            .child(
                                div()
                                    .px_4()
                                    .pt_3()
                                    .pb_2()
                                    .text_xs()
                                    .text_color(rgb(0xb4c2d4))
                                    .child("VAULTS"),
                            )
                            .child(self.vault_scope_navigation(cx))
                            .children(
                                FILTERS
                                    .into_iter()
                                    .filter(|(filter, _)| match filter {
                                        Filter::Kind(kind) => {
                                            self.vault_directory.shows_type(*kind)
                                        }
                                        _ => true,
                                    })
                                    .map(|(filter, label)| {
                                        let count = self
                                            .data
                                            .items
                                            .iter()
                                            .filter(|item| {
                                                self.vault_directory.visible(&item.id)
                                                    && filter.matches_category(item)
                                                    && (matches!(
                                                        filter,
                                                        Filter::Trash | Filter::Archive
                                                    ) || self
                                                        .vault_directory
                                                        .matches(&self.vault_scope, &item.id))
                                            })
                                            .count();
                                        Button::new(SharedString::from(format!("nav-{label}")))
                                            .custom(nav_style(cx))
                                            .child(
                                                div()
                                                    .text_color(rgb(0xffffff))
                                                    .child(format!("{label}   {count}")),
                                            )
                                            .w_full()
                                            .justify_start()
                                            .h(px(36.))
                                            .text_color(rgb(0xffffff))
                                            .when(
                                                self.page == "Vault"
                                                    && self.folder_in_view.is_none()
                                                    && self.filter == filter,
                                                |el| el.bg(rgb(design::NAV_SELECTED)),
                                            )
                                            .on_click(cx.listener(move |this, _, window, cx| {
                                                if this.navigate(cx) {
                                                    this.page = "Vault";
                                                    this.filter = filter;
                                                    if matches!(
                                                        filter,
                                                        Filter::Trash | Filter::Archive
                                                    ) {
                                                        this.vault_scope = VaultScope::All;
                                                    }
                                                    this.folder_in_view = None;
                                                    this.reset_folder_options(window, cx);
                                                    this.select_item(None);
                                                }
                                                cx.notify();
                                            }))
                                    }),
                            )
                            .child(
                                Button::new("manage-folders")
                                    .custom(nav_style(cx))
                                    .label("My folders")
                                    .w_full()
                                    .justify_start()
                                    .h(px(36.))
                                    .text_color(rgb(0xffffff))
                                    .when(
                                        self.page == "My folders" || self.folder_in_view.is_some(),
                                        |el| el.bg(rgb(design::NAV_SELECTED)),
                                    )
                                    .on_click(cx.listener(|this, _, window, cx| {
                                        if this.navigate(cx) {
                                            this.page = "My folders";
                                            this.folder_in_view = None;
                                            this.reset_folder_options(window, cx);
                                            this.select_item(None);
                                        }
                                        cx.notify();
                                    })),
                            )
                            .child(self.send_navigation(cx))
                            .child(
                                div()
                                    .px_4()
                                    .pt_5()
                                    .pb_2()
                                    .text_xs()
                                    .text_color(rgb(0xb4c2d4))
                                    .child("TOOLS & SETTINGS"),
                            )
                            .children(
                                [
                                    "Generator",
                                    "Generator history",
                                    "Import data",
                                    "Export vault",
                                    "Settings",
                                    "About",
                                ]
                                .into_iter()
                                .map(|page| {
                                    Button::new(page)
                                        .custom(nav_style(cx))
                                        .child(div().text_color(rgb(0xffffff)).child(page))
                                        .w_full()
                                        .justify_start()
                                        .h(px(36.))
                                        .text_color(rgb(0xffffff))
                                        .disabled(self.remote && page == "Import data")
                                        .when(self.remote && page == "Import data", |el| {
                                            el.tooltip("Available for the local vault")
                                        })
                                        .when(self.page == page, |el| {
                                            el.bg(rgb(design::NAV_SELECTED))
                                        })
                                        .on_click(cx.listener(move |this, _, window, cx| {
                                            if page == "Generator history" {
                                                this.open_generated_history(window, cx);
                                                return;
                                            }
                                            if page == "Settings" {
                                                this.open_settings(window, cx);
                                                return;
                                            }
                                            if page == "Import data" {
                                                this.open_transfer(
                                                    TransferMode::Import,
                                                    window,
                                                    cx,
                                                );
                                                return;
                                            }
                                            if page == "Export vault" {
                                                this.open_transfer(
                                                    TransferMode::Export,
                                                    window,
                                                    cx,
                                                );
                                                return;
                                            }
                                            if this.navigate(cx) {
                                                this.page = page;
                                                this.folder_in_view = None;
                                                this.reset_folder_options(window, cx);
                                                this.select_item(None);
                                                if page == "Generator" {
                                                    this.regenerate(window, cx);
                                                }
                                            }
                                            cx.notify();
                                        }))
                                }),
                            ),
                    )
                    .child(
                        div().absolute().inset_0().child(
                            Scrollbar::vertical(&self.navigation_scroll)
                                .scrollbar_show(ScrollbarShow::Always),
                        ),
                    ),
            )
            .child(
                div()
                    .border_t_1()
                    .border_color(rgb(0x314477))
                    .p_3()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .child(if self.remote {
                        format!(
                            "{} · {}",
                            self.email.read(cx).value(),
                            if self.server_choice == "Self-hosted" {
                                self.address.read(cx).value().to_string()
                            } else {
                                self.server_choice.to_string()
                            }
                        )
                    } else {
                        "My vault · This device".into()
                    })
                    .child(
                        Button::new("lock")
                            .custom(nav_style(cx))
                            .label("Lock vault")
                            .text_color(rgb(0xffffff))
                            .on_click(cx.listener(|this, _, window, cx| this.lock(window, cx))),
                    )
                    .child(self.account_switcher(true, cx))
                    .when(self.remote, |el| {
                        el.child(
                            Button::new("sign-out")
                                .custom(nav_style(cx))
                                .label("Sign out")
                                .disabled(self.job.is_some())
                                .on_click(cx.listener(|this, _, _, cx| {
                                    if this.navigate(cx) {
                                        this.confirm_sign_out = true;
                                    }
                                    cx.notify();
                                })),
                        )
                    })
                    .when(self.confirm_sign_out, |el| {
                        el.child("Remove this account's saved vault from this device?")
                            .child(
                                Button::new("confirm-sign-out")
                                    .custom(nav_style(cx))
                                    .label("Confirm sign out")
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.confirm_sign_out = false;
                                        this.start_job(
                                            JobKind::SignOut,
                                            |backend| backend.sign_out(),
                                            cx,
                                        );
                                    })),
                            )
                            .child(
                                Button::new("cancel-sign-out")
                                    .custom(nav_style(cx))
                                    .label("Cancel")
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.confirm_sign_out = false;
                                        cx.notify();
                                    })),
                            )
                    }),
            )
    }

    fn cancel_pending_login(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.lock(window, cx);
        if self.job.is_none() {
            self.status = "Sign-in cancelled. Enter your credentials to start again.".into();
        }
        self.master.update(cx, |state, cx| state.focus(window, cx));
    }

    fn submit_login_code(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.job.is_some() || self.login_step.is_none() || self.opened {
            return;
        }
        let code = Zeroizing::new(self.otp.read(cx).value().to_string());
        if code.is_empty() {
            self.error = "Enter a verification code.".into();
            self.otp.update(cx, |state, cx| state.focus(window, cx));
            cx.notify();
            return;
        }
        let remember = if cfg!(target_os = "windows") && self.login_remember {
            harbor_vault::login_challenge::RememberChoice::ThisDevice
        } else {
            harbor_vault::login_challenge::RememberChoice::No
        };
        self.start_job(
            JobKind::CompleteLogin,
            move |backend| backend.complete_login_with(&code, remember),
            cx,
        );
    }

    fn resend_login_code(&mut self, cx: &mut Context<Self>) {
        if self.job.is_some()
            || !matches!(
                self.login_step,
                Some(
                    harbor_vault::login_challenge::LoginStep::NewDevice
                        | harbor_vault::login_challenge::LoginStep::Email
                )
            )
        {
            return;
        }
        self.start_job(
            JobKind::ResendLoginCode,
            DesktopVault::resend_login_code,
            cx,
        );
    }

    fn server_address(&self, cx: &App) -> String {
        if self.server_choice == "Self-hosted" {
            self.address.read(cx).value().to_string()
        } else {
            self.server_choice.to_owned()
        }
    }

    fn show_password_hint(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.job.is_some() || self.opened || !self.server_mode || self.login_step.is_some() {
            return;
        }
        self.restore_pending = false;
        self.saved_mode = false;
        self.clear_passwords(window, cx);
        self.auth_route = AuthRoute::PasswordHint;
        self.error.clear();
        self.status.clear();
        self.email.update(cx, |state, cx| state.focus(window, cx));
        cx.notify();
    }

    fn cancel_password_hint(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.auth_route != AuthRoute::PasswordHint {
            return;
        }
        self.lock(window, cx);
        self.restore_pending = false;
        if self.job.is_none() {
            self.status.clear();
        }
        self.email.update(cx, |state, cx| state.focus(window, cx));
        cx.notify();
    }

    fn request_password_hint(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.job.is_some() || self.opened || self.auth_route != AuthRoute::PasswordHint {
            return;
        }
        let email = self.email.read(cx).value().to_string();
        if let Err(error) = harbor_vault::auth_help::validate_hint_email(&email) {
            self.error = error.to_string();
            self.email.update(cx, |state, cx| state.focus(window, cx));
            cx.notify();
            return;
        }
        let address = self.server_address(cx);
        self.start_job(
            JobKind::PasswordHint,
            move |backend| backend.request_password_hint(&address, &email),
            cx,
        );
    }

    fn open_recovery(&mut self, cx: &mut Context<Self>) {
        if self.job.is_some()
            || self.opened
            || !self
                .login_step
                .is_some_and(|step| step != harbor_vault::login_challenge::LoginStep::NewDevice)
        {
            return;
        }
        match harbor_vault::auth_help::recovery_url(&self.server_address(cx)) {
            Ok(url) => {
                cx.open_url(&url);
                self.error.clear();
                self.status = "Continue two-step recovery in your browser.".into();
            }
            Err(error) => self.error = error.to_string(),
        }
        cx.notify();
    }

    fn server_environment_controls(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let busy = self.job.is_some();
        div()
            .flex()
            .flex_col()
            .gap_3()
            .child(
                div().flex().p(px(3.)).gap(px(3.)).rounded_lg().bg(rgb(0xf1f3f8)).children(
                    ["Bitwarden US", "Bitwarden EU", "Self-hosted"]
                        .into_iter()
                        .map(|choice| {
                            let selected = self.server_choice == choice;
                            div()
                                .id(choice)
                                .flex_1()
                                .py(px(6.))
                                .rounded_md()
                                .flex()
                                .justify_center()
                                .text_sm()
                                .when(!busy && !self.saved_mode, |el| el.cursor_pointer())
                                .text_color(rgb(if selected { design::BODY } else { MUTED }))
                                .when(selected, |el| {
                                    el.bg(rgb(0xffffff))
                                        .shadow_sm()
                                        .font_weight(gpui::FontWeight::SEMIBOLD)
                                })
                                .child(choice)
                                .on_click(cx.listener(move |this, _, window, cx| {
                                    if this.job.is_none() && !this.saved_mode {
                                        if this.server_choice != choice {
                                            this.error.clear();
                                            this.status.clear();
                                            // A self-hosted address that answered before needs no new check.
                                            let remembered = match harbor_vault::login_prefs::load(&this.path) {
                                                Ok(prefs) => prefs.map(|p| p.address).unwrap_or_default(),
                                                Err(error) => {
                                                    this.preference_notice = format!("Cannot restore sign-in choice: {error:#}");
                                                    String::new()
                                                }
                                            };
                                            this.host_ready = choice == "Self-hosted" && !remembered.is_empty();
                                            if this.host_ready {
                                                this.address.update(cx, |state, cx| {
                                                    state.set_value(remembered, window, cx)
                                                });
                                            }
                                        }
                                        this.server_choice = choice;
                                        this.save_login_prefs(cx);
                                        if this.auth_route == AuthRoute::Signup {
                                            this.show_signup(window, cx);
                                        }
                                    }
                                    cx.notify();
                                }))
                        }),
                ),
            )
            .when(self.server_choice == "Self-hosted", |el| {
                el.child(field(
                    "Server URL",
                    &self.address,
                    busy || self.saved_mode || self.host_ready,
                ))
            })
    }

    /// Hosted Bitwarden needs no check; a self-hosted address must have answered once.
    fn server_ready(&self) -> bool {
        self.server_choice != "Self-hosted" || self.host_ready || self.saved_mode
    }

    fn save_login_prefs(&mut self, cx: &App) {
        let previous = match harbor_vault::login_prefs::load(&self.path) {
            Ok(previous) => previous.unwrap_or_default(),
            Err(error) => {
                self.preference_notice = format!("Cannot remember sign-in choice: {error:#}");
                return;
            }
        };
        let prefs = harbor_vault::login_prefs::LoginPrefs {
            server_mode: self.server_mode,
            server_choice: self.server_choice.to_owned(),
            address: if self.server_choice == "Self-hosted" && self.host_ready {
                self.address.read(cx).value().trim().to_owned()
            } else {
                previous.address
            },
            email: if self.server_mode && self.opened {
                self.email.read(cx).value().trim().to_owned()
            } else {
                previous.email
            },
        };
        if let Err(error) = harbor_vault::login_prefs::save(&self.path, &prefs) {
            self.preference_notice = format!("Cannot remember sign-in choice: {error:#}");
        }
    }

    fn connect_server(&mut self, _window: &mut Window, cx: &mut Context<Self>) {
        if self.job.is_some() || self.opened || !self.server_mode {
            return;
        }
        let address = self.server_address(cx);
        self.error.clear();
        self.status = "Connecting…".into();
        self.start_job(
            JobKind::ProbeServer,
            move |backend| backend.probe_server(&address),
            cx,
        );
    }

    fn password_hint_card(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let busy = self.job.is_some();
        div().size_full().bg(rgb(design::BACKGROUND)).flex().items_center().justify_center()
            .key_context("HarborPasswordHint")
            .on_action(cx.listener(|this,_:&CancelPasswordHint,window,cx|{this.cancel_password_hint(window,cx);cx.stop_propagation();}))
            .child(div().id("password-hint").w(px(496.)).max_h_full().overflow_y_scroll().p_8().bg(rgb(0xffffff)).border_1().border_color(rgb(LINE)).rounded_2xl().flex().flex_col().gap_4()
                .child(div().text_3xl().child("Harbor Vault"))
                .child(div().text_xl().child("Request password hint"))
                .child(div().text_sm().text_color(rgb(MUTED)).child("Enter your account email address and your password hint will be sent to you"))
                .child(self.server_environment_controls(cx))
                .child(field("Account email",&self.email,busy))
                .child(primary_action("request-password-hint",if busy{"Working…"}else{"Request hint"}).disabled(busy).on_click(cx.listener(|this,_,window,cx|this.request_password_hint(window,cx))))
                .child(action("cancel-password-hint","Cancel").on_click(cx.listener(|this,_,window,cx|this.cancel_password_hint(window,cx))))
                .child(self.messages()))
    }

    fn login_verification(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let device = self.login_step == Some(harbor_vault::login_challenge::LoginStep::NewDevice);
        let email = self.login_step == Some(harbor_vault::login_challenge::LoginStep::Email);
        let yubikey = self.login_step == Some(harbor_vault::login_challenge::LoginStep::Yubikey);
        let busy = self.job.is_some();
        let description = if device {
            "Enter the verification code sent to your account email to continue signing in."
                .to_owned()
        } else if email {
            format!(
                "Enter the verification code sent to {}.",
                self.login_email_hint
                    .as_deref()
                    .unwrap_or("your email address")
            )
        } else if yubikey {
            "Press your YubiKey to authenticate".to_owned()
        } else {
            "Enter the verification code from your authenticator app.".to_owned()
        };
        div()
            .size_full()
            .bg(rgb(design::BACKGROUND))
            .flex()
            .items_center()
            .justify_center()
            .key_context("HarborLoginVerification")
            .on_action(cx.listener(|this, _: &CancelLogin, window, cx| {
                this.cancel_pending_login(window, cx);
                cx.stop_propagation();
            }))
            .child(
                div()
                    .id("login-verification")
                    .w(px(496.))
                    .max_h_full()
                    .overflow_y_scroll()
                    .p_8()
                    .bg(rgb(0xffffff))
                    .border_1()
                    .border_color(rgb(LINE))
                    .rounded_2xl()
                    .flex()
                    .flex_col()
                    .gap_4()
                    .child(div().text_3xl().child("Harbor Vault"))
                    .child(div().text_xl().child(if device {
                        "Verify your device"
                    } else {
                        "Two-step login"
                    }))
                    .child(div().text_sm().text_color(rgb(MUTED)).child(description))
                    .child(field("Verification code", &self.otp, busy))
                    .when(!device, |el| {
                        el.child(
                            Checkbox::new("remember-login-device")
                                .min_h(px(32.))
                                .items_center()
                                .label("Don't ask again on this device for 30 days")
                                .checked(self.login_remember)
                                .disabled(busy || !cfg!(target_os = "windows"))
                                .on_click(cx.listener(|this, checked, _, cx| {
                                    if this.job.is_none() && this.login_step.is_some_and(|step| {
                                        step != harbor_vault::login_challenge::LoginStep::NewDevice
                                    }) {
                                        this.login_remember = *checked;
                                        cx.notify();
                                    }
                                })),
                        )
                    })
                    .when(!device && !cfg!(target_os = "windows"), |el| {
                        el.child(
                            div()
                                .text_sm()
                                .text_color(rgb(MUTED))
                                .child("Remembering this device is unavailable on this platform."),
                        )
                    })
                    .when(device || email, |el| {
                        el.child(
                            action("resend-login-code", "Resend code")
                                .disabled(busy)
                                .on_click(cx.listener(|this, _, _, cx| this.resend_login_code(cx))),
                        )
                    })
                    .child(
                        primary_action(
                            "complete-login",
                            if busy {
                                "Working…"
                            } else {
                                "Continue logging in"
                            },
                        )
                        .disabled(busy || self.otp.read(cx).value().is_empty())
                        .on_click(
                            cx.listener(|this, _, window, cx| this.submit_login_code(window, cx)),
                        ),
                    )
                    .when(!device && self.login_methods.len() > 1, |el| {
                        el.child(
                            action("select-login-method", "Select another method")
                                .disabled(busy)
                                .on_click(cx.listener(|this, _, window, cx| {
                                    this.show_login_methods(window, cx)
                                })),
                        )
                    })
                    .when(!device, |el| {
                        el.child(
                            action("recover-two-factor", "Use your recovery code")
                                .disabled(busy)
                                .on_click(cx.listener(|this, _, _, cx| this.open_recovery(cx))),
                        )
                    })
                    .child(action("cancel-login", "Back").on_click(
                        cx.listener(|this, _, window, cx| this.cancel_pending_login(window, cx)),
                    ))
                    .child(self.messages()),
            )
    }

    fn select_login_method(
        &mut self,
        method: harbor_vault::login_challenge::LoginStep,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.job.is_some()
            || self.opened
            || !self.login_methods.contains(&method)
            || self.login_step == Some(harbor_vault::login_challenge::LoginStep::NewDevice)
        {
            return;
        }
        window.close_dialog(cx);
        self.login_remember = false;
        self.start_job(
            JobKind::SelectLoginMethod,
            move |backend| backend.select_login_method(method),
            cx,
        );
    }

    fn show_login_methods(&self, window: &mut Window, cx: &mut Context<Self>) {
        if self.job.is_some()
            || self.opened
            || self.login_methods.len() < 2
            || self.login_step == Some(harbor_vault::login_challenge::LoginStep::NewDevice)
        {
            return;
        }
        let methods = self.login_methods.clone();
        let weak = cx.entity().downgrade();
        window.open_dialog(cx, move |dialog, _, _| {
            dialog.title("Select another method").w(px(496.)).child(
                div()
                    .flex()
                    .flex_col()
                    .gap_3()
                    .children(methods.iter().map(|method| {
                        let method = *method;
                        let weak = weak.clone();
                        let (id, label) = match method {
                            harbor_vault::login_challenge::LoginStep::Email => {
                                ("login-method-email", "Email")
                            }
                            harbor_vault::login_challenge::LoginStep::Yubikey => {
                                ("login-method-yubikey", "Yubico OTP security key")
                            }
                            _ => ("login-method-authenticator", "Authenticator app"),
                        };
                        action(id, label).on_click(move |_, window, cx| {
                            if let Err(error) = weak
                                .update(cx, |this, cx| this.select_login_method(method, window, cx))
                            {
                                eprintln!("Login method view closed: {error}");
                            }
                        })
                    })),
            )
        });
    }

    fn auth(&self, cx: &mut Context<Self>) -> gpui::AnyElement {
        if self.auth_route == AuthRoute::Device {
            return self.device_login_card(cx);
        }
        if self.auth_route == AuthRoute::Sso {
            return self.sso_card(cx);
        }
        if self.auth_route == AuthRoute::PasswordChange {
            return self.password_change_card(cx);
        }
        if self.auth_route == AuthRoute::Signup {
            return self.signup_card(cx);
        }
        if self.auth_route == AuthRoute::PasswordHint {
            return self.password_hint_card(cx).into_any_element();
        }
        if self.login_step.is_some() {
            return self.login_verification(cx).into_any_element();
        }
        if self.server_mode
            && let Some(account) = &self.online_account
            && server::Endpoints::new(&self.server_address(cx))
                .and_then(|endpoints| {
                    server::SavedAccount::from_endpoints(
                        &endpoints,
                        self.email.read(cx).value().as_ref(),
                    )
                })
                .is_ok_and(|selected| &selected == account)
        {
            return self.online_lock_card(account.clone(), cx);
        }
        let busy = self.job.is_some();
        let ready = !self.server_mode || self.server_ready();
        div().size_full().bg(rgb(design::BACKGROUND)).flex().items_center().justify_center()
            .child(div().id("sign-in").w(px(496.)).min_h(px(540.)).max_h_full().overflow_y_scroll().p_8().bg(rgb(0xffffff)).border_1().border_color(rgb(LINE)).rounded_2xl()
                .flex().flex_col().gap_4()
                .child(div().flex().items_start().justify_between().gap_3()
                    .child(div().flex().flex_col().gap_1()
                        .child(div().text_3xl().child("Harbor Vault"))
                        .child(div().text_sm().text_color(rgb(MUTED)).child(if self.server_mode && self.saved_mode { "Unlock your saved account" }
                            else if self.server_mode { "Sign in to your server account" }
                            else if self.local_exists { "Unlock your local vault" } else { "Create a local vault on this device" })))
                    // Label on the left, square switch on the right: knob left = Local vault, right = Server account.
                    .child(div().id("mode-toggle").flex_none().mt(px(6.)).flex().items_center().gap_2().cursor_pointer()
                        .on_click(cx.listener(|this, _, window, cx| {
                            if this.job.is_none() {
                                this.status.clear();
                                this.restore_pending=false; this.server_mode = !this.server_mode; this.saved_mode=false; this.error.clear(); this.clear_passwords(window, cx);
                                this.save_login_prefs(cx);
                            }
                            cx.notify();
                        }))
                        .child(div().w(px(104.)).flex().justify_end().text_sm().font_weight(gpui::FontWeight::SEMIBOLD)
                            .text_color(rgb(if self.server_mode { 0x2e9e6f } else { 0x4a5578 }))
                            .child(if self.server_mode { "Server account" } else { "Local vault" }))
                        .child(div().w(px(52.)).h(px(28.)).p(px(3.)).rounded_md().flex().items_center()
                            .bg(rgb(if self.server_mode { 0x40bc88 } else { 0xccd0e2 }))
                            .when(self.server_mode, |el| el.justify_end())
                            .child(div().size(px(22.)).rounded_sm().bg(rgb(0xffffff)).shadow_sm()))))
                .when(!self.saved_accounts.is_empty()||!self.account_sessions.inactive_unlocked().is_empty()||self.local_exists,|el|el.child(self.account_switcher(false,cx)))
                .children(self.account_errors.iter().map(|error|div().text_sm().text_color(rgb(0xa13333)).child(error.clone())))
                .when(self.server_mode && !self.saved_mode, |el| el.child(self.server_environment_controls(cx)))
                .when(self.server_mode && ready && self.server_choice == "Self-hosted" && !self.saved_mode, |el| el.child(
                    div().flex().justify_end().child(text_link("change-server", "Change server")
                        .on_click(cx.listener(|this, _, _, cx| { if this.job.is_none() { this.host_ready = false; this.error.clear(); this.status.clear(); } cx.notify(); })))))
                .when(self.server_mode && !ready, |el| el.child(primary_action("connect-server", if busy { "Connecting…" } else { "Connect" }).disabled(busy)
                    .on_click(cx.listener(|this, _, window, cx| this.connect_server(window, cx)))))
                .when(self.server_mode && ready, |el| el.child(field("Email", &self.email, busy||self.saved_mode)))
                .when(ready, |el| el.child(self.auth_password_field(false, cx)))
                .when(!self.server_mode && !self.local_exists, |el| el.child(self.auth_password_field(true, cx)))
                .when(ready, |el| el.child(primary_action("unlock", if busy { "Working…" } else if self.server_mode { "Sign in" }
                    else if self.local_exists { "Unlock" } else { "Create vault" }).disabled(busy).on_click(cx.listener(|this, _, window, cx| this.unlock(window, cx)))))
                .when(busy, |el| el.child(div().flex().justify_center().child(text_link("cancel-job", "Cancel")
                    .on_click(cx.listener(|this, _, window, cx| this.lock(window, cx))))))
                .when(self.server_mode && ready && !busy, |el| el.child(div().flex().flex_wrap().justify_center().gap_4()
                    .when(self.saved_mode, |el| el.child(text_link("online-account", "Sign in online instead").on_click(cx.listener(|this,_,window,cx| {
                        if this.job.is_none(){this.restore_pending=false;this.saved_mode=false;this.clear_passwords(window,cx);this.error.clear();this.status.clear();}
                        cx.notify();
                    }))))
                    .when(!self.saved_mode, |el| el
                        .child(text_link("password-hint", "Forgot password?").on_click(cx.listener(|this,_,window,cx|this.show_password_hint(window,cx))))
                        .child(text_link("sso-login", "Single sign-on").on_click(cx.listener(|this,_,window,cx|this.start_sso_ui(window,cx)))))
                    .when(self.device_login_available(cx), |el| el.child(text_link("device-login", "Log in with device").on_click(cx.listener(|this,_,window,cx|this.start_device_login_ui(window,cx)))))))
                .when(self.server_mode && ready && !busy && !self.saved_mode, |el| el.child(div().flex().justify_center().gap_1().text_sm()
                    .child(div().text_color(rgb(MUTED)).child("No account?"))
                    .child(text_link("create-account", "Create account").on_click(cx.listener(|this,_,window,cx|this.show_signup(window,cx))))))
                .when(!self.server_mode && !self.local_exists, |el| el.child(div().text_sm().text_color(rgb(MUTED))
                    .child("The master password cannot be recovered. Keep a backup of harbor.vault.")))
                .child(self.messages())
                .when(self.agent.lock().expect("Agent state poisoned").enabled,|el|el.child(
                    action("disable-locked-ssh","Disable SSH agent").on_click(cx.listener(|this,_,_,cx|this.set_agent_enabled(false,cx)))))).into_any_element()
    }

    fn auth_password_field(&self, confirmation: bool, cx: &mut Context<Self>) -> impl IntoElement {
        let (label, state, visible) = if confirmation {
            (
                if self.auth_route == AuthRoute::PasswordChange {
                    "Confirm new master password"
                } else {
                    "Confirm password (12+ characters)"
                },
                &self.confirm,
                self.confirm_visible,
            )
        } else {
            (
                if self.auth_route == AuthRoute::PasswordChange {
                    "New master password"
                } else {
                    "Master password"
                },
                &self.master,
                self.master_visible,
            )
        };
        let busy = self.job.is_some();
        field_with_input(
            label,
            state,
            Input::new(state).disabled(busy).suffix(
                visibility_button(
                    (if confirmation {
                        "toggle-confirm-password"
                    } else {
                        "toggle-master-password"
                    })
                    .into(),
                    visible,
                    busy,
                    (if confirmation {
                        "Toggle confirm password visibility"
                    } else {
                        "Toggle master password visibility"
                    })
                    .into(),
                )
                .on_click(cx.listener(move |this, _, window, cx| {
                    if this.job.is_some() || this.opened {
                        return;
                    }
                    let (state, visible) = if confirmation {
                        (&this.confirm, &mut this.confirm_visible)
                    } else {
                        (&this.master, &mut this.master_visible)
                    };
                    *visible = !*visible;
                    state.update(cx, |state, cx| state.set_masked(!*visible, window, cx));
                    cx.notify();
                })),
            ),
        )
    }

    fn messages(&self) -> impl IntoElement {
        let messages = div()
            .flex()
            .flex_col()
            .gap_2()
            .text_sm()
            .when(!self.status.is_empty(), |el| {
                el.child(div().text_color(rgb(MUTED)).child(self.status.clone()))
            })
            .when(!self.error.is_empty(), |el| {
                el.child(div().text_color(rgb(0xa13333)).child(self.error.clone()))
            })
            .when(!self.preference_notice.is_empty(), |el| {
                el.child(
                    div()
                        .text_color(rgb(0xa13333))
                        .child(self.preference_notice.clone()),
                )
            })
            .when(!self.sharing_notice.is_empty(), |el| {
                el.child(
                    div()
                        .text_color(rgb(0xa13333))
                        .child(self.sharing_notice.clone()),
                )
            })
            .when(!self.browser_notice.is_empty(), |el| {
                el.child(
                    div()
                        .text_color(rgb(0xa13333))
                        .text_sm()
                        .child(self.browser_notice.clone()),
                )
            })
            .when(!self.window_notice.is_empty(), |el| {
                el.child(
                    div()
                        .text_color(rgb(0xa13333))
                        .text_sm()
                        .child(self.window_notice.clone()),
                )
            });
        #[cfg(target_os = "windows")]
        let messages = messages.when(!self.capture.error.is_empty(), |el| {
            el.child(
                div()
                    .text_color(rgb(0xa13333))
                    .child(self.capture.error.clone()),
            )
        });
        messages
    }

    fn ssh_editable(&self) -> bool {
        if self.job.is_some() || !self.opened {
            return false;
        }
        let Some(editor) = &self.editor else {
            return false;
        };
        if editor.original.kind != Kind::Ssh {
            return false;
        }
        let Some(backend) = &self.backend else {
            return false;
        };
        if let Some(source) = &editor.clone_source {
            backend.can_clone(source)
        } else if self
            .data
            .items
            .iter()
            .any(|item| item.id == editor.original.id)
        {
            backend.can_edit(&editor.original.id) && backend.can_reveal(&editor.original.id)
        } else {
            true
        }
    }

    fn ssh_editor(&self, editor: &Editor, cx: &mut Context<Self>) -> impl IntoElement {
        let allowed = self.ssh_editable();
        let secret = Zeroizing::new(editor.fields[2].read(cx).value().to_string());
        let shown = allowed && editor.revealed_fields.contains("ssh-private");
        let metadata = if allowed {
            Some(agent::public_metadata(
                &secret,
                editor.fields[0].read(cx).value().as_ref(),
            ))
        } else {
            None
        };
        div()
            .flex()
            .flex_col()
            .gap_3()
            .child(div().text_lg().child("SSH key"))
            .child(detail(
                "PRIVATE KEY",
                if shown {
                    secret.to_string()
                } else {
                    "••••••••••••••••".into()
                },
            ))
            .child(
                action(
                    "edit-show-ssh-private",
                    if shown {
                        "Hide private key"
                    } else {
                        "Show private key"
                    },
                )
                .disabled(!allowed)
                .on_click(cx.listener(|this, _, _, cx| {
                    if this.ssh_editable()
                        && let Some(editor) = &mut this.editor
                        && !editor.revealed_fields.remove("ssh-private")
                    {
                        editor.revealed_fields.insert("ssh-private");
                    }
                    cx.notify();
                })),
            )
            .when_some(metadata, |el, metadata| match metadata {
                Ok(metadata) => el
                    .child(detail("PUBLIC KEY", metadata.public_key))
                    .child(detail("FINGERPRINT", metadata.fingerprint)),
                Err(error) => el.child(
                    div()
                        .text_color(rgb(0xa13333))
                        .child(format!("Key metadata unavailable: {error}")),
                ),
            })
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .gap_2()
                    .child(
                        action("import-ssh-key", "Import from clipboard")
                            .disabled(!allowed)
                            .on_click(cx.listener(|this, _, window, cx| {
                                if !this.ssh_editable() {
                                    return;
                                }
                                let result = (|| -> Result<Zeroizing<String>> {
                                    let value = Zeroizing::new(
                                        cx.read_from_clipboard()
                                            .and_then(|item| item.text())
                                            .context("Clipboard has no text")?,
                                    );
                                    anyhow::ensure!(value.len() <= 65536, "SSH key is too large");
                                    let text = value.trim();
                                    anyhow::ensure!(
                                        text.starts_with("-----BEGIN OPENSSH PRIVATE KEY-----"),
                                        "Import an unencrypted Ed25519 OpenSSH private key"
                                    );
                                    agent::public_blob(text)?;
                                    Ok(Zeroizing::new(format!("{text}\n")))
                                })();
                                match result {
                                    Ok(value) => {
                                        if let Some(editor) = &mut this.editor {
                                            editor.revealed_fields.remove("ssh-private");
                                            editor.fields[2].update(cx, |state, cx| {
                                                state.set_value(value.to_string(), window, cx)
                                            });
                                            this.error.clear();
                                            this.status = "SSH key imported into draft.".into();
                                        }
                                    }
                                    Err(error) => {
                                        this.error = format!("SSH key import failed: {error}")
                                    }
                                }
                                cx.notify();
                            })),
                    )
                    .child(
                        action("generate-ssh-key", "Generate Ed25519 key")
                            .disabled(!allowed)
                            .on_click(cx.listener(|this, _, window, cx| {
                                if this.ssh_editable()
                                    && let Some(editor) = &mut this.editor
                                {
                                    editor.revealed_fields.remove("ssh-private");
                                    editor.fields[2].update(cx, |state, cx| {
                                        state.set_value(agent::generate(), window, cx)
                                    });
                                    this.error.clear();
                                }
                                cx.notify();
                            })),
                    ),
            )
    }

    fn copy_ssh(&mut self, field: SshField, window: &mut Window, cx: &mut Context<Self>) {
        if self.job.is_some() {
            return;
        }
        let result = (|| -> Result<String> {
            let id = self
                .selected
                .as_deref()
                .context("Select an SSH key first")?;
            let backend = self.backend.as_ref().context("Unlock the vault first")?;
            match field {
                SshField::Private => {
                    anyhow::ensure!(backend.can_reveal(id), "Private key access is restricted");
                    let item = self
                        .data
                        .items
                        .iter()
                        .find(|item| item.id == id)
                        .context("Item no longer exists")?;
                    anyhow::ensure!(item.kind == Kind::Ssh, "This item is not an SSH key");
                    Ok(item.secret.clone())
                }
                SshField::Public => Ok(backend.ssh_public_metadata(id)?.public_key),
                SshField::Fingerprint => Ok(backend.ssh_public_metadata(id)?.fingerprint),
            }
        })();
        match result {
            Ok(value) => {
                self.copy_to_clipboard(Zeroizing::new(value), window, cx);
                self.status = "SSH field copied.".into();
            }
            Err(error) => self.error = error.to_string(),
        }
        cx.notify();
    }

    fn ssh_details(
        &self,
        item: &Item,
        can_reveal: bool,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let metadata = self
            .backend
            .as_ref()
            .context("Unlock the vault first")
            .and_then(|backend| backend.ssh_public_metadata(&item.id));
        div()
            .flex()
            .flex_col()
            .gap_3()
            .child(div().text_lg().child("SSH key"))
            .child(detail(
                "PRIVATE KEY",
                if self.revealed && can_reveal {
                    item.secret.clone()
                } else {
                    "••••••••••••••••".into()
                },
            ))
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .gap_2()
                    .child(
                        action(
                            "reveal-ssh-private",
                            if self.revealed {
                                "Hide private key"
                            } else {
                                "Show private key"
                            },
                        )
                        .disabled(!can_reveal)
                        .on_click(cx.listener(|this, _, _, cx| {
                            if this.job.is_none()
                                && this.selected.as_ref().is_some_and(|id| {
                                    this.backend
                                        .as_ref()
                                        .is_some_and(|backend| backend.can_reveal(id))
                                })
                            {
                                this.revealed = !this.revealed;
                            }
                            cx.notify();
                        })),
                    )
                    .child(
                        action("copy-ssh-private", "Copy private key")
                            .disabled(!can_reveal)
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.copy_ssh(SshField::Private, window, cx)
                            })),
                    ),
            )
            .child(match metadata {
                Ok(metadata) => div()
                    .flex()
                    .flex_col()
                    .gap_3()
                    .child(detail("PUBLIC KEY", metadata.public_key))
                    .child(
                        action("copy-ssh-public", "Copy public key").on_click(cx.listener(
                            |this, _, window, cx| this.copy_ssh(SshField::Public, window, cx),
                        )),
                    )
                    .child(detail("FINGERPRINT", metadata.fingerprint))
                    .child(action("copy-ssh-fingerprint", "Copy fingerprint").on_click(
                        cx.listener(|this, _, window, cx| {
                            this.copy_ssh(SshField::Fingerprint, window, cx)
                        }),
                    )),
                Err(error) => div().child(
                    div()
                        .text_color(rgb(0xa13333))
                        .child(format!("Key metadata unavailable: {error}")),
                ),
            })
    }

    fn editor_secret_allowed(&self, editor: &Editor, secret: EditorSecret) -> bool {
        if !self.opened || self.job.is_some() || secret.state(editor).is_none() {
            return false;
        }
        let source = editor
            .clone_source
            .as_deref()
            .unwrap_or(&editor.original.id);
        let existing = self.data.items.iter().any(|item| item.id == source);
        if editor.clone_source.is_some()
            && !self
                .backend
                .as_ref()
                .is_some_and(|backend| backend.can_clone(source))
        {
            return false;
        }
        !self.remote
            || !existing
            || (self
                .backend
                .as_ref()
                .is_some_and(|backend| backend.can_reveal(source))
                && (!matches!(secret, EditorSecret::Totp) || editor.original.totp.is_some()))
    }

    fn editor_secret_toggle(
        &self,
        editor: &Editor,
        secret: EditorSecret,
        label: &'static str,
        cx: &mut Context<Self>,
    ) -> Button {
        visibility_button(
            format!("edit-reveal-{}", secret.key()).into(),
            editor.revealed_fields.contains(secret.key()),
            !self.editor_secret_allowed(editor, secret),
            format!("Toggle {label} visibility").into(),
        )
        .on_click(cx.listener(move |this, _, window, cx| {
            let Some(editor) = &this.editor else {
                return;
            };
            if !this.editor_secret_allowed(editor, secret) {
                return;
            }
            let editor = this.editor.as_mut().expect("Editor checked above");
            let visible = editor.revealed_fields.insert(secret.key());
            if !visible {
                editor.revealed_fields.remove(secret.key());
            }
            if let Some(state) = secret.state(editor) {
                state.update(cx, |state, cx| state.set_masked(!visible, window, cx));
            }
            if visible {
                this.record_editor_field_reveal(secret.key());
            }
            cx.notify();
        }))
    }

    fn editor_secret_field(
        &self,
        editor: &Editor,
        secret: EditorSecret,
        label: &'static str,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let state = secret.state(editor).expect("Known editor secret");
        field_with_input(
            label,
            state,
            Input::new(state)
                .disabled(!self.editor_secret_allowed(editor, secret))
                .suffix(self.editor_secret_toggle(editor, secret, label, cx)),
        )
    }

    fn totp_editor(&self, editor: &Editor, cx: &mut Context<Self>) -> impl IntoElement {
        let source = editor
            .clone_source
            .as_deref()
            .unwrap_or(&editor.original.id);
        let existing = self.data.items.iter().any(|item| item.id == source);
        let unavailable = self.remote
            && existing
            && (editor.original.totp.is_none()
                || !self
                    .backend
                    .as_ref()
                    .is_some_and(|backend| backend.can_reveal(source)));
        div()
            .flex()
            .flex_col()
            .gap_2()
            .child(self.editor_secret_field(
                editor,
                EditorSecret::Totp,
                "Authenticator key (TOTP)",
                cx,
            ))
            .when(unavailable, |el| {
                el.child(div().text_xs().text_color(rgb(MUTED)).child(
                    "Sync to load older authenticator fields. Restricted keys stay unchanged.",
                ))
            })
    }

    fn save_editor(&mut self, cx: &mut Context<Self>) {
        if self.uri_match_confirmation.is_some() || self.job.is_some() {
            return;
        }
        let Some(editor) = &self.editor else {
            return;
        };
        if let Err(error) = editor.validate_dates(cx) {
            self.error = error.to_string();
            cx.notify();
            return;
        }
        let mut item = editor.item(cx);
        let source = editor.clone_source.clone();
        let destination = match editor
            .creation
            .as_ref()
            .map(CreationUi::destination)
            .transpose()
        {
            Ok(destination) => destination,
            Err(error) => {
                self.error = error.to_string();
                cx.notify();
                return;
            }
        };
        let folder = match editor.folder_choice(cx) {
            Ok(folder) => folder,
            Err(error) => {
                self.error = error.to_string();
                cx.notify();
                return;
            }
        };
        if let Some(details) = item.details.as_mut() {
            details.normalize(chrono::Local::now().year());
        }
        self.start_job(
            JobKind::Save,
            move |backend| match (source, destination) {
                (Some(source), Some(destination)) => {
                    backend.save_clone_with_destination(&source, item, folder, destination)
                }
                (Some(source), _) => backend.save_clone_with_folder(&source, item, folder),
                (None, Some(destination)) => {
                    backend.create_item_with_destination(item, folder, destination)
                }
                (None, None) => backend.save_item_with_folder(item, folder),
            },
            cx,
        );
    }

    fn editor(&self, editor: &Editor, cx: &mut Context<Self>) -> impl IntoElement {
        let busy = self.job.is_some();
        let hidden_secret = self.remote
            && self
                .data
                .items
                .iter()
                .any(|item| item.id == editor.original.id)
            && !self
                .backend
                .as_ref()
                .is_some_and(|backend| backend.can_reveal(&editor.original.id));
        div()
            .flex()
            .flex_col()
            .gap_4()
            .child(div().text_2xl().child(format!(
                    "{} / {}",
                    if editor.clone_source.is_some() {"Clone"} else if self
                        .data
                        .items
                        .iter()
                        .any(|item| item.id == editor.original.id)
                    {
                        "Edit"
                    } else {
                        "New"
                    },
                    editor.original.kind.label()
                )))
            .children(
                [
                    "Name",
                    "Username / label",
                    "Password / sensitive value",
                    "URL",
                    "Notes",
                ]
                .into_iter()
                .enumerate()
                .filter(|(index,_)|editor.original.kind!=Kind::Ssh || *index==0 || (*index==1&&!editor.original.username.is_empty()) || (*index==3&&!editor.original.uri.is_empty()))
                .filter(|(index,_)|editor.original.kind!=Kind::Note || *index==0 || match *index {1=>!editor.original.username.is_empty(),2=>!editor.original.secret.is_empty(),3=>!editor.original.uri.is_empty(),_=>false})
                .filter(|(index,_)|editor.details_fields.is_empty() || *index==0 || (*index==2 && !editor.original.secret.is_empty()) || (*index==3 && !editor.original.uri.is_empty()))
                .map(|(index, label)| {
                    if index==3 && editor.original.kind==Kind::Login { return self.login_uri_editor(editor,cx).into_any_element(); }
                    let label=if editor.original.kind==Kind::Note {match index {1=>"Legacy username / label",2=>"Legacy private value",3=>"Legacy URL",_=>label}} else if index==2 && editor.original.kind==Kind::Login {"Password"} else {label};
                    let control=if index==2 {
                        self.editor_secret_field(editor,EditorSecret::Password,label,cx).into_any_element()
                    } else {field(label,&editor.fields[index],busy).into_any_element()};
                    div().flex().flex_col().gap_4().child(control)
                    .when(editor.original.kind==Kind::Login && (index==1 || index==2), |el| {
                        let target=if index==1 {GeneratorTarget::Username} else {GeneratorTarget::Password};
                        el.child(action(if index==1 {"generate-login-username"} else {"generate-login-password"},if index==1 {"Generate username"} else {"Generate password"})
                            .disabled(!self.login_generator_allowed(target))
                            .on_click(cx.listener(move |this,_,window,cx| this.open_draft_generator(target,window,cx))))
                    })
                    .when(index==2 && editor.original.kind==Kind::Login, |el|el.child(self.totp_editor(editor,cx))).into_any_element()
                }),
            )
            .when(editor.original.kind==Kind::Ssh,|el|el.child(self.ssh_editor(editor,cx)))
            .children(editor.details_fields.iter().enumerate().map(|(index,input)| {
                let section=index==0 || editor.details_fields[index-1].field.section!=input.field.section;
                let heading=if input.field.section=="Card details" {
                    let brand=editor.details_fields.iter().find(|field|field.field.key=="brand").map(|field|field.value(cx)).unwrap_or_default();
                    if brand.is_empty() || brand=="Other" {"Card details".into()} else {format!("{brand} details")}
                } else {input.field.section.to_string()};
                div().flex().flex_col().gap_2()
                    .when(section,|el|el.child(div().text_lg().mt_3().child(heading)))
                    .when(!matches!(&input.control,StructuredControl::Date(_)),|el|el.child(div().text_xs().child(input.field.label).on_mouse_down(gpui::MouseButton::Left,{
                        let control=input.control.clone();
                        move |_,window,cx|match &control {
                            StructuredControl::Text(state)=>state.update(cx,|state,cx|state.focus(window,cx)),
                            StructuredControl::Choice(state)=>state.update(cx,|state,cx|state.focus(window,cx)),
                            StructuredControl::Date(date)=>date.month.update(cx,|state,cx|state.focus(window,cx)),
                        }
                    })))
                    .child(match &input.control {
                        StructuredControl::Text(state)=>{
                            Input::new(state).disabled(busy||hidden_secret)
                                .when(matches!(editor.original.kind,Kind::Passport|Kind::DriversLicense) && input.field.sensitive,|input|input.font_family("Consolas"))
                                .when(input.field.sensitive,|input_control|input_control
                                    .disabled(!self.editor_secret_allowed(editor,EditorSecret::Structured(input.field.key)))
                                    .suffix(self.editor_secret_toggle(editor,EditorSecret::Structured(input.field.key),input.field.label,cx)))
                                .into_any_element()
                        },
                        StructuredControl::Choice(state)=>Select::new(state).w_full().disabled(busy||hidden_secret).into_any_element(),
                        StructuredControl::Date(date)=>date.form(document_date::labels(input.field.key).expect("Date labels"),busy||hidden_secret,cx),
                    })
            }))
            .when_some(editor.creation.as_ref(), |el,creation| el.child(self.creation_fields(creation,cx)))
            .child(div().flex().flex_col().gap_2()
                .child(div().text_xs().child("Folder").on_mouse_down(gpui::MouseButton::Left, {
                    let folder=editor.folder.clone();
                    move |_,window,cx|folder.update(cx,|state,cx|state.focus(window,cx))
                }))
                .child(Select::new(&editor.folder).w_full().disabled(busy)))
            .when(!editor.details_fields.is_empty() || matches!(editor.original.kind,Kind::Note|Kind::Ssh),|el|el.child(field("Notes",&editor.fields[4],busy)))
            .child(self.custom_fields_editor(editor,cx))
            .when(hidden_secret,|el|el.child("The server hides this item's private value. Saving metadata preserves it unchanged."))
            .child(
                div()
                    .flex()
                    .gap_2()
                    .child(
                        primary_action("save", if editor.original.archived && !self.backend.as_ref().is_some_and(DesktopVault::has_archive_entitlement) {"Unarchive and save"} else {"Save item"})
                            .disabled(busy)
                            .on_click(cx.listener(|this, _, _, cx| this.save_editor(cx))),
                    )
                    .child(action("cancel-edit", "Cancel").on_click(cx.listener(
                        |this, _, _, cx| {
                            if this.job.is_some() {
                                return;
                            }
                            if this.editor.as_ref().is_some_and(|editor| editor.dirty(cx)) {
                                if let Some(editor) = &mut this.editor {
                                    editor.confirm_discard = true;
                                }
                            } else {
                                this.editor = None;
                                this.reconcile_selection();
                                this.error.clear();
                            }
                            cx.notify();
                        },
                    ))),
            )
            .when(editor.confirm_discard, |el| {
                el.child(
                    div()
                        .flex()
                        .flex_col()
                        .gap_2()
                        .child("Discard unsaved changes?")
                        .child(
                            div()
                                .flex()
                                .gap_2()
                                .child(action("discard", "Discard changes").on_click(cx.listener(
                                    |this, _, _, cx| {
                                        if this.job.is_none() {
                                            this.editor = None;
                                            this.reconcile_selection();
                                            this.error.clear();
                                        }
                                        cx.notify();
                                    },
                                )))
                                .child(action("keep-editing", "Keep editing").on_click(
                                    cx.listener(|this, _, _, cx| {
                                        if let Some(editor) = &mut this.editor {
                                            editor.confirm_discard = false;
                                        }
                                        cx.notify();
                                    }),
                                )),
                        ),
                )
            })
    }

    fn reprompt_target(&self) -> Option<&str> {
        if let Some(pending) = &self.pending_row_copy {
            return Some(&pending.id);
        }
        if let Some(id) = self.row_menu.proof_target() {
            return Some(id);
        }
        self.editor
            .as_ref()
            .map(|editor| {
                editor
                    .clone_source
                    .as_deref()
                    .unwrap_or(&editor.original.id)
            })
            .or(self.selected.as_deref())
    }

    fn needs_reprompt(&self) -> bool {
        self.opened
            && self.reprompt_target().is_some_and(|id| {
                self.backend.as_ref().is_some_and(|backend| {
                    backend.item_access(id) == server::ItemAccess::PasswordRequired
                })
            })
    }

    fn reset_reprompt_input(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.reprompt_visible = false;
        self.reprompt = input(window, cx, "Master password", true);
        self._reprompt_subscription =
            Some(
                cx.subscribe_in(&self.reprompt, window, |this, state, event, window, cx| {
                    if matches!(event, InputEvent::PressEnter { .. })
                        && this.reprompt_dialog_body.is_some()
                        && state.read(cx).focus_handle(cx).is_focused(window)
                    {
                        this.verify_item(window, cx);
                    }
                }),
            );
    }

    fn close_reprompt(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.reprompt_dialog_body.take().is_some() {
            self.reset_reprompt_input(window, cx);
            window.close_dialog(cx);
        }
    }

    fn cancel_reprompt(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.invalidate_row_copy();
        window.blur();
        self.reset_reprompt_input(window, cx);
        if let Some(job) = &mut self.job
            && matches!(job.kind, JobKind::VerifyItem)
        {
            job.cancel_verification = true;
        }
        self.error.clear();
        self.status.clear();
        if let Some(editor) = &mut self.editor
            && editor.dirty(cx)
        {
            editor.confirm_discard = true;
            self.reprompt_focus.focus(window);
        } else {
            self.editor = None;
            self.select_item(None);
            self.close_reprompt(window, cx);
        }
        self.notify_folder_dialog(cx);
        cx.notify();
    }

    fn queue_reprompt(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let reprompt_target = self.reprompt_target().map(str::to_owned);
        if self.reprompt_for != reprompt_target {
            self.reset_reprompt_input(window, cx);
            self.reprompt_for = reprompt_target;
        }
        if !self.needs_reprompt()
            || self.row_menu.attachments.is_some()
            || self.row_menu.premium
            || self.job.is_some()
            || self.reprompt_dialog_body.is_some()
            || self.settings_dialog_body.is_some()
            || self.login_approval_body.is_some()
            || self.item_batch.is_some()
            || self.folder_dialog.is_some()
            || self.generator_draft.is_some()
            || self.uri_match_confirmation.is_some()
            || self.ssh_dialog_open
            || self.delete_confirmation.is_some()
            || self.archive_confirmation.is_some()
        {
            return;
        }
        self.error.clear();
        self.status.clear();
        let owner = cx.entity().downgrade();
        let body = cx.new(|_| RepromptDialogBody {
            owner: owner.clone(),
        });
        self.reprompt_dialog_body = Some(body.clone());
        window.defer(cx, move |window, cx| {
            if let Err(error) = owner.update(cx, |this, cx| {
                if this.reprompt_dialog_body.is_none() {
                    return;
                }
                if !this.needs_reprompt() {
                    this.reprompt_dialog_body = None;
                    return;
                }
                window.open_dialog(cx, move |dialog, _, _| {
                    dialog
                        .title("Master password confirmation")
                        .w(px(520.))
                        .keyboard(false)
                        .close_button(false)
                        .overlay_closable(false)
                        .child(body.clone())
                        .footer(|_, _, _, _| Vec::<gpui::AnyElement>::new())
                });
                this.reprompt
                    .update(cx, |state, cx| state.focus(window, cx));
                cx.notify();
            }) {
                eprintln!("Password confirmation view closed: {error}");
            }
        });
    }

    fn reprompt_form(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let busy = self.job.is_some();
        div()
            .key_context("HarborReprompt")
            .track_focus(&self.reprompt_focus)
            .on_action(cx.listener(|this, _: &CancelReprompt, window, cx| {
                this.cancel_reprompt(window, cx);
                cx.stop_propagation();
            }))
            .flex()
            .flex_col()
            .gap_4()
            .child("This action is protected. To continue, please re-enter your master password to verify your identity.")
            .child(field_with_input(
                "Master password",
                &self.reprompt,
                Input::new(&self.reprompt).disabled(busy).suffix(
                    visibility_button(
                        "toggle-reprompt-password".into(),
                        self.reprompt_visible,
                        busy,
                        "Toggle master password visibility".into(),
                    )
                    .on_click(cx.listener(|this, _, window, cx| {
                        if this.job.is_none()
                            && this.reprompt_dialog_body.is_some()
                            && this.needs_reprompt()
                        {
                            this.reprompt_visible = !this.reprompt_visible;
                            this.reprompt.update(cx, |state, cx| {
                                state.set_masked(!this.reprompt_visible, window, cx)
                            });
                            this.notify_folder_dialog(cx);
                            cx.notify();
                        }
                    })),
                ),
            ))
            .when(!self.error.is_empty(), |el| {
                el.child(
                    div()
                        .text_sm()
                        .text_color(rgb(0xa13333))
                        .child(self.error.clone()),
                )
            })
            .when(busy, |el| el.child("Working…"))
            .child(
                div()
                    .flex()
                    .justify_end()
                    .gap_2()
                    .child(
                        primary_action("verify-item", "OK")
                            .disabled(busy)
                            .on_click(
                                cx.listener(|this, _, window, cx| this.verify_item(window, cx)),
                            ),
                    )
                    .child(action("cancel-reprompt", "Cancel").on_click(cx.listener(
                        |this, _, window, cx| {
                            this.cancel_reprompt(window, cx);
                        },
                    ))),
            )
            .when(
                self.editor
                    .as_ref()
                    .is_some_and(|editor| editor.confirm_discard),
                |el| {
                    el.child("Discard the unsaved draft? It stays hidden until you verify again.")
                        .child(action("discard-protected", "Discard changes").on_click(
                            cx.listener(|this, _, window, cx| {
                                this.editor = None;
                                this.select_item(None);
                                this.close_reprompt(window, cx);
                                cx.notify();
                            }),
                        ))
                        .child(action("keep-protected", "Keep draft").on_click(cx.listener(
                            |this, _, _, cx| {
                                if let Some(editor) = &mut this.editor {
                                    editor.confirm_discard = false;
                                }
                                this.notify_folder_dialog(cx);
                                cx.notify();
                            },
                        )))
                },
            )
    }

    fn custom_field_details(&self, item: &Item, cx: &mut Context<Self>) -> impl IntoElement {
        use harbor_vault::custom_fields::FieldType;
        let mut content = div().flex().flex_col().gap_3().min_w_0();
        let Some(backend) = &self.backend else {
            return content;
        };
        let fields = match backend.custom_fields(&item.id) {
            Ok(fields) => fields,
            Err(error) => return content.child(format!("Custom fields: {error:#}")),
        };
        if !fields.is_empty() {
            content = content.child(div().text_lg().mt_3().child("Custom fields"));
        }
        for (index, field) in fields.iter().enumerate() {
            if field.kind == FieldType::Unsupported {
                content =
                    content.child("Unsupported custom field retained in the encrypted record.");
                continue;
            }
            let hidden = field.kind == FieldType::Hidden;
            let revealed = self.revealed_custom_fields.contains(&index);
            let can_count = hidden && revealed && field.can_copy() && backend.can_reveal(&item.id);
            let counted = self.counted_custom_fields.contains(&index);
            let label = if field.kind == FieldType::Linked {
                format!("Linked: {}", field.name)
            } else {
                field.name.clone()
            };
            let value = match field.kind {
                FieldType::Linked => field.linked_label(item.kind).to_owned(),
                FieldType::Hidden if !revealed => {
                    if field.value.as_ref().is_some_and(|value| value.is_empty()) {
                        String::new()
                    } else {
                        "••••••••".into()
                    }
                }
                _ => field.value.clone().unwrap_or_default(),
            };
            let reveal_id = item.id.clone();
            let copy_id = item.id.clone();
            let count_id = item.id.clone();
            let mut card = div()
                .flex()
                .flex_col()
                .gap_2()
                .min_w_0()
                .rounded_lg()
                .border_1()
                .border_color(rgb(LINE))
                .p_3();
            if field.kind == FieldType::Boolean {
                card = card.child(
                    Checkbox::new(SharedString::from(format!("custom-check-{index}")))
                        .label(label)
                        .checked(field.checked())
                        .disabled(true),
                );
            } else {
                card = card.child(div().text_xs().text_color(rgb(MUTED)).child(label));
                card = card.child(
                    div()
                        .flex()
                        .flex_col()
                        .min_w_0()
                        .overflow_hidden()
                        .when(hidden, |el| el.font_family("Consolas"))
                        .children(
                            value
                                .split('\n')
                                .map(|line| div().min_h(px(20.)).child(line.to_owned())),
                        ),
                );
            }
            card =
                card.child(
                    div()
                        .flex()
                        .flex_wrap()
                        .gap_2()
                        .when(can_count, |el| {
                            el.child(
                                action(
                                    SharedString::from(format!("custom-count-{index}")),
                                    if counted {
                                        "Hide character count"
                                    } else {
                                        "Show character count"
                                    },
                                )
                                .h(px(32.))
                                .on_click(cx.listener(
                                    move |this, _, _, cx| {
                                        if this.job.is_some()
                                            || this.selected.as_deref() != Some(count_id.as_str())
                                            || !this.revealed_custom_fields.contains(&index)
                                            || !this.backend.as_ref().is_some_and(|backend| {
                                                backend.can_reveal(&count_id)
                                            })
                                        {
                                            return;
                                        }
                                        if !this.counted_custom_fields.remove(&index) {
                                            this.counted_custom_fields.insert(index);
                                        }
                                        cx.notify();
                                    },
                                )),
                            )
                        })
                        .when(hidden && field.can_copy(), |el| {
                            el.child(
                                action(
                                    SharedString::from(format!("custom-reveal-{index}")),
                                    if revealed { "Hide" } else { "Show" },
                                )
                                .h(px(32.))
                                .on_click(cx.listener(
                                    move |this, _, _, cx| {
                                        if this.job.is_none()
                                            && this.selected.as_deref() == Some(reveal_id.as_str())
                                            && this.backend.as_ref().is_some_and(|backend| {
                                                backend.can_reveal(&reveal_id)
                                            })
                                            && !this.revealed_custom_fields.remove(&index)
                                        {
                                            this.revealed_custom_fields.insert(index);
                                            this.record_selected_event(Some(
                                                server::CipherEventKind::HiddenFieldRevealed,
                                            ));
                                        }
                                        cx.notify();
                                    },
                                )),
                            )
                        })
                        .when(field.can_copy(), |el| {
                            el.child(
                                action(SharedString::from(format!("custom-copy-{index}")), "Copy")
                                    .h(px(32.))
                                    .on_click(cx.listener(move |this, _, window, cx| {
                                        if this.job.is_some()
                                            || this.selected.as_deref() != Some(copy_id.as_str())
                                        {
                                            return;
                                        }
                                        let result = this
                                            .backend
                                            .as_ref()
                                            .context("Unlock the vault first")
                                            .and_then(|backend| backend.custom_fields(&copy_id))
                                            .and_then(|fields| {
                                                let field = fields
                                                    .get(index)
                                                    .context("Custom field no longer exists")?;
                                                anyhow::ensure!(
                                                    field.can_copy(),
                                                    "This custom field cannot be copied"
                                                );
                                                Ok((
                                                    Zeroizing::new(
                                                        field.value.clone().unwrap_or_default(),
                                                    ),
                                                    field.kind == FieldType::Hidden,
                                                ))
                                            });
                                        match result {
                                            Ok((value, hidden)) => {
                                                this.copy_to_clipboard(value, window, cx);
                                                this.status = "Custom field copied.".into();
                                                if hidden {
                                                    this.record_selected_event(Some(
                                                        server::CipherEventKind::HiddenFieldCopied,
                                                    ));
                                                }
                                            }
                                            Err(error) => this.error = format!("{error:#}"),
                                        }
                                        cx.notify();
                                    })),
                            )
                        }),
                );
            if can_count && counted {
                card = card.child(
                    div().flex().flex_wrap().min_w_0().children(
                        field
                            .value
                            .as_deref()
                            .unwrap_or_default()
                            .chars()
                            .enumerate()
                            .map(|(offset, ch)| {
                                use harbor_vault::password_display::{Tone, tone};
                                let color = match tone(ch) {
                                    Tone::Main => 0x1b2029,
                                    Tone::Number => design::BRAND,
                                    Tone::Special => 0xcb263a,
                                };
                                div()
                                    .flex()
                                    .flex_col()
                                    .items_center()
                                    .w(px(28.))
                                    .flex_shrink_0()
                                    .py_1()
                                    .bg(rgb(if offset % 2 == 0 { 0xe6e9ef } else { 0xffffff }))
                                    .font_family("Consolas")
                                    .child(
                                        div()
                                            .h(px(20.))
                                            .text_color(rgb(color))
                                            .child(ch.to_string()),
                                    )
                                    .child(
                                        div()
                                            .text_xs()
                                            .text_color(rgb(0x1b2029))
                                            .child((offset + 1).to_string()),
                                    )
                            }),
                    ),
                );
            }
            content = content.child(card);
        }
        content
    }

    fn structured_details(&self, details: &Details, cx: &mut Context<Self>) -> impl IntoElement {
        let mut content = div().flex().flex_col().gap_3();
        let mut section = "";
        if details.kind() == Kind::Card {
            section = "Card details";
            content = content.child(div().text_lg().mt_3().child(details.section_title(section)));
        }
        let current_year = chrono::Local::now().year();
        for field in details.view_fields() {
            let raw = Zeroizing::new(
                details
                    .copy_value(field.key, current_year)
                    .expect("Known view field"),
            );
            if raw.is_empty() {
                continue;
            }
            let value = Zeroizing::new(
                details
                    .display_value(field.key, current_year)
                    .expect("Known view field"),
            );
            if value.is_empty() {
                continue;
            }
            if section != field.section {
                section = field.section;
                content =
                    content.child(div().text_lg().mt_3().child(details.section_title(section)));
            }
            let key = field.key;
            let hidden = field.sensitive && !self.revealed_fields.contains(key);
            content = content.child(
                div()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .rounded_lg()
                    .border_1()
                    .border_color(rgb(LINE))
                    .p_3()
                    .child(div().text_xs().text_color(rgb(MUTED)).child(field.label))
                    .child(
                        div()
                            .flex()
                            .gap_2()
                            .items_center()
                            .child(
                                div().flex_1().min_w_0().flex().flex_col().children(
                                    if hidden {
                                        vec!["•".repeat(value.chars().count())]
                                    } else {
                                        value.split('\n').map(str::to_owned).collect::<Vec<_>>()
                                    }
                                    .into_iter()
                                    .map(|line| div().min_h(px(20.)).child(line)),
                                ),
                            )
                            .when(field.sensitive, |el| {
                                el.child(
                                    action(
                                        SharedString::from(format!("reveal-{key}")),
                                        if hidden { "Show" } else { "Hide" },
                                    )
                                    .h(px(32.))
                                    .on_click(cx.listener(
                                        move |this, _, _, cx| {
                                            if this.job.is_none()
                                                && this.selected.as_ref().is_some_and(|id| {
                                                    this.backend.as_ref().is_some_and(|backend| {
                                                        backend.can_reveal(id)
                                                    })
                                                })
                                                && !this.revealed_fields.remove(key)
                                            {
                                                this.revealed_fields.insert(key);
                                                this.record_field_reveal(key);
                                            }
                                            cx.notify();
                                        },
                                    )),
                                )
                            })
                            .when(details.can_copy(key), |el| {
                                el.child(
                                    action(SharedString::from(format!("copy-{key}")), "Copy")
                                        .h(px(32.))
                                        .on_click(cx.listener(move |this, _, window, cx| {
                                            if this.job.is_some()
                                                || !this.selected.as_ref().is_some_and(|id| {
                                                    this.backend.as_ref().is_some_and(|backend| {
                                                        backend.can_reveal(id)
                                                    })
                                                })
                                            {
                                                return;
                                            }
                                            if let Some(value) = this
                                                .selected
                                                .as_ref()
                                                .and_then(|id| {
                                                    this.data
                                                        .items
                                                        .iter()
                                                        .find(|item| &item.id == id)
                                                })
                                                .and_then(|item| item.details.as_ref())
                                                .and_then(|details| {
                                                    details.copy_value(
                                                        key,
                                                        chrono::Local::now().year(),
                                                    )
                                                })
                                            {
                                                this.copy_to_clipboard(
                                                    Zeroizing::new(value.to_string()),
                                                    window,
                                                    cx,
                                                );
                                                this.status = "Field copied.".into();
                                                this.record_field_copy(key);
                                            }
                                            cx.notify();
                                        })),
                                )
                            }),
                    ),
            );
        }
        content
    }

    fn confirm_archive(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.job.is_some()
            || self.editor.is_some()
            || self.ssh_dialog_open
            || self.delete_confirmation.is_some()
            || self.archive_confirmation.is_some()
        {
            return;
        }
        let Some(id) = self.selected.clone() else {
            return;
        };
        let Some(item) = self
            .data
            .items
            .iter()
            .find(|item| item.id == id && !item.archived && !item.trash)
        else {
            return;
        };
        if !self
            .backend
            .as_ref()
            .is_some_and(|backend| backend.can_change_archive(&id))
        {
            return;
        }
        let name = item.name.clone();
        self.archive_confirmation = Some(id.clone());
        let weak = cx.entity().downgrade();
        window.open_dialog(cx,move |dialog,_,_| {
            let accept=weak.clone();let cancel=weak.clone();let id=id.clone();
            dialog.title("Archive item?").confirm().w(px(520.))
                .button_props(DialogButtonProps::default().ok_text("Archive").cancel_text("Cancel"))
                .child(div().flex().flex_col().gap_3().child(name.clone())
                    .child("This item will be hidden from active lists. Find it in Archive to unarchive it."))
                .on_ok(move |_,_,cx| {
                    if let Err(error)=accept.update(cx,|this,cx| {
                        if this.archive_confirmation.as_deref()!=Some(id.as_str()) {return;}
                        this.archive_confirmation=None;
                        if this.job.is_some() || this.selected.as_deref()!=Some(id.as_str())
                            || !this.data.items.iter().any(|item| item.id==id && !item.archived && !item.trash)
                            || !this.backend.as_ref().is_some_and(|backend|backend.can_change_archive(&id)) {
                            this.error="The item or its archive availability changed. Open it again.".into();cx.notify();return;
                        }
                        this.clear_clipboard(cx);
                        let id=id.clone();
                        this.start_job(JobKind::Archive,move |backend|backend.set_archived(&id,true),cx);
                    }) {eprintln!("Archive confirmation view closed: {error}");}
                    true
                })
                .on_cancel(move |_,_,cx| {
                    if let Err(error)=cancel.update(cx,|this,cx|{this.archive_confirmation=None;cx.notify();}) {eprintln!("Archive confirmation view closed: {error}");}
                    true
                })
        });
        cx.notify();
    }

    fn confirm_delete(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.job.is_some() || self.editor.is_some() || self.ssh_dialog_open {
            return;
        }
        let Some(id) = self.selected.clone() else {
            return;
        };
        if !self
            .backend
            .as_ref()
            .is_some_and(|backend| backend.can_delete_permanently(&id))
        {
            self.error =
                "Only a trashed item with delete permission can be permanently deleted.".into();
            cx.notify();
            return;
        }
        let Some(item) = self.data.items.iter().find(|item| item.id == id) else {
            return;
        };
        let name = item.name.clone();
        self.open_delete_confirmation(DeleteTarget::Item(id), name, false, window, cx);
    }

    fn confirm_empty_trash(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.job.is_some() || self.editor.is_some() || self.ssh_dialog_open {
            return;
        }
        let Some(backend) = &self.backend else { return };
        match backend.trash_ids() {
            Ok(ids) if !ids.is_empty() => {
                let name = format!(
                    "Permanently delete all {} items currently loaded in this personal Trash, including items hidden by search. This cannot be undone.",
                    ids.len()
                );
                let requires_password = backend.trash_requires_password();
                self.open_delete_confirmation(
                    DeleteTarget::Trash(ids),
                    name,
                    requires_password,
                    window,
                    cx,
                );
            }
            Ok(_) => {
                self.error = "Trash is empty.".into();
                cx.notify();
            }
            Err(error) => {
                self.error = error.to_string();
                cx.notify();
            }
        }
    }

    fn open_delete_confirmation(
        &mut self,
        target: DeleteTarget,
        name: String,
        requires_password: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.delete_confirmation = Some(target.clone());
        let password = input(window, cx, "Master password", true);
        let bulk = matches!(target, DeleteTarget::Trash(_));
        let attachment = matches!(target, DeleteTarget::Attachment { .. });
        let weak = cx.entity().downgrade();
        window.open_dialog(cx, move |dialog, _, _| {
            let accept = weak.clone();
            let cancel = weak.clone();
            let target = target.clone();
            let target_cancel = target.clone();
            let password_accept = password.clone();
            let password_cancel = password.clone();
            dialog.title(if bulk {"Empty personal Trash?"} else if attachment {"Delete attachment?"} else {"Permanently delete item?"}).confirm().w(px(520.))
                .button_props(DialogButtonProps::default().ok_text(if bulk {"Empty trash"} else if attachment {"Delete attachment"} else {"Delete permanently"}).cancel_text("Cancel"))
                .child(div().flex().flex_col().gap_3()
                    .child(name.clone())
                    .when(!bulk && !attachment, |el| el.child("This item will be permanently deleted. You cannot restore it from Trash."))
                    .when(attachment, |el| el.child("This attachment will be permanently deleted. This action cannot be undone."))
                    .when(requires_password, |el| el.child("Enter your master password to delete protected items.").child(field("Master password", &password, false))))
                .on_ok(move |_, window, cx| {
                    if let Err(error) = accept.update(cx, |this, cx| {
                        let secret = Zeroizing::new(password_accept.read(cx).value().to_string());
                        password_accept.update(cx, |state,cx|state.set_value("",window,cx));
                        this.accept_delete_target(&target, secret, cx);
                    }) {eprintln!("Delete confirmation view closed: {error}");}
                    true
                })
                .on_cancel(move |_, window, cx| {
                    if let Err(error) = cancel.update(cx, |this, cx| {password_cancel.update(cx,|state,cx|state.set_value("",window,cx));if this.delete_confirmation.as_ref()==Some(&target_cancel){this.delete_confirmation=None;}cx.notify();}) {
                        eprintln!("Delete confirmation view closed: {error}");
                    }
                    true
                })
        });
        cx.notify();
    }

    fn accept_delete_target(
        &mut self,
        target: &DeleteTarget,
        secret: Zeroizing<String>,
        cx: &mut Context<Self>,
    ) {
        if self.delete_confirmation.as_ref() != Some(target) {
            return;
        }
        self.delete_confirmation = None;
        let valid = self.backend.as_ref().is_some_and(|backend| match target {
            DeleteTarget::Item(id) => {
                self.selected.as_deref() == Some(id.as_str()) && backend.can_delete_permanently(id)
            }
            DeleteTarget::Trash(ids) => backend.trash_ids().is_ok_and(|current| current == *ids),
            DeleteTarget::Attachment {
                account,
                item_id,
                attachment_id,
                generation,
            } => {
                self.attachment_target() == Some(item_id.as_str())
                    && self.attachment_picker.generation == *generation
                    && backend
                        .active_account()
                        .is_ok_and(|active| active == *account)
                    && backend.can_delete_attachment(item_id, attachment_id)
            }
        });
        if self.job.is_some() || !valid {
            self.error =
                "The item or its delete permission changed. Open it again before deleting.".into();
            cx.notify();
            return;
        }
        self.clear_clipboard(cx);
        match target.clone() {
            DeleteTarget::Item(id) => {
                self.start_job(JobKind::Delete, move |backend| backend.delete_item(&id), cx)
            }
            DeleteTarget::Trash(ids) => self.start_job(
                JobKind::EmptyTrash,
                move |backend| backend.empty_trash(&ids, &secret),
                cx,
            ),
            DeleteTarget::Attachment {
                item_id,
                attachment_id,
                ..
            } => {
                let control = std::sync::Arc::new(vault_transfer::TransferControl::default());
                let worker = control.clone();
                self.start_job_result(
                    JobKind::DeleteAttachment,
                    Some(control),
                    move |backend| {
                        backend
                            .delete_attachment(&item_id, &attachment_id, &worker)
                            .map(|()| None)
                    },
                    cx,
                );
            }
        }
    }

    fn totp_details(&self, item: &Item, cx: &mut Context<Self>) -> impl IntoElement {
        let code = (|| -> Result<harbor_vault::totp::Code> {
            let second = u64::try_from(chrono::Utc::now().timestamp())
                .context("System time is before the Unix epoch")?;
            self.backend
                .as_ref()
                .context("Vault is locked")?
                .verification_code(&item.id, second)
        })();
        let mut content = div().flex().flex_col().gap_2().child(
            div()
                .text_xs()
                .text_color(rgb(MUTED))
                .child("VERIFICATION CODE (TOTP)"),
        );
        match code {
            Ok(code) => {
                content = content
                    .child(div().text_2xl().child(code.formatted()))
                    .child(
                        div()
                            .text_xs()
                            .text_color(rgb(if code.remaining <= 7 { 0xa13333 } else { MUTED }))
                            .child(format!("{} seconds remaining", code.remaining)),
                    )
                    .child(action("copy-totp", "Copy code").on_click(cx.listener(
                        |this, _, window, cx| {
                            if this.job.is_some() {
                                return;
                            }
                            let result = (|| -> Result<_> {
                                let second = u64::try_from(chrono::Utc::now().timestamp())
                                    .context("System time is before the Unix epoch")?;
                                let id = this.selected.as_deref().context("Select a Login item")?;
                                this.backend
                                    .as_ref()
                                    .context("Vault is locked")?
                                    .verification_code(id, second)
                            })();
                            match result {
                                Ok(code) => {
                                    this.copy_to_clipboard(code.value, window, cx);
                                    this.status = "Verification code copied.".into();
                                }
                                Err(error) => this.error = error.to_string(),
                            }
                            cx.notify();
                        },
                    )));
            }
            Err(error) => {
                content = content.child(div().text_2xl().child("*** ***")).child(
                    div()
                        .text_sm()
                        .text_color(rgb(MUTED))
                        .child(error.to_string()),
                );
            }
        }
        content
    }

    fn details(&self, cx: &mut Context<Self>) -> impl IntoElement {
        if self
            .job
            .as_ref()
            .is_some_and(|job| matches!(job.kind, JobKind::UploadAttachment))
        {
            return self.attachment_upload_form(self.selected.as_deref().unwrap_or_default(), cx);
        }
        if self.job.is_some() {
            return div()
                .flex()
                .flex_col()
                .gap_4()
                .child("Working…")
                .when(
                    self.job
                        .as_ref()
                        .is_some_and(|job| matches!(job.kind, JobKind::VerifyItem)),
                    |el| {
                        el.child(
                            action("cancel-verification", "Cancel verification").on_click(
                                cx.listener(|this, _, _, cx| {
                                    if let Some(job) = &mut this.job {
                                        job.cancel_verification = true;
                                    }
                                    if let Some(backend) = &mut this.backend {
                                        backend.select_item(None);
                                        this.data = backend.contents();
                                    }
                                    if this.editor.is_none() {
                                        this.select_item(None);
                                    }
                                    cx.notify();
                                }),
                            ),
                        )
                    },
                )
                .into_any_element();
        }
        if let Some(editor) = &self.editor {
            let source_id = editor
                .clone_source
                .as_deref()
                .unwrap_or(&editor.original.id);
            if editor.clone_source.is_some()
                || self.data.items.iter().any(|item| item.id == source_id)
            {
                match self.backend.as_ref().map(|backend|backend.item_access(source_id)) {
                    Some(harbor_vault::server::ItemAccess::PasswordRequired)=>return div().child("Master password confirmation is required.").into_any_element(),
                    Some(harbor_vault::server::ItemAccess::Allowed) if editor.clone_source.is_none() || self.backend.as_ref().is_some_and(|backend|backend.can_clone(source_id))=>{},
                    _=>return div().flex().flex_col().gap_4().child("This item's verification policy is unsupported. The draft remains hidden.")
                        .child(action("discard-unsupported","Discard draft").on_click(cx.listener(|this,_,_,cx|{this.editor=None;this.select_item(None);cx.notify();}))).into_any_element(),
                }
            }
            return self.editor(editor, cx).into_any_element();
        }
        let Some(item) = self
            .selected
            .as_ref()
            .and_then(|id| self.data.items.iter().find(|item| &item.id == id))
        else {
            return div()
                .text_color(rgb(MUTED))
                .child(if self.data.items.is_empty() {
                    "Your vault is empty. Add your first item."
                } else {
                    "No items match this view."
                })
                .into_any_element();
        };
        let access = self
            .backend
            .as_ref()
            .map(|backend| backend.item_access(&item.id));
        if item.decryption_failure {
            return div()
                .child("This item could not be decrypted. Sync your vault to try again.")
                .into_any_element();
        }
        match access {
            Some(harbor_vault::server::ItemAccess::PasswordRequired) => {
                return div()
                    .child("Master password confirmation is required.")
                    .into_any_element();
            }
            Some(harbor_vault::server::ItemAccess::Allowed) => {}
            _ => {
                return div()
                    .child("This item is missing or has an unsupported verification policy.")
                    .into_any_element();
            }
        }
        let can_reveal = self
            .backend
            .as_ref()
            .is_some_and(|backend| backend.can_reveal(&item.id));
        let can_edit = self
            .backend
            .as_ref()
            .is_some_and(|backend| backend.can_edit(&item.id));
        let can_favorite = self
            .backend
            .as_ref()
            .is_some_and(|backend| backend.can_toggle_favorite(&item.id));
        let id = item.id.clone();
        let favorite = item.favorite;
        let trash = item.trash;
        div()
            .flex()
            .flex_col()
            .gap_5()
            .child(
                div()
                    .text_xs()
                    .text_color(rgb(MUTED))
                    .child(item.kind.label()),
            )
            .child(div().text_3xl().child(item.name.clone()))
            .when(item.archived, |el| el.child(div().text_sm().text_color(rgb(MUTED)).child("Archived")))
            .when(item.archived && self.remote && !self.backend.as_ref().is_some_and(DesktopVault::has_archive_entitlement), |el| {
                el.child("Archiving is no longer included in this account. You can unarchive this item; saving edits will also unarchive it.")
            })
            .when(
                matches!(item.kind, Kind::Card | Kind::Identity)
                    && item.details.is_none()
                    && can_reveal,
                |el| {
                    el.child("Legacy private value. This item keeps the earlier free-text format.")
                },
            )
            .when(item.kind == Kind::Ssh, |el| {
                el.child(self.ssh_details(item, can_reveal, cx))
            })
            .when(
                item.kind != Kind::Ssh
                    && (item.details.is_none() || !item.secret.is_empty())
                    && (item.kind != Kind::Note
                        || !item.username.is_empty()
                        || !item.secret.is_empty()),
                |el| {
                    el.when(match item.kind {Kind::Login|Kind::Note=>!item.username.is_empty(),_=>true}, |el| {
                        el.child(div().flex().items_center().gap_2()
                            .child(div().flex_1().min_w_0().child(detail(
                                match item.kind {Kind::Login=>"USERNAME",Kind::Note=>"LEGACY USERNAME / LABEL",_=>"USERNAME / LABEL"},
                                item.username.clone(),
                            )))
                            .when(item.kind==Kind::Login,|el|{
                                let copy_id=item.id.clone();
                                el.child(action("copy-username","Copy username")
                                    .disabled(self.job.is_some())
                                    .on_click(cx.listener(move|this,_,window,cx|this.copy_username(&copy_id,window,cx))))
                            }))
                    })
                    .when(
                        item.kind != Kind::Note || !item.secret.is_empty(),
                        |el| {
                            el.child(detail(
                                if item.kind == Kind::Note {
                                    "LEGACY PRIVATE VALUE"
                                } else {
                                    "SENSITIVE VALUE"
                                },
                                if self.revealed {
                                    item.secret.clone()
                                } else {
                                    "••••••••••••••••".into()
                                },
                            ))
                            .child(
                                div()
                                    .flex()
                                    .gap_2()
                                    .child(
                                        action(
                                            "reveal",
                                            if self.revealed {
                                                "Hide value"
                                            } else {
                                                "Reveal value"
                                            },
                                        )
                                        .disabled(!can_reveal)
                                        .when(!can_reveal, |el| el.opacity(0.45))
                                        .on_click(
                                            cx.listener(|this, _, _, cx| {
                                                if this.job.is_none()
                                                    && this.selected.as_ref().is_some_and(|id| {
                                                        this.backend.as_ref().is_some_and(
                                                            |backend| backend.can_reveal(id),
                                                        )
                                                    })
                                                {
                                                    this.revealed = !this.revealed;
                                                    if this.revealed {
                                                        this.record_field_reveal("password");
                                                    }
                                                }
                                                cx.notify();
                                            }),
                                        ),
                                    )
                                    .child(
                                        action("copy", "Copy value")
                                            .disabled(!can_reveal)
                                            .when(!can_reveal, |el| el.opacity(0.45))
                                            .on_click(cx.listener(|this, _, window, cx| {
                                                if this.job.is_some()
                                                    || !this.selected.as_ref().is_some_and(|id| {
                                                        this.backend.as_ref().is_some_and(
                                                            |backend| backend.can_reveal(id),
                                                        )
                                                    })
                                                {
                                                    return;
                                                }
                                                if let Some(item) =
                                                    this.selected.as_ref().and_then(|id| {
                                                        this.data
                                                            .items
                                                            .iter()
                                                            .find(|item| &item.id == id)
                                                    })
                                                {
                                                    this.copy_to_clipboard(Zeroizing::new(item.secret.clone()), window, cx);
                                                    this.status =
                                                        "Value copied to clipboard.".into();
                                                    this.record_field_copy("password");
                                                }
                                                cx.notify();
                                            })),
                                    ),
                            )
                        },
                    )
                },
            )
            .when(!can_reveal, |el| {
                el.child("Password access is restricted by the server.")
            })
            .when(
                item.kind == Kind::Login && item.totp.as_ref().is_some_and(|seed| !seed.is_empty()),
                |el| el.child(self.totp_details(item, cx)),
            )
            .when_some(item.details.as_ref(), |el, details| {
                el.child(self.structured_details(details, cx))
            })
            .when(item.kind == Kind::Login, |el| el.children(item.uri_rows().into_iter().enumerate().filter(|(_, row)| !row.uri.is_empty()).map(|(index,row)| detail("WEBSITE (URI)", format!("{} · {}",index+1,row.uri)))))
            .when(item.kind != Kind::Login && !item.uri.is_empty(), |el| {
                el.child(detail("URL", item.uri.clone()))
            })
            .when(!item.folder.is_empty(), |el| {
                el.child(detail("FOLDER", item.folder.clone()))
            })
            .child(self.custom_field_details(item, cx))
            .child(self.attachment_details(item, cx))
            .when(can_reveal, |el| {
                match self.backend.as_ref().map(|backend|backend.password_history(&item.id)) {
                    Some(Ok(rows)) if !rows.is_empty()=>el.child(action("password-history","Password history").on_click(cx.listener(|this,_,window,cx|this.open_password_history(window,cx)))),
                    Some(Err(error))=>el.child(div().text_color(rgb(0xa13333)).child(format!("Password history unavailable: {error:#}"))),
                    _=>el,
                }
            })
            .when(!item.notes.is_empty(), |el| {
                el.child(detail("NOTES", item.notes.clone())).child(
                    action("copy-notes", "Copy notes").on_click(cx.listener(|this, _, window, cx| {
                        if this.job.is_some() {
                            return;
                        }
                        if let Some(id) = &this.selected
                            && let Some(backend) = &this.backend
                        {
                            match backend.ensure_access(id) {
                                Err(error) => this.error = error.to_string(),
                                Ok(()) => {
                                    if let Some(item) =
                                        this.data.items.iter().find(|item| &item.id == id)
                                    {
                                        this.copy_to_clipboard(Zeroizing::new(item.notes.clone()), window, cx);
                                        this.status = "Notes copied.".into();
                                    }
                                }
                            }
                        }
                        cx.notify();
                    })),
                )
            })
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .gap_2()
                    .child(
                        action("edit", "Edit item")
                            .disabled(!can_edit)
                            .when(!can_edit, |el| el.opacity(0.45))
                            .on_click(cx.listener(|this, _, window, cx| {
                                if this.job.is_some() {
                                    return;
                                }
                                if let Some(item) = this
                                    .selected
                                    .as_ref()
                                    .and_then(|id| {
                                        this.data.items.iter().find(|item| &item.id == id)
                                    })
                                    .cloned()
                                {
                                    this.begin_edit(item, window, cx);
                                }
                            })),
                    )
                    .child(
                        action("clone-item", "Clone")
                            .disabled(
                                !self
                                    .backend
                                    .as_ref()
                                    .is_some_and(|backend| backend.can_clone(&item.id)),
                            )
                            .when(
                                !self
                                    .backend
                                    .as_ref()
                                    .is_some_and(|backend| backend.can_clone(&item.id)),
                                |el| el.opacity(0.45),
                            )
                            .on_click(cx.listener(|this, _, window, cx| {
                                if this.job.is_none()
                                    && let Some(id) = this.selected.clone()
                                {
                                    this.begin_clone(&id, window, cx);
                                }
                            })),
                    )
                    .child(
                        action(
                            "favorite",
                            if favorite {
                                "Remove favorite"
                            } else {
                                "Add favorite"
                            },
                        )
                        .disabled(!can_favorite)
                        .when(!can_favorite, |el| el.opacity(0.45))
                        .on_click(cx.listener({
                            let id = id.clone();
                            let account = self.backend.as_ref().and_then(|backend| backend.selected_account());
                            let generation = self.row_copy_generation;
                            move |this, _, _, cx| {
                                if !this.opened || this.job.is_some() || this.selected.as_deref()!=Some(id.as_str()) || this.row_copy_generation!=generation
                                    || this.backend.as_ref().is_none_or(|backend| backend.selected_account()!=account || !backend.can_toggle_favorite(&id)) {return;}
                                this.start_job(
                                    JobKind::Action,
                                    {
                                        let id = id.clone();
                                        move |backend| backend.toggle_favorite(&id)
                                    },
                                    cx,
                                )
                            }
                        })),
                    )
                    .child(
                        action(
                            "trash",
                            if trash {
                                "Restore item"
                            } else {
                                "Move to Trash"
                            },
                        )
                        .disabled(
                            !self
                                .backend
                                .as_ref()
                                .is_some_and(|backend| backend.can_change_trash(&item.id)),
                        )
                        .when(
                            !self
                                .backend
                                .as_ref()
                                .is_some_and(|backend| backend.can_change_trash(&item.id)),
                            |el| el.opacity(0.45),
                        )
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.start_job(
                                JobKind::Action,
                                {
                                    let id = id.clone();
                                    move |backend| backend.toggle_trash(&id)
                                },
                                cx,
                            )
                        })),
                    )
                    .when(self.backend.as_ref().is_some_and(|backend| backend.assignment_options(std::slice::from_ref(&item.id), &harbor_vault::assignment::Origin::Item).is_ok()), |el| {
                        el.child(action("assign-item-collections", "Assign to Collections")
                            .disabled(self.job.is_some() || self.editor.is_some())
                            .on_click(cx.listener(|this, _, window, cx| {
                                if let Some(id) = this.selected.clone() {
                                    this.begin_item_batch_context(BatchAction::Assign, vec![id], Some(harbor_vault::assignment::Origin::Item), window, cx);
                                }
                            })))
                    })
                    .when(!trash && (item.archived || self.backend.as_ref().is_some_and(DesktopVault::has_archive_entitlement)), |el| {
                        el.child(action("archive-item", if item.archived {"Unarchive"} else {"Archive"})
                            .disabled(!self.backend.as_ref().is_some_and(|backend|backend.can_change_archive(&item.id)))
                            .on_click(cx.listener(|this,_,window,cx| {
                                if this.job.is_some() {return;}
                                let Some(id)=this.selected.clone() else{return};
                                if this.data.items.iter().any(|item| item.id==id && item.archived) {
                                    this.clear_clipboard(cx);
                                    this.start_job(JobKind::Unarchive,move |backend|backend.set_archived(&id,false),cx);
                                } else {this.confirm_archive(window,cx);}
                            })))
                    })
                    .when(trash, |el| {
                        el.child(
                            action("delete-permanently", "Delete permanently")
                                .disabled(!self.backend.as_ref().is_some_and(|backend| {
                                    backend.can_delete_permanently(&item.id)
                                }))
                                .on_click(cx.listener(|this, _, window, cx| {
                                    this.confirm_delete(window, cx)
                                })),
                        )
                    }),
            )
            .into_any_element()
    }
}

fn nav_style(cx: &App) -> ButtonCustomVariant {
    ButtonCustomVariant::new(cx)
        .color(rgb(design::NAV).into())
        .foreground(rgb(0xffffff).into())
        .hover(rgb(design::NAV_SELECTED).into())
        .active(rgb(design::NAV_SELECTED).into())
}

fn action(id: impl Into<SharedString>, label: impl Into<SharedString>) -> Button {
    let id: SharedString = id.into();
    let label: SharedString = label.into();
    Button::new(id)
        .child(div().text_color(rgb(design::BODY)).child(label))
        .h(px(40.))
        .text_sm()
}
fn text_link(id: &'static str, label: &'static str) -> gpui::Stateful<gpui::Div> {
    div()
        .id(id)
        .text_sm()
        .text_color(rgb(design::BRAND))
        .cursor_pointer()
        .child(label)
}
/// Maps a remembered or saved server address onto one of the sign-in choices.
fn server_choice_of(address: &str) -> &'static str {
    match address {
        "Bitwarden US" => "Bitwarden US",
        "Bitwarden EU" => "Bitwarden EU",
        _ => "Self-hosted",
    }
}
fn primary_action(id: impl Into<SharedString>, label: impl Into<SharedString>) -> Button {
    let id: SharedString = id.into();
    let label: SharedString = label.into();
    Button::new(id)
        .primary()
        .child(div().text_color(rgb(0xffffff)).child(label))
        .h(px(40.))
        .text_sm()
}
fn count_label(count: usize, noun: &str) -> String {
    format!("{count} {noun}{}", if count == 1 { "" } else { "s" })
}
fn uri_match_value(value: Option<i64>) -> SharedString {
    value.map_or_else(|| "default".into(), |value| value.to_string().into())
}
fn field(label: &'static str, state: &Entity<InputState>, disabled: bool) -> impl IntoElement {
    field_with_input(label, state, Input::new(state).disabled(disabled))
}
fn field_with_input(
    label: &'static str,
    state: &Entity<InputState>,
    control: Input,
) -> impl IntoElement {
    let target = state.clone();
    div()
        .flex()
        .flex_col()
        .gap_2()
        .child(div().text_sm().child(label).on_mouse_down(
            gpui::MouseButton::Left,
            move |_, window, cx| {
                target.update(cx, |state, cx| state.focus(window, cx));
            },
        ))
        .child(control)
}
fn visibility_button(
    id: SharedString,
    visible: bool,
    disabled: bool,
    tooltip: SharedString,
) -> Button {
    Button::new(id)
        .ghost()
        .w(px(32.))
        .h(px(32.))
        .icon(gpui_component::Icon::default().path(if visible {
            "icons/eye-off.svg"
        } else {
            "icons/eye.svg"
        }))
        .tooltip(tooltip)
        .disabled(disabled)
}
fn detail(label: &'static str, value: String) -> impl IntoElement {
    div()
        .rounded_lg()
        .border_1()
        .border_color(rgb(LINE))
        .p_4()
        .flex()
        .flex_col()
        .gap_2()
        .child(div().text_xs().text_color(rgb(MUTED)).child(label))
        .child(value)
}

impl VaultUi {
    fn uri_input(
        &self,
        original: LoginUri,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> UriInput {
        let state = input(window, cx, "Website (URI)", false);
        state.update(cx, |state, cx| {
            state.set_value(original.uri.clone(), window, cx)
        });
        let mut choices: Vec<FormChoice> = [
            ("default", "Default (Base domain)"),
            ("0", "Base domain"),
            ("1", "Host"),
            ("3", "Exact"),
            ("5", "Never"),
            ("2", "Starts with (advanced)"),
            ("4", "Regular expression (advanced)"),
        ]
        .into_iter()
        .map(|(value, label)| FormChoice {
            value: value.into(),
            label: label.into(),
        })
        .collect();
        if let Some(value) = original
            .match_detection
            .filter(|value| !(0..=5).contains(value))
        {
            choices.push(FormChoice {
                value: value.to_string().into(),
                label: format!("Unknown ({value}) — keep current").into(),
            });
        }
        let selected = uri_match_value(original.match_detection);
        let match_state = cx.new(|cx| {
            let mut state = SelectState::new(choices, None, window, cx);
            state.set_selected_value(&selected, window, cx);
            state
        });
        let subscription = cx.subscribe_in(&match_state, window, |this, row, event, window, cx| {
            if let gpui_component::select::SelectEvent::Confirm(Some(value)) = event {
                this.change_uri_match(row, value.clone(), window, cx);
            }
        });
        UriInput {
            original,
            state,
            match_state,
            match_open: false,
            _match_subscription: subscription,
        }
    }

    fn change_uri_match(
        &mut self,
        row: &Entity<SelectState<Vec<FormChoice>>>,
        value: SharedString,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !self.login_generator_allowed(GeneratorTarget::Username)
            || self.generator_draft.is_some()
            || self.uri_match_confirmation.is_some()
        {
            return;
        }
        let Some(input) = self.editor.as_mut().and_then(|editor| {
            editor
                .uris
                .iter_mut()
                .find(|input| &input.match_state == row)
        }) else {
            return;
        };
        let next = if value.as_ref() == "default" {
            None
        } else {
            let Ok(value) = value.parse::<i64>() else {
                return;
            };
            Some(value)
        };
        if next == input.original.match_detection {
            return;
        }
        if let Some(value @ (2 | 4)) = next {
            self.uri_match_confirmation = Some(UriMatchConfirmation {
                row: row.clone(),
                value,
            });
            let weak = cx.entity().downgrade();
            let label = if value == 2 {
                "Starts with"
            } else {
                "Regular expression"
            };
            window.open_dialog(cx, move |dialog, _, _| {
                let accept = weak.clone(); let cancel = weak.clone();
                dialog.title("Warning").confirm().w(px(560.))
                    .button_props(DialogButtonProps::default().ok_text("Continue").cancel_text("Cancel"))
                    .child(div().flex().flex_col().gap_3()
                        .child(format!("\"{label}\" is an advanced option with increased risk of exposing credentials."))
                        .child(action("uri-match-help", "More about match detection").on_click(|_, _, cx| cx.open_url("https://bitwarden.com/help/uri-match-detection/"))))
                    .on_ok(move |_, window, cx| {
                        if let Err(error) = accept.update(cx, |this, cx| this.finish_uri_match(true, window, cx)) { eprintln!("URI match view closed: {error}"); }
                        true
                    })
                    .on_cancel(move |_, window, cx| {
                        if let Err(error) = cancel.update(cx, |this, cx| this.finish_uri_match(false, window, cx)) { eprintln!("URI match view closed: {error}"); }
                        true
                    })
            });
        } else {
            input.original.match_detection = next;
            if let Some(editor) = &mut self.editor {
                editor.confirm_discard = false;
            }
        }
        cx.notify();
    }

    fn finish_uri_match(&mut self, accepted: bool, window: &mut Window, cx: &mut Context<Self>) {
        let Some(pending) = self.uri_match_confirmation.take() else {
            return;
        };
        let allowed = self.login_generator_allowed(GeneratorTarget::Username);
        if let Some(editor) = &mut self.editor
            && let Some(row) = editor
                .uris
                .iter_mut()
                .find(|row| row.match_state == pending.row)
        {
            if accepted && allowed {
                row.original.match_detection = Some(pending.value);
                editor.confirm_discard = false;
            }
            let selected = uri_match_value(row.original.match_detection);
            row.match_state.update(cx, |state, cx| {
                state.set_selected_value(&selected, window, cx);
                state.focus(window, cx);
            });
        }
        cx.notify();
    }

    fn change_uri(&mut self, action: UriAction, window: &mut Window, cx: &mut Context<Self>) {
        if !self.login_generator_allowed(GeneratorTarget::Username)
            || self.generator_draft.is_some()
            || self.uri_match_confirmation.is_some()
        {
            return;
        }
        let new_row = matches!(action, UriAction::Add)
            .then(|| self.uri_input(LoginUri::default(), window, cx));
        let Some(editor) = &mut self.editor else {
            return;
        };
        let focus = match action {
            UriAction::Add => {
                if let Some(row) = new_row {
                    editor.uris.push(row);
                }
                editor.uris.len() - 1
            }
            UriAction::Remove(index) if editor.uris.len() > 1 && index < editor.uris.len() => {
                editor.uris.remove(index);
                index.min(editor.uris.len() - 1)
            }
            UriAction::Move { from, to } if from < editor.uris.len() && to < editor.uris.len() => {
                let row = editor.uris.remove(from);
                editor.uris.insert(to, row);
                to
            }
            _ => return,
        };
        editor.confirm_discard = false;
        editor.uri_scroll.scroll_to_item(focus);
        editor.uris[focus]
            .state
            .update(cx, |state, cx| state.focus(window, cx));
        cx.notify();
    }

    fn login_uri_editor(&self, editor: &Editor, cx: &mut Context<Self>) -> impl IntoElement {
        let allowed = self.login_generator_allowed(GeneratorTarget::Username);
        div()
            .flex()
            .flex_col()
            .gap_2()
            .child(div().text_lg().child("Autofill options"))
            .child(
                div()
                    .id("login-uri-rows")
                    .h(px(180.))
                    .flex_none()
                    .overflow_y_scroll()
                    .track_scroll(&editor.uri_scroll)
                    .flex()
                    .flex_col()
                    .gap_3()
                    .children(editor.uris.iter().enumerate().map(|(index, row)| {
                        let target = row.state.clone();
                        div()
                            .flex_none()
                            .flex()
                            .flex_col()
                            .gap_2()
                            .child(
                                div()
                                    .text_sm()
                                    .child(format!("Website (URI) {}", index + 1))
                                    .on_mouse_down(
                                        gpui::MouseButton::Left,
                                        move |_, window, cx| {
                                            target.update(cx, |state, cx| state.focus(window, cx))
                                        },
                                    ),
                            )
                            .child(Input::new(&row.state).disabled(!allowed))
                            .child(action(SharedString::from(format!("uri-match-toggle-{index}")), if row.match_open { "Hide match detection" } else { "Show match detection" })
                                .disabled(!allowed)
                                .on_click(cx.listener(move |this, _, window, cx| {
                                    if !this.login_generator_allowed(GeneratorTarget::Username) || this.uri_match_confirmation.is_some() { return; }
                                    if let Some(editor) = &mut this.editor && let Some(row) = editor.uris.get_mut(index) {
                                        row.match_open = !row.match_open;
                                        if row.match_open { row.match_state.update(cx, |state, cx| state.focus(window, cx)); }
                                    }
                                    cx.notify();
                                })))
                            .when(row.match_open, |view| view.child(div().flex().flex_col().gap_2()
                                .child(div().text_sm().child("Match detection"))
                                .child(Select::new(&row.match_state).w_full().disabled(!allowed))
                                .child(div().text_xs().text_color(rgb(MUTED)).child("URI match detection identifies autofill suggestions. Default uses your account setting."))
                                .when(matches!(row.original.match_detection, Some(2 | 4)), |view| view.child(div().text_xs().text_color(rgb(MUTED)).child("Warning: this advanced option increases the risk of exposing credentials.")))))
                            .child(
                                div()
                                    .flex()
                                    .gap_2()
                                    .child(
                                        action(
                                            SharedString::from(format!("uri-up-{index}")),
                                            "Move up",
                                        )
                                        .disabled(!allowed || index == 0)
                                        .on_click(
                                            cx.listener(move |this, _, window, cx| {
                                                if index > 0 {
                                                    this.change_uri(
                                                        UriAction::Move {
                                                            from: index,
                                                            to: index - 1,
                                                        },
                                                        window,
                                                        cx,
                                                    );
                                                }
                                            }),
                                        ),
                                    )
                                    .child(
                                        action(
                                            SharedString::from(format!("uri-down-{index}")),
                                            "Move down",
                                        )
                                        .disabled(!allowed || index + 1 == editor.uris.len())
                                        .on_click(
                                            cx.listener(move |this, _, window, cx| {
                                                this.change_uri(
                                                    UriAction::Move {
                                                        from: index,
                                                        to: index + 1,
                                                    },
                                                    window,
                                                    cx,
                                                )
                                            }),
                                        ),
                                    )
                                    .child(
                                        action(
                                            SharedString::from(format!("uri-remove-{index}")),
                                            "Remove",
                                        )
                                        .disabled(!allowed || editor.uris.len() == 1)
                                        .on_click(
                                            cx.listener(move |this, _, window, cx| {
                                                this.change_uri(
                                                    UriAction::Remove(index),
                                                    window,
                                                    cx,
                                                )
                                            }),
                                        ),
                                    ),
                            )
                    })),
            )
            .child(
                action("add-login-uri", "Add website")
                    .disabled(!allowed)
                    .on_click(cx.listener(|this, _, window, cx| {
                        this.change_uri(UriAction::Add, window, cx)
                    })),
            )
    }

    fn login_generator_allowed(&self, target: GeneratorTarget) -> bool {
        if !self.opened || self.job.is_some() {
            return false;
        }
        let Some(editor) = &self.editor else {
            return false;
        };
        if editor.original.kind != Kind::Login {
            return false;
        }
        let Some(backend) = &self.backend else {
            return false;
        };
        let source = editor
            .clone_source
            .as_deref()
            .unwrap_or(&editor.original.id);
        if editor.clone_source.is_some() {
            backend.can_clone(source)
        } else if self.data.items.iter().any(|item| item.id == source) {
            backend.can_edit(source)
                && (target == GeneratorTarget::Username || backend.can_reveal(source))
        } else {
            true
        }
    }

    fn open_draft_generator(
        &mut self,
        target: GeneratorTarget,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !self.login_generator_allowed(target)
            || self.generator_draft.is_some()
            || self.uri_match_confirmation.is_some()
        {
            return;
        }
        let id = self
            .editor
            .as_ref()
            .expect("Validated Login draft")
            .original
            .id
            .clone();
        self.generator.mode = match target {
            GeneratorTarget::Username => GeneratorMode::Username,
            GeneratorTarget::Password
                if self.generator.mode == GeneratorMode::Passphrase
                    || (self.generator.mode == GeneratorMode::Username
                        && self.generator_options.kind
                            == generator_preferences::PasswordType::Passphrase) =>
            {
                GeneratorMode::Passphrase
            }
            GeneratorTarget::Password => GeneratorMode::Password,
        };
        let focus = cx.focus_handle();
        let website = self
            .editor
            .as_ref()
            .and_then(|editor| editor.item(cx).website_uri().map(str::to_owned))
            .unwrap_or_default();
        self.generator_draft = Some(GeneratorDraft {
            target,
            existing: self.data.items.iter().any(|item| item.id == id),
            id,
            website,
            focus: focus.clone(),
        });
        self.regenerate(window, cx);
        let owner = cx.entity().downgrade();
        let body = cx.new(|_| GeneratorDialogBody {
            owner: owner.clone(),
        });
        self.generator_dialog_body = Some(body.clone());
        window.open_dialog(cx, move |dialog, _, _| {
            let cancel = owner.clone();
            dialog
                .title("Generator")
                .w(px(820.))
                .keyboard(false)
                .child(body.clone())
                .on_cancel(move |_, window, cx| {
                    let _ = cancel.update(cx, |this, cx| this.finish_draft_generator(window, cx));
                    true
                })
                .footer(|_, _, _, _| Vec::<gpui::AnyElement>::new())
        });
        focus.focus(window);
        cx.notify();
    }

    fn finish_draft_generator(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let draft = self.generator_draft.take();
        self.generator_dialog_body = None;
        self.generator.mode = GeneratorUi::preferred_mode(&self.generator_options);
        self.clear_clipboard(cx);
        self.generated = Zeroizing::new(String::new());
        self.generator_error.clear();
        if self.status == "Generated value copied." {
            self.status.clear();
        }
        window.blur();
        if let Some(draft) = draft
            && let Some(editor) = &self.editor
            && editor.original.id == draft.id
        {
            editor.fields[draft.target.index()].update(cx, |state, cx| state.focus(window, cx));
        }
        cx.notify();
    }

    fn close_draft_generator(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.finish_draft_generator(window, cx);
        window.close_dialog(cx);
    }

    fn apply_draft_generator(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(draft) = &self.generator_draft else {
            return;
        };
        if !self.login_generator_allowed(draft.target)
            || self.generated.is_empty()
            || !self.generator_error.is_empty()
        {
            return;
        }
        let Some(editor) = &mut self.editor else {
            return;
        };
        if editor.original.id != draft.id
            || (draft.existing && !self.data.items.iter().any(|item| item.id == draft.id))
        {
            return;
        }
        let target = draft.target;
        editor.fields[target.index()].update(cx, |state, cx| {
            state.set_value(self.generated.to_string(), window, cx);
            if target == GeneratorTarget::Password {
                state.set_masked(true, window, cx);
            }
        });
        editor.confirm_discard = false;
        self.close_draft_generator(window, cx);
    }

    fn bind_generator_inputs(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self._generator_subscriptions = [
            self.generator.length.clone(),
            self.generator.min_numbers.clone(),
            self.generator.min_special.clone(),
            self.generator.words.clone(),
            self.generator.separator.clone(),
            self.generator.email.clone(),
            self.generator.domain.clone(),
        ]
        .into_iter()
        .map(|state| {
            cx.subscribe_in(&state, window, |this, state, event, window, cx| {
                if !this.opened {
                    return;
                }
                if matches!(event, InputEvent::Blur | InputEvent::PressEnter { .. }) {
                    let range = if state == &this.generator.length {
                        Some((5, 128))
                    } else if state == &this.generator.words {
                        Some((3, 20))
                    } else if state == &this.generator.min_numbers
                        || state == &this.generator.min_special
                    {
                        Some((0, 9))
                    } else {
                        None
                    };
                    let value = state.read(cx).value().to_string();
                    let normalized = if let Some((min, max)) = range {
                        if value.trim().is_empty() {
                            Some(min.to_string())
                        } else {
                            value
                                .parse::<i64>()
                                .ok()
                                .map(|number| number.clamp(min, max).to_string())
                        }
                    } else if state == &this.generator.separator {
                        Some(value.chars().take(1).collect())
                    } else {
                        None
                    };
                    if let Some(normalized) = normalized
                        && normalized != value
                    {
                        state.update(cx, |state, cx| state.set_value(normalized, window, cx));
                    }
                    return;
                }
                if !matches!(event, InputEvent::Change) {
                    return;
                }
                if state == &this.generator.min_numbers
                    && let Ok(value) = state.read(cx).value().parse::<usize>()
                {
                    this.generator.password.numbers = value > 0;
                    if value > 0 {
                        this.generator.last_numbers = value;
                    }
                } else if state == &this.generator.min_special
                    && let Ok(value) = state.read(cx).value().parse::<usize>()
                {
                    this.generator.password.special = value > 0;
                    if value > 0 {
                        this.generator.last_special = value;
                    }
                }
                this.regenerate(window, cx);
            })
        })
        .collect();
        self._generator_subscriptions.push(cx.subscribe_in(
            &self.generator.username_type,
            window,
            |this, _, event: &gpui_component::select::SelectEvent<Vec<FormChoice>>, window, cx| {
                if this.opened && matches!(event, gpui_component::select::SelectEvent::Confirm(_)) {
                    this.regenerate(window, cx);
                }
            },
        ));
    }

    fn regenerate(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.clear_clipboard(cx);
        if self.status == "Generated value copied." {
            self.status.clear();
        }
        let options = &mut self.generator.password;
        if !options.uppercase && !options.lowercase && !options.numbers && !options.special {
            options.uppercase = true;
            options.lowercase = true;
        }
        let number = |state: &Entity<InputState>, name: &str, cx: &App| -> Result<usize> {
            state
                .read(cx)
                .value()
                .parse::<usize>()
                .map_err(|_| anyhow::anyhow!("{name} must be a whole number"))
        };
        let mut settings = self.generator_options.clone();
        let result = (|| -> Result<Zeroizing<String>> {
            match self.generator.mode {
                GeneratorMode::Password => {
                    if self.generator_draft.is_none() {
                        settings.selected = generator_preferences::GeneratorType::Password;
                    }
                    let mut options = self.generator.password;
                    options.length = number(&self.generator.length, "Length", cx)?;
                    options.min_numbers =
                        number(&self.generator.min_numbers, "Minimum numbers", cx)?;
                    options.min_special = number(
                        &self.generator.min_special,
                        "Minimum special characters",
                        cx,
                    )?;
                    let length = options.effective_length()?;
                    if length != options.length {
                        self.generator.length.update(cx, |state, cx| {
                            state.set_value(length.to_string(), window, cx)
                        });
                    }
                    options.length = length;
                    settings.kind = generator_preferences::PasswordType::Password;
                    settings.password = options;
                    generator::password(&options)
                }
                GeneratorMode::Passphrase => {
                    if self.generator_draft.is_none() {
                        settings.selected = generator_preferences::GeneratorType::Password;
                    }
                    let mut options = self.generator.passphrase.clone();
                    options.words = number(&self.generator.words, "Number of words", cx)?;
                    options.separator = self.generator.separator.read(cx).value().to_string();
                    settings.kind = generator_preferences::PasswordType::Passphrase;
                    settings.passphrase = options.clone();
                    generator::passphrase(&options)
                }
                GeneratorMode::Username => {
                    if self.generator_draft.is_none() {
                        settings.selected = generator_preferences::GeneratorType::Username;
                    }
                    let email = self.generator.email.read(cx).value();
                    let domain = self.generator.domain.read(cx).value();
                    let selected = self.generator.username_type.read(cx).selected_value();
                    match selected.map(|s| s.as_ref()) {
                        Some("plus") => {
                            settings.username.kind =
                                generator_preferences::UsernameType::PlusAddress;
                            settings.username.email = email.to_string();
                        }
                        Some("catchall") => {
                            settings.username.kind = generator_preferences::UsernameType::Catchall;
                            settings.username.domain = domain.to_string();
                            settings.username.catchall_website = self.generator.catchall_website;
                        }
                        _ => {
                            settings.username.kind = generator_preferences::UsernameType::Word;
                            settings.username.word_capitalize = self.generator.word_capitalize;
                            settings.username.word_include_number =
                                self.generator.word_include_number;
                        }
                    }
                    let options = match selected.map(|s| s.as_ref()) {
                        Some("plus") => generator::UsernameOptions::PlusAddress {
                            email: email.as_ref(),
                        },
                        Some("catchall") if self.generator.catchall_website => {
                            generator::UsernameOptions::WebsiteCatchall {
                                website: self
                                    .generator_draft
                                    .as_ref()
                                    .map(|draft| draft.website.as_str())
                                    .unwrap_or(""),
                                domain: domain.as_ref(),
                            }
                        }
                        Some("catchall") => generator::UsernameOptions::Catchall {
                            domain: domain.as_ref(),
                        },
                        _ => generator::UsernameOptions::RandomWord {
                            capitalize: self.generator.word_capitalize,
                            include_number: self.generator.word_include_number,
                        },
                    };
                    Ok(generator::username(&options))
                }
            }
        })();
        match result {
            Ok(value) => {
                self.generated = value;
                self.generator_error.clear();
                if self.opened && (self.page == "Generator" || self.generator_draft.is_some()) {
                    let algorithm = match self.generator.mode {
                        GeneratorMode::Password => generator_history::Algorithm::Password,
                        GeneratorMode::Passphrase => generator_history::Algorithm::Passphrase,
                        GeneratorMode::Username => match self
                            .generator
                            .username_type
                            .read(cx)
                            .selected_value()
                            .map(|value| value.as_ref())
                        {
                            Some("plus") => generator_history::Algorithm::PlusAddress,
                            Some("catchall") if self.generator.catchall_website => {
                                generator_history::Algorithm::WebsiteCatchall
                            }
                            Some("catchall") => generator_history::Algorithm::Catchall,
                            _ => generator_history::Algorithm::Word,
                        },
                    };
                    let result = generator_history::Entry::new(
                        &self.generated,
                        algorithm.category(),
                        chrono::Utc::now().timestamp_millis(),
                        self.generator_draft.is_none().then_some(algorithm),
                    )
                    .and_then(|entry| {
                        self.backend
                            .as_ref()
                            .context("Vault is unavailable")?
                            .track_generated(entry)
                    });
                    self.generator_history_error = match result {
                        Ok(()) => String::new(),
                        Err(error) => format!(
                            "Generated value is ready, but history could not be saved: {error:#}"
                        ),
                    };
                }
                if self.opened && settings != self.generator_options {
                    let result = self
                        .backend
                        .as_ref()
                        .context("Vault is unavailable")
                        .and_then(|backend| {
                            generator_preferences::save(
                                &self.path,
                                &backend.active_account()?,
                                &settings,
                            )
                        });
                    match result {
                        Ok(()) => {
                            self.generator_options = settings;
                            self.generator_settings_error.clear();
                        }
                        Err(error) => {
                            self.generator_settings_error =
                                format!("Generator settings were not saved: {error:#}")
                        }
                    }
                }
            }
            Err(error) => {
                self.generated = Zeroizing::new(String::new());
                self.generator_error = error.to_string();
            }
        }
        cx.notify();
    }

    fn toggle_generator(
        &mut self,
        option: GeneratorToggle,
        checked: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match option {
            GeneratorToggle::Uppercase => self.generator.password.uppercase = checked,
            GeneratorToggle::Lowercase => self.generator.password.lowercase = checked,
            GeneratorToggle::AvoidAmbiguous => self.generator.password.avoid_ambiguous = checked,
            GeneratorToggle::Capitalize => self.generator.passphrase.capitalize = checked,
            GeneratorToggle::IncludeNumber => self.generator.passphrase.include_number = checked,
            GeneratorToggle::WordCapitalize => self.generator.word_capitalize = checked,
            GeneratorToggle::WordIncludeNumber => self.generator.word_include_number = checked,
            GeneratorToggle::Numbers => {
                self.generator.password.numbers = checked;
                let value = if checked {
                    self.generator.last_numbers.max(1)
                } else {
                    0
                };
                self.generator.min_numbers.update(cx, |state, cx| {
                    state.set_value(value.to_string(), window, cx)
                });
            }
            GeneratorToggle::Special => {
                self.generator.password.special = checked;
                let value = if checked {
                    self.generator.last_special.max(1)
                } else {
                    0
                };
                self.generator.min_special.update(cx, |state, cx| {
                    state.set_value(value.to_string(), window, cx)
                });
            }
        }
        self.regenerate(window, cx);
    }

    fn generator_view(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let password = self.generator.mode == GeneratorMode::Password;
        let passphrase = self.generator.mode == GeneratorMode::Passphrase;
        let username = self.generator.mode == GeneratorMode::Username;
        let username_type = self
            .generator
            .username_type
            .read(cx)
            .selected_value()
            .map(|s| s.to_string())
            .unwrap_or_else(|| "word".into());
        let toggles = if password {
            vec![
                (
                    GeneratorToggle::Uppercase,
                    "A–Z",
                    self.generator.password.uppercase,
                ),
                (
                    GeneratorToggle::Lowercase,
                    "a–z",
                    self.generator.password.lowercase,
                ),
                (
                    GeneratorToggle::Numbers,
                    "0–9",
                    self.generator.password.numbers,
                ),
                (
                    GeneratorToggle::Special,
                    "!@#$%^&*",
                    self.generator.password.special,
                ),
                (
                    GeneratorToggle::AvoidAmbiguous,
                    "Avoid ambiguous characters",
                    self.generator.password.avoid_ambiguous,
                ),
            ]
        } else if passphrase {
            vec![
                (
                    GeneratorToggle::Capitalize,
                    "Capitalize",
                    self.generator.passphrase.capitalize,
                ),
                (
                    GeneratorToggle::IncludeNumber,
                    "Include number",
                    self.generator.passphrase.include_number,
                ),
            ]
        } else if username_type == "word" {
            vec![
                (
                    GeneratorToggle::WordCapitalize,
                    "Capitalize",
                    self.generator.word_capitalize,
                ),
                (
                    GeneratorToggle::WordIncludeNumber,
                    "Include number",
                    self.generator.word_include_number,
                ),
            ]
        } else {
            vec![]
        };
        div()
            .max_w(px(820.))
            .w_full()
            .p_6()
            .bg(rgb(0xffffff))
            .border_1()
            .border_color(rgb(LINE))
            .rounded_xl()
            .flex()
            .flex_col()
            .gap_4()
            .when(self.generator_draft.is_none(), |el| {
                el.child(div().text_xl().child("Generator"))
            })
            .child(
                div().flex().gap_2().children(
                    [
                        (GeneratorMode::Password, "Password"),
                        (GeneratorMode::Passphrase, "Passphrase"),
                        (GeneratorMode::Username, "Username"),
                    ]
                    .into_iter()
                    .filter(|(mode, _)| {
                        self.generator_draft.as_ref().is_none_or(|draft| {
                            (*mode == GeneratorMode::Username)
                                == (draft.target == GeneratorTarget::Username)
                        })
                    })
                    .map(|(mode, label)| {
                        Button::new(label)
                            .label(label)
                            .when(self.generator.mode == mode, |el| el.primary())
                            .on_click(cx.listener(move |this, _, window, cx| {
                                this.generator.mode = mode;
                                this.regenerate(window, cx);
                            }))
                    }),
                ),
            )
            .child(
                div()
                    .p_4()
                    .rounded_lg()
                    .border_1()
                    .border_color(rgb(LINE))
                    .bg(rgb(design::BACKGROUND))
                    .child(
                        div()
                            .id("generated-value")
                            .max_h(px(140.))
                            .overflow_y_scroll()
                            .whitespace_normal()
                            .child(if self.generated.is_empty() {
                                "No value generated".into()
                            } else {
                                self.generated.to_string()
                            }),
                    )
                    .child(
                        div()
                            .mt_2()
                            .text_sm()
                            .text_color(rgb(MUTED))
                            .child(format!("Length: {}", self.generated.chars().count())),
                    ),
            )
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .gap_2()
                    .child(
                        primary_action("generate", "Regenerate").on_click(
                            cx.listener(|this, _, window, cx| this.regenerate(window, cx)),
                        ),
                    )
                    .child(
                        action(
                            "copy-generated",
                            if password {
                                "Copy password"
                            } else if passphrase {
                                "Copy passphrase"
                            } else {
                                "Copy username"
                            },
                        )
                        .disabled(self.generated.is_empty() || !self.generator_error.is_empty())
                        .on_click(cx.listener(|this, _, window, cx| {
                            if this.generated.is_empty() || !this.generator_error.is_empty() {
                                return;
                            }
                            this.copy_to_clipboard(
                                Zeroizing::new(this.generated.to_string()),
                                window,
                                cx,
                            );
                            this.status = "Generated value copied.".into();
                            cx.notify();
                        })),
                    ),
            )
            .when(!self.generator_error.is_empty(), |el| {
                el.child(
                    div()
                        .text_color(rgb(0xa13333))
                        .child(self.generator_error.clone()),
                )
            })
            .child(div().text_lg().child("Options"))
            .when(!self.generator_settings_error.is_empty(), |el| {
                el.child(
                    div()
                        .text_color(rgb(0xa13333))
                        .child(self.generator_settings_error.clone()),
                )
            })
            .when(!self.generator_history_error.is_empty(), |el| {
                el.child(
                    div()
                        .text_color(rgb(0xa13333))
                        .child(self.generator_history_error.clone()),
                )
            })
            .child(
                action("open-generated-history", "Generator history").on_click(
                    cx.listener(|this, _, window, cx| this.open_generated_history(window, cx)),
                ),
            )
            .when(password, |el| {
                el.child(field("Length (5–128)", &self.generator.length, false))
            })
            .when(passphrase, |el| {
                el.child(field(
                    "Number of words (3–20)",
                    &self.generator.words,
                    false,
                ))
                .child(field(
                    "Word separator (empty or one character)",
                    &self.generator.separator,
                    false,
                ))
            })
            .when(username, |el| {
                el.child(
                    div()
                        .flex()
                        .flex_col()
                        .gap_2()
                        .child("Type")
                        .child(Select::new(&self.generator.username_type).w_full()),
                )
                .when(username_type == "plus", |el| {
                    el.child(field("Email", &self.generator.email, false))
                })
                .when(username_type == "catchall", |el| {
                    el.child(
                        div()
                            .flex()
                            .flex_col()
                            .gap_2()
                            .child("Catch-all type")
                            .children([(false, "Random"), (true, "Website name")].into_iter().map(
                                |(website, label)| {
                                    let focus =
                                        self.generator.catchall_focus[usize::from(website)].clone();
                                    div()
                                        .id(SharedString::from(format!("catchall-focus-{label}")))
                                        .track_focus(
                                            &focus.tab_stop(
                                                self.generator.catchall_website == website,
                                            ),
                                        )
                                        .border_1()
                                        .border_color(gpui::transparent_black())
                                        .rounded_md()
                                        .focus(|el| el.border_color(rgb(design::BRAND)))
                                        .on_key_down(cx.listener(
                                            move |this, event: &gpui::KeyDownEvent, window, cx| {
                                                if event.is_held
                                                    || event.keystroke.modifiers
                                                        != gpui::Modifiers::default()
                                                {
                                                    return;
                                                }
                                                let choice = match event.keystroke.key.as_str() {
                                                    "space" | "enter" => website,
                                                    "left" | "right" | "up" | "down" => !website,
                                                    "home" => false,
                                                    "end" => true,
                                                    _ => return,
                                                };
                                                cx.stop_propagation();
                                                this.generator.catchall_website = choice;
                                                this.generator.catchall_focus[usize::from(choice)]
                                                    .focus(window);
                                                this.regenerate(window, cx);
                                            },
                                        ))
                                        .child(
                                            Radio::new(SharedString::from(format!(
                                                "catchall-{label}"
                                            )))
                                            .tab_stop(false)
                                            .h(px(32.))
                                            .items_center()
                                            .label(label)
                                            .checked(self.generator.catchall_website == website)
                                            .on_click(cx.listener(move |this, _, window, cx| {
                                                this.generator.catchall_website = website;
                                                this.generator.catchall_focus[usize::from(website)]
                                                    .focus(window);
                                                this.regenerate(window, cx);
                                            })),
                                        )
                                },
                            )),
                    )
                    .child(field("Domain name", &self.generator.domain, false))
                    .when(
                        self.generator.catchall_website
                            && self
                                .generator_draft
                                .as_ref()
                                .is_none_or(|draft| draft.website.is_empty()),
                        |el| {
                            el.child(
                                div()
                                    .text_sm()
                                    .text_color(rgb(MUTED))
                                    .child("Add a URL to the Login to use Website name."),
                            )
                        },
                    )
                })
            })
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .gap_4()
                    .children(toggles.into_iter().enumerate().map(
                        |(index, (option, label, checked))| {
                            Checkbox::new(SharedString::from(format!("generator-toggle-{index}")))
                                .h(px(32.))
                                .items_center()
                                .label(label)
                                .checked(checked)
                                .on_click(cx.listener(move |this, checked, window, cx| {
                                    this.toggle_generator(option, *checked, window, cx)
                                }))
                        },
                    )),
            )
            .when(password, |el| {
                el.child(
                    div()
                        .flex()
                        .gap_4()
                        .child(div().flex_1().min_w_0().flex().flex_col().child(field(
                            "Minimum numbers (0–9)",
                            &self.generator.min_numbers,
                            false,
                        )))
                        .child(div().flex_1().min_w_0().flex().flex_col().child(field(
                            "Minimum special characters (0–9)",
                            &self.generator.min_special,
                            false,
                        ))),
                )
            })
    }

    fn reset_timeout(
        &mut self,
        timeout: session_timeout::Timeout,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.timeout.applied = timeout;
        let value = u64::from(timeout);
        let choice = if session_timeout::PRESETS
            .iter()
            .any(|(preset, _)| *preset == value)
        {
            value.to_string()
        } else {
            "custom".into()
        };
        self.timeout.choice.update(cx, |state, cx| {
            state.set_selected_value(&SharedString::from(choice), window, cx)
        });
        let (hours, minutes) = timeout.parts();
        self.timeout.hours.update(cx, |state, cx| {
            state.set_value(hours.to_string(), window, cx)
        });
        self.timeout.minutes.update(cx, |state, cx| {
            state.set_value(minutes.to_string(), window, cx)
        });
    }

    fn change_timeout(
        &mut self,
        value: &SharedString,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.remote || !self.opened || self.job.is_some() {
            return;
        }
        if value.as_ref() == "custom" {
            let (hours, minutes) = self.timeout.applied.parts();
            self.timeout.hours.update(cx, |state, cx| {
                state.set_value(hours.to_string(), window, cx)
            });
            self.timeout.minutes.update(cx, |state, cx| {
                state.set_value(minutes.to_string(), window, cx)
            });
            self.notify_folder_dialog(cx);
            cx.notify();
            return;
        }
        let timeout = value
            .parse::<u64>()
            .context("Invalid session timeout")
            .and_then(session_timeout::Timeout::try_from);
        self.save_timeout(timeout, window, cx);
    }

    fn save_custom_timeout(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.timeout.custom(cx) || !self.opened || self.remote || self.job.is_some() {
            return;
        }
        self.last_input = Instant::now();
        let timeout = session_timeout::Timeout::custom(
            self.timeout.hours.read(cx).value().as_ref(),
            self.timeout.minutes.read(cx).value().as_ref(),
        );
        match timeout {
            Ok(timeout) => self.save_timeout(Ok(timeout), window, cx),
            Err(error) => {
                self.error = format!("Session timeout not changed: {error}");
                self.status.clear();
                self.notify_folder_dialog(cx);
                cx.notify();
            }
        }
    }

    fn save_timeout(
        &mut self,
        timeout: Result<session_timeout::Timeout>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if timeout
            .as_ref()
            .is_ok_and(|timeout| *timeout == self.timeout.applied)
        {
            if self.error.starts_with("Session timeout not changed:") {
                self.error.clear();
                self.notify_folder_dialog(cx);
                cx.notify();
            }
            return;
        }
        let result = (|| {
            anyhow::ensure!(
                self.opened && !self.remote && self.job.is_none(),
                "Session timeout changes are available for an unlocked local vault"
            );
            let account = self
                .backend
                .as_ref()
                .context("Vault is unavailable")?
                .active_account()?;
            anyhow::ensure!(
                matches!(account, ActiveAccount::Local {}),
                "Server session policy settings are not available yet"
            );
            let timeout = timeout?;
            session_timeout::save(&self.path, &account, timeout)?;
            Ok(timeout)
        })();
        match result {
            Ok(timeout) => {
                self.timeout.applied = timeout;
                self.last_input = Instant::now();
                self.error.clear();
                self.status = "Session timeout saved on this device.".into();
            }
            Err(error) => {
                self.status.clear();
                self.error = format!("Session timeout was not saved: {error:#}");
                self.reset_timeout(self.timeout.applied, window, cx);
            }
        }
        self.notify_folder_dialog(cx);
        cx.notify();
    }

    fn generated_history_backend(&self) -> Result<&DesktopVault> {
        anyhow::ensure!(
            self.opened && self.job.is_none() && self.generated_history_body.is_some(),
            "Unlock the vault to view generator history"
        );
        let backend = self.backend.as_ref().context("Vault is unavailable")?;
        anyhow::ensure!(
            self.generated_history_account.as_ref() == Some(&backend.active_account()?),
            "The account changed; reopen generator history"
        );
        Ok(backend)
    }

    fn open_generated_history(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.opened
            || self.job.is_some()
            || self.generated_history_body.is_some()
            || self.ssh_dialog_open
            || self.history_dialog_body.is_some()
            || self.settings_dialog_body.is_some()
            || self.login_approval_body.is_some()
            || self.transfer_dialog_body.is_some()
            || self.reprompt_dialog_body.is_some()
            || self.folder_dialog.is_some()
            || self.custom_field_dialog.is_some()
            || self.item_batch.is_some()
            || self.uri_match_confirmation.is_some()
            || self.archive_confirmation.is_some()
            || self.delete_confirmation.is_some()
        {
            return;
        }
        if self.generator_draft.is_none() && !self.navigate(cx) {
            cx.notify();
            return;
        }
        let account = match self
            .backend
            .as_ref()
            .context("Vault is unavailable")
            .and_then(DesktopVault::active_account)
        {
            Ok(account) => account,
            Err(error) => {
                self.error = format!("{error:#}");
                cx.notify();
                return;
            }
        };
        self.generated_history_account = Some(account);
        self.generated_history_confirm = false;
        self.generated_history_generation = self.generated_history_generation.wrapping_add(1);
        let generation = self.generated_history_generation;
        self.error.clear();
        self.status.clear();
        let owner = cx.entity().downgrade();
        let body = cx.new(|_| GeneratedHistoryDialogBody {
            owner: owner.clone(),
        });
        self.generated_history_body = Some(body.clone());
        window.open_dialog(cx, move |dialog, _, _| {
            let close = owner.clone();
            dialog
                .title("Generator history")
                .w(px(680.))
                .keyboard(false)
                .child(body.clone())
                .on_close(move |_, window, cx| {
                    let restore = close.clone();
                    if let Err(error) = close.update(cx, |this, cx| {
                        if this.generated_history_generation != generation {
                            return;
                        }
                        this.finish_generated_history(window, cx);
                    }) {
                        eprintln!("Generator history view closed: {error}");
                    }
                    window.defer(cx, move |window, cx| {
                        if let Err(error) = restore.update(cx, |this, _| {
                            if this.opened
                                && this.generated_history_body.is_none()
                                && this.generated_history_generation == generation.wrapping_add(1)
                            {
                                this.focus_after_generated_history(window);
                            }
                        }) {
                            eprintln!("Generator history focus could not be restored: {error}");
                        }
                    });
                })
                .footer(|_, _, _, _| Vec::<gpui::AnyElement>::new())
        });
        self.generated_history_focus.focus(window);
        cx.notify();
    }

    fn focus_after_generated_history(&self, window: &mut Window) {
        if let Some(draft) = &self.generator_draft {
            draft.focus.focus(window);
        } else {
            self.details_focus.focus(window);
        }
    }

    fn finish_generated_history(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.generated_history_body = None;
        self.generated_history_account = None;
        self.generated_history_confirm = false;
        self.generated_history_generation = self.generated_history_generation.wrapping_add(1);
        self.focus_after_generated_history(window);
        cx.notify();
    }

    fn close_generated_history(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.generated_history_confirm {
            return;
        }
        if self.generated_history_body.take().is_some() {
            window.close_dialog(cx);
        }
        self.finish_generated_history(window, cx);
    }

    fn copy_generated_history(
        &mut self,
        index: usize,
        fingerprint: [u8; 32],
        generation: u64,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if generation != self.generated_history_generation || self.generated_history_confirm {
            return;
        }
        let result = (|| -> Result<Zeroizing<String>> {
            let mut entry = self
                .generated_history_backend()?
                .generator_history()?
                .into_iter()
                .nth(index)
                .context("Generator history entry no longer exists")?;
            anyhow::ensure!(
                entry.fingerprint() == fingerprint,
                "Generator history changed; select the entry again"
            );
            Ok(Zeroizing::new(std::mem::take(&mut entry.credential)))
        })();
        match result {
            Ok(value) => {
                self.copy_to_clipboard(value, window, cx);
                self.error.clear();
                self.status = "Generated credential copied.".into();
            }
            Err(error) => {
                self.status.clear();
                self.error = format!("{error:#}");
            }
        }
        self.notify_folder_dialog(cx);
        cx.notify();
    }

    fn clear_generated_history(&mut self, generation: u64, cx: &mut Context<Self>) -> bool {
        if generation != self.generated_history_generation
            || !self.generated_history_confirm
            || self.generated_history_body.is_none()
            || !self.opened
            || self.job.is_some()
        {
            return false;
        }
        match self
            .generated_history_backend()
            .and_then(DesktopVault::clear_generator_history)
        {
            Ok(()) => {
                self.error.clear();
                self.generator_history_error.clear();
                self.status = "Generator history cleared.".into();
            }
            Err(error) => {
                self.status.clear();
                self.error = format!("History could not be cleared: {error:#}");
            }
        }
        self.generated_history_confirm = false;
        self.notify_folder_dialog(cx);
        cx.notify();
        true
    }

    fn request_clear_generated_history(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.generated_history_confirm {
            return;
        }
        match self
            .generated_history_backend()
            .and_then(DesktopVault::generator_history)
        {
            Ok(rows) if rows.is_empty() => return,
            Err(error) => {
                self.error = format!("{error:#}");
                self.notify_folder_dialog(cx);
                return;
            }
            _ => {}
        }
        self.generated_history_confirm = true;
        let generation = self.generated_history_generation;
        let owner = cx.entity().downgrade();
        window.open_dialog(cx,move|dialog,_,_| {
            let accept=owner.clone();let cancel=owner.clone();let close=owner.clone();
            dialog.title("Clear generator history?").confirm().w(px(520.))
                .button_props(DialogButtonProps::default().ok_text("Clear history").cancel_text("Cancel"))
                .child("All generated credentials in this account's history on this device will be removed. This cannot be undone.")
                .on_ok(move|_,_,cx|match accept.update(cx,|this,cx|this.clear_generated_history(generation,cx)){Ok(close)=>close,Err(error)=>{eprintln!("Generator history confirmation closed: {error}");false}})
                .on_cancel(move|_,_,cx|cancel.update(cx,|this,cx| {
                    if this.generated_history_generation!=generation||!this.generated_history_confirm{return false;}
                    this.generated_history_confirm=false;cx.notify();true
                }).unwrap_or_else(|error|{eprintln!("Generator history cancellation closed: {error}");false}))
                .on_close(move|_,window,cx| {
                    let restore=close.clone();
                    if let Err(error)=close.update(cx,|this,cx| {if this.generated_history_generation==generation{this.generated_history_confirm=false;this.notify_folder_dialog(cx);}}){eprintln!("Generator history confirmation closed: {error}");}
                    window.defer(cx,move|window,cx| {
                        if let Err(error)=restore.update(cx,|this,_| {
                            if this.opened&&this.generated_history_generation==generation&&this.generated_history_body.is_some(){this.generated_history_focus.focus(window);}
                        }){eprintln!("Generator history focus could not be restored: {error}");}
                    });
                })
        });
        cx.notify();
    }

    fn generated_history_view(&self, window: &Window, cx: &mut Context<Self>) -> impl IntoElement {
        let result = self
            .generated_history_backend()
            .and_then(DesktopVault::generator_history);
        let can_clear =
            result.as_ref().is_ok_and(|rows| !rows.is_empty()) && !self.generated_history_confirm;
        let generation = self.generated_history_generation;
        let content = match result {
            Ok(rows) if rows.is_empty() => div()
                .p_6()
                .flex()
                .flex_col()
                .gap_2()
                .child("Nothing to show")
                .child(
                    div()
                        .text_color(rgb(MUTED))
                        .child("Nothing generated recently."),
                )
                .into_any_element(),
            Ok(rows) => div()
                .flex()
                .flex_col()
                .gap_2()
                .children(
                    rows.into_iter()
                        .enumerate()
                        .filter(|(_, row)| !row.credential.is_empty())
                        .map(|(index, row)| {
                            let highlights = row
                                .credential
                                .char_indices()
                                .filter_map(|(offset, ch)| {
                                    use harbor_vault::password_display::{Tone, tone};
                                    let color = match tone(ch) {
                                        Tone::Main => return None,
                                        Tone::Number => design::BRAND,
                                        Tone::Special => 0xcb263a,
                                    };
                                    Some((
                                        offset..offset + ch.len_utf8(),
                                        gpui::HighlightStyle {
                                            color: Some(rgb(color).into()),
                                            ..Default::default()
                                        },
                                    ))
                                })
                                .collect::<Vec<_>>();
                            let date = chrono::DateTime::from_timestamp_millis(row.generation_date)
                                .expect("Backend validates history dates")
                                .with_timezone(&chrono::Local)
                                .format("%b %e, %Y, %I:%M:%S %p")
                                .to_string();
                            let fingerprint = row.fingerprint();
                            div()
                                .flex()
                                .gap_3()
                                .p_3()
                                .rounded_md()
                                .border_1()
                                .border_color(rgb(LINE))
                                .bg(rgb(0xffffff))
                                .child(
                                    div()
                                        .flex_1()
                                        .min_w_0()
                                        .flex()
                                        .flex_col()
                                        .gap_1()
                                        .child(
                                            div().font_family("Consolas").child(
                                                gpui::StyledText::new(row.credential.clone())
                                                    .with_highlights(highlights),
                                            ),
                                        )
                                        .child(div().text_sm().text_color(rgb(MUTED)).child(date)),
                                )
                                .child(
                                    action(
                                        SharedString::from(format!(
                                            "copy-generated-history-{index}"
                                        )),
                                        row.copy_label(),
                                    )
                                    .on_click(cx.listener(
                                        move |this, _, window, cx| {
                                            this.copy_generated_history(
                                                index,
                                                fingerprint,
                                                generation,
                                                window,
                                                cx,
                                            )
                                        },
                                    )),
                                )
                        }),
                )
                .into_any_element(),
            Err(error) => div()
                .text_color(rgb(0xa13333))
                .child(format!("Generator history is unavailable: {error:#}"))
                .into_any_element(),
        };
        div()
            .key_context("HarborGeneratedHistory")
            .track_focus(&self.generated_history_focus)
            .on_action(cx.listener(|this, _: &CloseGeneratedHistory, window, cx| {
                this.close_generated_history(window, cx);
                cx.stop_propagation();
            }))
            .flex()
            .flex_col()
            .gap_4()
            .child(
                div()
                    .id("generated-history-scroll")
                    .max_h((window.viewport_size().height - px(300.)).max(px(160.)))
                    .overflow_y_scroll()
                    .child(content),
            )
            .when(!self.error.is_empty(), |el| {
                el.child(div().text_color(rgb(0xa13333)).child(self.error.clone()))
            })
            .when(!self.generator_history_error.is_empty(), |el| {
                el.child(
                    div()
                        .text_color(rgb(0xa13333))
                        .child(self.generator_history_error.clone()),
                )
            })
            .when(!self.status.is_empty(), |el| {
                el.child(div().text_color(rgb(MUTED)).child(self.status.clone()))
            })
            .child(
                primary_action("clear-generated-history", "Clear history")
                    .disabled(!can_clear)
                    .on_click(cx.listener(|this, _, window, cx| {
                        this.request_clear_generated_history(window, cx)
                    })),
            )
    }

    fn open_password_history(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.opened || self.ssh_dialog_open || !self.navigate(cx) {
            return;
        }
        let Some(id) = self.selected.clone() else {
            return;
        };
        if let Err(error) = self
            .backend
            .as_ref()
            .context("Unlock the vault first")
            .and_then(|backend| backend.password_history(&id))
        {
            self.error = format!("{error:#}");
            cx.notify();
            return;
        }
        self.history_item = Some(id);
        self.error.clear();
        self.status.clear();
        let owner = cx.entity().downgrade();
        let body = cx.new(|_| PasswordHistoryDialogBody {
            owner: owner.clone(),
        });
        self.history_dialog_body = Some(body.clone());
        window.open_dialog(cx, move |dialog, _, _| {
            let close = owner.clone();
            dialog
                .title("Password history")
                .w(px(680.))
                .keyboard(false)
                .child(body.clone())
                .on_close(move |_, window, cx| {
                    if let Err(error) = close.update(cx, |this, cx| {
                        this.history_dialog_body = None;
                        this.history_item = None;
                        this.details_focus.focus(window);
                        cx.notify();
                    }) {
                        eprintln!("Password history view closed: {error}");
                    }
                })
                .footer(|_, _, _, _| Vec::<gpui::AnyElement>::new())
        });
        self.history_focus.focus(window);
        cx.notify();
    }

    fn close_password_history(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.history_item = None;
        if self.history_dialog_body.take().is_some() {
            window.close_dialog(cx);
        }
        self.details_focus.focus(window);
        cx.notify();
    }

    fn copy_password_history(&mut self, index: usize, window: &mut Window, cx: &mut Context<Self>) {
        if self.job.is_some() || !self.opened || self.history_dialog_body.is_none() {
            return;
        }
        let value = (|| -> Result<Zeroizing<String>> {
            let id = self
                .history_item
                .as_deref()
                .context("Password history is closed")?;
            anyhow::ensure!(
                self.selected.as_deref() == Some(id),
                "Select the original item before copying history"
            );
            self.backend
                .as_ref()
                .context("Unlock the vault first")?
                .password_history(id)?
                .into_iter()
                .nth(index)
                .map(|entry| entry.password)
                .context("Password history entry no longer exists")
        })();
        match value {
            Ok(value) => {
                self.copy_to_clipboard(value, window, cx);
                self.error.clear();
                self.status = "Password copied.".into();
            }
            Err(error) => {
                self.status.clear();
                self.error = format!("{error:#}");
            }
        }
        self.notify_folder_dialog(cx);
        cx.notify();
    }

    fn password_history_view(&self, window: &Window, cx: &mut Context<Self>) -> impl IntoElement {
        let result = (|| -> Result<Vec<harbor_vault::password_history::Entry>> {
            let id = self
                .history_item
                .as_deref()
                .context("Password history is closed")?;
            anyhow::ensure!(
                self.opened && self.job.is_none() && self.selected.as_deref() == Some(id),
                "Unlock and select the item to view history"
            );
            self.backend
                .as_ref()
                .context("Unlock the vault first")?
                .password_history(id)
        })();
        let rows = match result {
            Ok(rows) if rows.is_empty() => div()
                .p_4()
                .text_color(rgb(MUTED))
                .child("No passwords in this list.")
                .into_any_element(),
            Ok(rows) => div()
                .flex()
                .flex_col()
                .gap_2()
                .children(rows.into_iter().enumerate().map(|(index, row)| {
                    let highlights = row
                        .password
                        .char_indices()
                        .filter_map(|(offset, ch)| {
                            use harbor_vault::password_display::{Tone, tone};
                            let color = match tone(ch) {
                                Tone::Main => return None,
                                Tone::Number => design::BRAND,
                                Tone::Special => 0xcb263a,
                            };
                            Some((
                                offset..offset + ch.len_utf8(),
                                gpui::HighlightStyle {
                                    color: Some(rgb(color).into()),
                                    ..Default::default()
                                },
                            ))
                        })
                        .collect::<Vec<_>>();
                    let date = row
                        .last_used
                        .map(|at| {
                            at.with_timezone(&chrono::Local)
                                .format("%b %e, %Y, %I:%M:%S %p")
                                .to_string()
                        })
                        .unwrap_or_default();
                    div()
                        .flex()
                        .gap_3()
                        .p_3()
                        .rounded_md()
                        .border_1()
                        .border_color(rgb(LINE))
                        .bg(rgb(0xffffff))
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .flex()
                                .flex_col()
                                .gap_1()
                                .child(
                                    div().font_family("Consolas").child(
                                        gpui::StyledText::new(row.password.to_string())
                                            .with_highlights(highlights),
                                    ),
                                )
                                .child(div().text_sm().text_color(rgb(MUTED)).child(date)),
                        )
                        .child(
                            action(
                                SharedString::from(format!("copy-history-{index}")),
                                "Copy password",
                            )
                            .on_click(cx.listener(
                                move |this, _, window, cx| {
                                    this.copy_password_history(index, window, cx)
                                },
                            )),
                        )
                }))
                .into_any_element(),
            Err(error) => div()
                .text_color(rgb(0xa13333))
                .child(format!("{error:#}"))
                .into_any_element(),
        };
        div()
            .key_context("HarborPasswordHistory")
            .track_focus(&self.history_focus)
            .on_action(cx.listener(|this, _: &ClosePasswordHistory, window, cx| {
                this.close_password_history(window, cx);
                cx.stop_propagation();
            }))
            .flex()
            .flex_col()
            .gap_4()
            .child(
                div()
                    .id("password-history-scroll")
                    .max_h((window.viewport_size().height - px(300.)).max(px(160.)))
                    .overflow_y_scroll()
                    .child(rows),
            )
            .when(!self.error.is_empty(), |el| {
                el.child(div().text_color(rgb(0xa13333)).child(self.error.clone()))
            })
            .when(!self.status.is_empty(), |el| {
                el.child(div().text_color(rgb(MUTED)).child(self.status.clone()))
            })
            .child(primary_action("close-password-history", "Close").on_click(
                cx.listener(|this, _, window, cx| this.close_password_history(window, cx)),
            ))
    }

    fn open_settings(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.opened
            || self.generated_history_body.is_some()
            || self.history_dialog_body.is_some()
            || self.job.is_some()
            || self.settings_dialog_body.is_some()
            || self.login_approval_body.is_some()
            || self.transfer_dialog_body.is_some()
            || self.reprompt_dialog_body.is_some()
            || self.generator_draft.is_some()
            || self.folder_dialog.is_some()
            || self.item_batch.is_some()
            || self.uri_match_confirmation.is_some()
            || self.ssh_dialog_open
            || self.archive_confirmation.is_some()
            || self.delete_confirmation.is_some()
        {
            return;
        }
        if self.editor.as_ref().is_some_and(|editor| editor.dirty(cx)) {
            self.error = "Save your changes or choose Cancel before opening Settings.".into();
            cx.notify();
            return;
        }
        self.settings_tab = 0;
        self.error.clear();
        self.status.clear();
        let owner = cx.entity().downgrade();
        let body = cx.new(|_| SettingsDialogBody {
            owner: owner.clone(),
        });
        self.settings_dialog_body = Some(body.clone());
        let title = if self.remote {
            format!("Settings · {}", self.email.read(cx).value())
        } else {
            "Settings · This device".into()
        };
        window.open_dialog(cx, move |dialog, _, _| {
            let close = owner.clone();
            dialog
                .title(title.clone())
                .w(px(820.))
                .keyboard(false)
                .child(body.clone())
                .on_close(move |_, _, cx| {
                    if let Err(error) = close.update(cx, |this, cx| {
                        this.settings_dialog_body = None;
                        cx.notify();
                    }) {
                        eprintln!("Settings view closed: {error}");
                    }
                })
                .footer(|_, _, _, _| Vec::<gpui::AnyElement>::new())
        });
        self.settings_focus.focus(window);
        cx.notify();
    }

    fn reset_transfer_password(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.transfer_subscriptions.clear();
        self.transfer_password_visible = false;
        self.transfer_password = input(window, cx, "Master password", true);
        self.transfer_file_password = input(window, cx, "File password", true);
        self.transfer_file_confirm = input(window, cx, "Confirm file password", true);
        self.transfer_file_visible = false;
        if self.transfer_mode.is_some() {
            self.transfer_subscriptions = [
                self.transfer_password.clone(),
                self.transfer_file_password.clone(),
                self.transfer_file_confirm.clone(),
            ]
            .into_iter()
            .map(|field| {
                cx.subscribe_in(&field, window, |this, state, event, window, cx| {
                    if this.transfer_mode.is_none() {
                        return;
                    }
                    if matches!(event, InputEvent::PressEnter { .. })
                        && state.read(cx).focus_handle(cx).is_focused(window)
                    {
                        this.submit_transfer(window, cx);
                    } else if matches!(event, InputEvent::Change)
                        && this.job.is_none()
                        && this.transfer_picker.is_none()
                    {
                        this.error.clear();
                        this.notify_folder_dialog(cx);
                    }
                })
            })
            .collect();
        }
    }

    fn open_transfer(&mut self, mode: TransferMode, window: &mut Window, cx: &mut Context<Self>) {
        if !self.opened
            || (self.remote && mode == TransferMode::Import)
            || self.ssh_dialog_open
            || !self.navigate(cx)
        {
            return;
        }
        self.transfer_generation = self.transfer_generation.wrapping_add(1);
        self.transfer_mode = Some(mode);
        self.transfer_format.update(cx, |state, cx| {
            state.set_selected_value(&vault_transfer::TransferFormat::Json, window, cx)
        });
        self.transfer_path = None;
        self.status.clear();
        self.reset_transfer_password(window, cx);
        let owner = cx.entity().downgrade();
        let body = cx.new(|_| TransferDialogBody { owner });
        self.transfer_dialog_body = Some(body.clone());
        window.open_dialog(cx, move |dialog, _, _| {
            dialog
                .title(mode.title())
                .w(px(680.))
                .keyboard(false)
                .overlay_closable(false)
                .close_button(false)
                .child(body.clone())
                .footer(|_, _, _, _| Vec::<gpui::AnyElement>::new())
        });
        if mode == TransferMode::Export {
            self.transfer_password
                .update(cx, |state, cx| state.focus(window, cx));
        } else {
            self.transfer_focus.focus(window);
        }
        cx.notify();
    }

    fn finish_transfer(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.transfer_generation = self.transfer_generation.wrapping_add(1);
        self.transfer_picker = None;
        self.transfer_mode = None;
        self.transfer_path = None;
        self.reset_transfer_password(window, cx);
        if self.transfer_dialog_body.take().is_some() {
            window.close_dialog(cx);
        }
        self.details_focus.focus(window);
        cx.notify();
    }

    fn cancel_transfer(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(control) = self.job.as_ref().and_then(|job| job.transfer.as_ref())
            && !control.cancel()
        {
            self.status = "The file operation is finishing. Please wait.".into();
            self.notify_folder_dialog(cx);
            return;
        }
        self.finish_transfer(window, cx);
        self.error.clear();
        self.status = "File operation cancelled.".into();
    }

    fn choose_import_file(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.transfer_mode != Some(TransferMode::Import)
            || self.job.is_some()
            || self.transfer_picker.is_some()
        {
            return;
        }
        let format = self
            .transfer_format
            .read(cx)
            .selected_value()
            .copied()
            .unwrap_or_default();
        let receiver = cx.prompt_for_paths(gpui::PathPromptOptions {
            files: true,
            directories: false,
            multiple: false,
            prompt: Some(format!("Choose Bitwarden {}", format.extension().to_uppercase()).into()),
        });
        self.await_transfer_picker(
            TransferMode::Import,
            format,
            async move {
                let paths = receiver
                    .await
                    .context("File picker closed unexpectedly")??;
                match paths {
                    Some(mut paths) => {
                        anyhow::ensure!(paths.len() == 1, "Choose one import file");
                        Ok(paths.pop())
                    }
                    None => Ok(None),
                }
            },
            TransferPasswords::default(),
            window,
            cx,
        );
    }

    fn await_transfer_picker(
        &mut self,
        mode: TransferMode,
        format: vault_transfer::TransferFormat,
        selection: impl std::future::Future<Output = Result<Option<PathBuf>>> + 'static,
        passwords: TransferPasswords,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let generation = self.transfer_generation;
        self.error.clear();
        self.status.clear();
        self.transfer_picker = Some(cx.spawn_in(window, async move |weak, cx| {
            let result = selection.await;
            if let Err(error) = weak.update_in(cx, move |this, window, cx| {
                if this.transfer_generation != generation
                    || this.transfer_mode != Some(mode)
                    || !this.opened
                    || (this.remote && mode == TransferMode::Import)
                    || this.job.is_some()
                {
                    return;
                }
                this.transfer_picker = None;
                match result {
                    Ok(Some(path)) if mode == TransferMode::Import => {
                        if this.transfer_format.read(cx).selected_value() == Some(&format) {
                            this.transfer_path = Some(path);
                        } else {
                            this.error =
                                "File format changed. Choose the import file again.".into();
                        }
                    }
                    Ok(Some(path)) => this.start_transfer(mode, format, path, passwords, cx),
                    Ok(None) => this.status = "File selection cancelled.".into(),
                    Err(error) => this.error = format!("{error:#}"),
                }
                if mode == TransferMode::Export && this.job.is_none() {
                    this.transfer_password
                        .update(cx, |state, cx| state.focus(window, cx));
                } else {
                    this.transfer_focus.focus(window);
                }
                this.notify_folder_dialog(cx);
                cx.notify();
            }) {
                eprintln!("File picker result discarded: {error}");
            }
        }));
        self.notify_folder_dialog(cx);
        cx.notify();
    }

    fn submit_transfer(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.opened
            || (self.remote && self.transfer_mode == Some(TransferMode::Import))
            || self.transfer_mode.is_none()
            || self.job.is_some()
            || self.transfer_picker.is_some()
        {
            return;
        }
        if self.transfer_mode == Some(TransferMode::Export)
            && let Some(error) = self
                .backend
                .as_ref()
                .and_then(|backend| backend.can_export_personal().err())
        {
            self.error = format!("{error:#}");
            self.notify_folder_dialog(cx);
            return;
        }
        let format = self
            .transfer_format
            .read(cx)
            .selected_value()
            .copied()
            .unwrap_or_default();
        let file_password =
            Zeroizing::new(self.transfer_file_password.read(cx).value().to_string());
        if format == vault_transfer::TransferFormat::PasswordProtectedJson {
            if file_password.is_empty() {
                self.error = "Enter a file password.".into();
                self.transfer_file_password
                    .update(cx, |state, cx| state.focus(window, cx));
                self.notify_folder_dialog(cx);
                return;
            }
            if self.transfer_mode == Some(TransferMode::Export)
                && file_password.as_str() != self.transfer_file_confirm.read(cx).value().as_ref()
            {
                self.error = "File passwords do not match.".into();
                self.transfer_file_confirm
                    .update(cx, |state, cx| state.focus(window, cx));
                self.notify_folder_dialog(cx);
                return;
            }
        }
        match self.transfer_mode {
            Some(TransferMode::Import) => {
                let Some(path) = self.transfer_path.clone() else {
                    self.error = "Choose a Bitwarden file first.".into();
                    self.notify_folder_dialog(cx);
                    return;
                };
                self.reset_transfer_password(window, cx);
                self.start_transfer(
                    TransferMode::Import,
                    format,
                    path,
                    TransferPasswords {
                        master: Zeroizing::new(String::new()),
                        file: file_password,
                    },
                    cx,
                );
            }
            Some(TransferMode::Export) => {
                let format = self
                    .transfer_format
                    .read(cx)
                    .selected_value()
                    .copied()
                    .unwrap_or_default();
                let password = Zeroizing::new(self.transfer_password.read(cx).value().to_string());
                if password.is_empty() {
                    self.error = "Enter your master password.".into();
                    self.transfer_password
                        .update(cx, |state, cx| state.focus(window, cx));
                    self.notify_folder_dialog(cx);
                    return;
                }
                self.reset_transfer_password(window, cx);
                let directory = self
                    .path
                    .parent()
                    .unwrap_or_else(|| std::path::Path::new("."));
                let name = format!(
                    "bitwarden{}_export_{}.{}",
                    if format == vault_transfer::TransferFormat::PasswordProtectedJson {
                        "_encrypted"
                    } else {
                        ""
                    },
                    chrono::Utc::now().format("%Y%m%d%H%M%S"),
                    format.extension()
                );
                let receiver = cx.prompt_for_new_path(directory, Some(&name));
                self.await_transfer_picker(
                    TransferMode::Export,
                    format,
                    async move { receiver.await.context("File picker closed unexpectedly")? },
                    TransferPasswords {
                        master: password,
                        file: file_password,
                    },
                    window,
                    cx,
                );
            }
            None => {}
        }
    }

    fn start_transfer(
        &mut self,
        mode: TransferMode,
        format: vault_transfer::TransferFormat,
        path: PathBuf,
        passwords: TransferPasswords,
        cx: &mut Context<Self>,
    ) {
        let control = std::sync::Arc::new(vault_transfer::TransferControl::default());
        let worker = control.clone();
        self.start_job_result(
            if mode == TransferMode::Import {
                JobKind::Import
            } else {
                JobKind::Export
            },
            Some(control),
            move |backend| {
                worker.check()?;
                let summary = if mode == TransferMode::Import {
                    use std::io::Read;
                    let info = std::fs::metadata(&path)
                        .context("Cannot inspect the selected import file")?;
                    anyhow::ensure!(info.is_file(), "Choose a regular import file");
                    anyhow::ensure!(
                        info.len() <= vault_transfer::MAX_BYTES as u64,
                        "Import file exceeds 32 MiB"
                    );
                    let mut bytes = Zeroizing::new(Vec::new());
                    std::fs::File::open(path)
                        .context("Cannot open the selected import file")?
                        .take(vault_transfer::MAX_BYTES as u64 + 1)
                        .read_to_end(&mut bytes)?;
                    backend.import_password_controlled(&bytes, format, &passwords.file, &worker)?
                } else {
                    backend.export_password_controlled(
                        &path,
                        &passwords.master,
                        format,
                        &passwords.file,
                        &worker,
                    )?
                };
                Ok(Some(summary))
            },
            cx,
        );
    }

    fn toggle_transfer_file_password(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.job.is_some() || self.transfer_picker.is_some() {
            return;
        }
        self.transfer_file_visible = !self.transfer_file_visible;
        for state in [&self.transfer_file_password, &self.transfer_file_confirm] {
            state.update(cx, |state, cx| {
                state.set_masked(!self.transfer_file_visible, window, cx)
            });
        }
        self.notify_folder_dialog(cx);
    }

    fn transfer_view(&self, window: &Window, cx: &mut Context<Self>) -> impl IntoElement {
        let mode = self.transfer_mode.unwrap_or(TransferMode::Import);
        let busy = self.job.is_some() || self.transfer_picker.is_some();
        let committing = self
            .job
            .as_ref()
            .and_then(|job| job.transfer.as_ref())
            .is_some_and(|control| control.is_committed());
        let csv = self.transfer_format.read(cx).selected_value()
            == Some(&vault_transfer::TransferFormat::Csv);
        let protected = self.transfer_format.read(cx).selected_value()
            == Some(&vault_transfer::TransferFormat::PasswordProtectedJson);
        let export_error = (mode == TransferMode::Export)
            .then(|| {
                self.backend
                    .as_ref()
                    .and_then(|backend| backend.can_export_personal().err())
                    .map(|error| format!("{error:#}"))
            })
            .flatten();
        let excluded = self
            .backend
            .as_ref()
            .map_or(0, DesktopVault::export_excluded_count);
        let file = self
            .transfer_path
            .as_ref()
            .and_then(|path| path.file_name())
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_else(|| "No file selected".into());
        let form=div().flex().flex_col().gap_4()
            .child(detail(if mode==TransferMode::Import{"IMPORT TO"}else{"EXPORT FROM"},if self.remote {"My vault · Server account"}else{"My vault · This device"}.into()))
            .when_some(export_error.clone(),|el,error|el.child(div().text_color(rgb(0xa13333)).child(error)))
            .child(div().flex().flex_col().gap_2()
                .child(div().text_sm().child("File format").on_mouse_down(gpui::MouseButton::Left, {
                    let state=self.transfer_format.clone(); move |_,window,cx| state.update(cx,|state,cx|state.focus(window,cx))
                }))
                .child(Select::new(&self.transfer_format).w_full().disabled(busy)))
            .when(protected,|el|el
                .child(field_with_input("File password",&self.transfer_file_password,Input::new(&self.transfer_file_password).disabled(busy).suffix(
                    visibility_button("transfer-file-password-visibility".into(),self.transfer_file_visible,busy,"Toggle file password visibility".into())
                        .on_click(cx.listener(|this,_,window,cx|this.toggle_transfer_file_password(window,cx))))))
                .when(mode==TransferMode::Export,|el|el.child(field_with_input("Confirm file password",&self.transfer_file_confirm,Input::new(&self.transfer_file_confirm).disabled(busy).suffix(
                    visibility_button("transfer-file-confirm-visibility".into(),self.transfer_file_visible,busy,"Toggle file password visibility".into())
                        .on_click(cx.listener(|this,_,window,cx|this.toggle_transfer_file_password(window,cx)))))))
                .child(div().text_sm().text_color(rgb(MUTED)).child("This is the file password, separate from your vault's master password. Keep it to open this export later.")))
            .when(mode==TransferMode::Import,|el| el
                .when(csv,|el|el.child(div().text_sm().child("Bitwarden CSV imports logins and secure notes. Custom fields are text only. Use JSON for richer vault data. Malformed rows and unsupported protected items are rejected before saving.")))
                .child(div().text_sm().child("Import adds new items. Re-importing a file can create duplicates. Attachments are not imported. Maximum file size: 32 MiB."))
                .child(action("choose-import-file","Choose file").disabled(busy).on_click(cx.listener(|this,_,window,cx|this.choose_import_file(window,cx))))
                .child(div().text_color(rgb(MUTED)).overflow_hidden().text_ellipsis().child(file)))
            .when(mode==TransferMode::Export,|el| el
                .when(excluded>0,|el|el.child(div().text_sm().child(format!("{excluded} personal items are excluded by organization restrictions or limited access."))))
                .when(csv,|el|el.child(div().text_sm().child("CSV includes only logins and secure notes. Other item types, password history and passkeys are omitted. Custom fields become text; URI match settings are not retained. Use JSON to retain more data.")))
                .child(div().p_3().rounded_md().border_1().border_color(rgb(if protected {LINE}else{0xa13333})).text_color(rgb(if protected {INK}else{0xa13333}))
                    .child(if protected {"This export is encrypted with your file password. Attachments are not included."}else{"This file will contain unencrypted passwords and other sensitive information. Store it securely. Attachments are not included."}))
                .child(field_with_input("Master password",&self.transfer_password,Input::new(&self.transfer_password).disabled(busy).suffix(
                    visibility_button("transfer-password-visibility".into(),self.transfer_password_visible,busy,"Toggle master password visibility".into())
                        .on_click(cx.listener(|this,_,window,cx| {
                            if this.job.is_some() || this.transfer_picker.is_some() {return;}
                            this.transfer_password_visible = !this.transfer_password_visible;
                            this.transfer_password.update(cx,|state,cx|state.set_masked(!this.transfer_password_visible,window,cx));
                            this.notify_folder_dialog(cx);
                        })))))
                .child(div().text_sm().text_color(rgb(MUTED)).child("Choose a new file name when saving. Existing files will be kept.")))
            .when(!self.error.is_empty(),|el|el.child(div().text_color(rgb(0xa13333)).child(self.error.clone())))
            .when(!self.status.is_empty(),|el|el.child(div().text_color(rgb(MUTED)).child(self.status.clone())));
        div()
            .key_context("HarborTransfer")
            .track_focus(&self.transfer_focus)
            .on_action(cx.listener(|this, _: &CancelTransfer, window, cx| {
                this.cancel_transfer(window, cx);
                cx.stop_propagation();
            }))
            .flex()
            .flex_col()
            .gap_4()
            .child(
                div()
                    .id("transfer-form-scroll")
                    .max_h((window.viewport_size().height - px(300.)).max(px(160.)))
                    .overflow_y_scroll()
                    .child(form),
            )
            .child(
                div()
                    .flex()
                    .gap_2()
                    .child(
                        primary_action(
                            "submit-transfer",
                            if self.transfer_picker.is_some() {
                                "Choosing file…"
                            } else if self.job.is_some() {
                                "Working…"
                            } else if mode == TransferMode::Import {
                                "Import data"
                            } else {
                                "Export vault"
                            },
                        )
                        .disabled(busy || export_error.is_some())
                        .on_click(
                            cx.listener(|this, _, window, cx| this.submit_transfer(window, cx)),
                        ),
                    )
                    .child(
                        action("cancel-transfer", "Cancel")
                            .disabled(committing)
                            .on_click(
                                cx.listener(|this, _, window, cx| this.cancel_transfer(window, cx)),
                            ),
                    ),
            )
    }

    fn close_settings(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        #[cfg(target_os = "windows")]
        self.cancel_capture_confirmation(window, cx);
        if self.settings_dialog_body.take().is_some() {
            window.close_dialog(cx);
        }
        cx.notify();
    }

    fn change_settings_tab(&mut self, index: usize, window: &mut Window, cx: &mut Context<Self>) {
        if !self.opened || self.settings_dialog_body.is_none() || index >= 3 {
            return;
        }
        self.settings_tab = index;
        self.settings_focus.focus(window);
        self.notify_folder_dialog(cx);
        cx.notify();
    }

    fn settings_view(&self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let tabs = ["Security", "Account preferences", "App preferences"];
        let panel = div().flex().flex_col().gap_4();
        let panel = match self.settings_tab {
            0 => panel.child(div().text_lg().child("Session timeout"))
                .child(div().flex().flex_col().gap_2()
                    .child(div().text_sm().child("Session timeout").on_mouse_down(gpui::MouseButton::Left,{
                        let state=self.timeout.choice.clone();move |_,window,cx|state.update(cx,|state,cx|state.focus(window,cx))
                    }))
                    .child(Select::new(&self.timeout.choice).w_full().disabled(self.remote || self.job.is_some())))
                .when(self.timeout.custom(cx),|view|view.child(div().flex().gap_4()
                    .child(div().flex_1().min_w_0().child(field("Hours",&self.timeout.hours,self.remote || self.job.is_some())))
                    .child(div().flex_1().min_w_0().child(field("Minutes",&self.timeout.minutes,self.remote || self.job.is_some())))))
                .child(detail("SESSION TIMEOUT ACTION", "Lock · Ctrl / Cmd + L also locks immediately. Automatic timeout waits until the application is no longer focused.".into()))
                .child(detail("STORAGE", if self.remote { "Server account · encrypted local cache and HTTPS sync".into() } else { self.path.display().to_string() }))
                .when(self.remote,|view|view.child(div().text_sm().text_color(rgb(MUTED)).child("Server session controls are not available until organization policies can be evaluated. This account uses 5 minutes.")))
                .child(div().text_sm().text_color(rgb(MUTED)).child("PIN, biometrics, Never, system lock/sleep/restart timeouts and Log out action are not available yet."))
                .when(self.remote, |view| view.child(action("review-login-requests", "Review login requests")
                    .disabled(self.job.is_some()).on_click(cx.listener(|this, _, window, cx| this.load_login_approval(window, cx))))),
            1 => panel.child(div().flex().flex_col().gap_2()
                .child(div().text_sm().child("Clear clipboard").on_mouse_down(gpui::MouseButton::Left, {
                    let state = self.clipboard_choice.clone(); move |_, window, cx| state.update(cx, |state, cx| state.focus(window, cx))
                }))
                .child(Select::new(&self.clipboard_choice).w_full().disabled(self.job.is_some()))
                .child(div().text_sm().text_color(rgb(MUTED)).child("Clear copied values after this interval. Applies to future copies on this device; Lock also clears a value that still belongs to this app.")))
                .child(div().flex().flex_col().gap_2()
                    .child(Checkbox::new("minimize-on-copy").h(px(32.)).items_center().label("Minimize when copying to clipboard").checked(self.minimize_on_copy)
                        .disabled(self.job.is_some()).on_click(cx.listener(|this, checked, window, cx| {
                            this.save_clipboard_options(clipboard::Options { delay: this.clipboard_delay, minimize_on_copy: *checked }, window, cx);
                        })))
                    .child(div().text_sm().text_color(rgb(MUTED)).child("Minimize application when copying an item's data to the clipboard.")))
                .child(self.row_copy_preference(cx)),
            _ => panel.child(div().text_lg().child("SSH agent"))
                .child(detail("STATUS", self.agent_status.clone()))
                .child(action("toggle-ssh", if self.agent.lock().expect("Agent state poisoned").enabled { "Disable SSH agent" } else { "Enable SSH agent" })
                    .disabled(self.job.is_some()).on_click(cx.listener(|this, _, _, cx| {
                        let enabled = this.agent.lock().expect("Agent state poisoned").enabled; this.set_agent_enabled(!enabled, cx);
                    })))
                .child(detail("AGENT ENDPOINT", agent::endpoint()))
                .child("Ed25519 · ask before every signature · 60 second approval window. Lock or a vault operation removes keys and cancels pending approvals.")
                .child(detail("DESKTOP WINDOW", "Restore the last monitor, position and size. If that monitor is unavailable, return to a visible position on the primary display.".into()))
                .child(div().text_sm().text_color(rgb(MUTED)).child("Forwarding, remembered approval, process identification, OS passkey, theme, language and background settings are not available yet.")),
        };
        #[cfg(target_os = "windows")]
        let panel = panel.when(self.settings_tab == 2, |panel| {
            panel.child(self.capture_settings(cx))
        });
        div()
            .key_context("HarborSettings")
            .flex()
            .flex_col()
            .gap_4()
            .on_action(cx.listener(|this, _: &CancelSettings, window, cx| {
                this.close_settings(window, cx);
                cx.stop_propagation();
            }))
            .child(
                div()
                    .id("settings-tabs-focus")
                    .track_focus(&self.settings_focus)
                    .border_1()
                    .border_color(if self.settings_focus.is_focused(window) {
                        rgb(design::NAV_SELECTED)
                    } else {
                        rgb(0xffffff)
                    })
                    .rounded_md()
                    .on_key_down(cx.listener(|this, event: &gpui::KeyDownEvent, window, cx| {
                        if event.keystroke.modifiers != gpui::Modifiers::default() || event.is_held
                        {
                            return;
                        }
                        let index = match event.keystroke.key.as_str() {
                            "right" | "down" => (this.settings_tab + 1) % 3,
                            "left" | "up" => (this.settings_tab + 2) % 3,
                            "home" => 0,
                            "end" => 2,
                            "space" | "enter" => this.settings_tab,
                            _ => return,
                        };
                        cx.stop_propagation();
                        this.change_settings_tab(index, window, cx);
                    }))
                    .child(
                        TabBar::new("settings-tabs")
                            .underline()
                            .selected_index(self.settings_tab)
                            .children(tabs.into_iter().map(|label| Tab::new().label(label)))
                            .on_click(cx.listener(|this, index, window, cx| {
                                this.change_settings_tab(*index, window, cx)
                            })),
                    ),
            )
            .child(
                div()
                    .id("settings-panel-scroll")
                    .max_h((window.viewport_size().height - px(340.)).max(px(160.)))
                    .overflow_y_scroll()
                    .child(panel),
            )
            .when(!self.error.is_empty(), |view| {
                view.child(
                    div()
                        .text_sm()
                        .text_color(rgb(0xb91c1c))
                        .child(self.error.clone()),
                )
            })
            .when(!self.status.is_empty(), |view| {
                view.child(
                    div()
                        .text_sm()
                        .text_color(rgb(MUTED))
                        .child(self.status.clone()),
                )
            })
            .child(
                div().flex().justify_end().child(
                    action("close-settings", "Close").on_click(
                        cx.listener(|this, _, window, cx| this.close_settings(window, cx)),
                    ),
                ),
            )
    }

    fn tools(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let card = div()
            .max_w(px(680.))
            .w_full()
            .p_6()
            .bg(rgb(0xffffff))
            .border_1()
            .border_color(rgb(LINE))
            .rounded_xl()
            .flex()
            .flex_col()
            .gap_4();
        match self.page {
            "Generator" => self.generator_view(cx).into_any_element(),
            _ => card.child(div().text_xl().child("Harbor Vault"))
                .child("An independent native password manager.")
                .child("Interface based on the Bitwarden Desktop design and source components. Inter is licensed under the SIL Open Font License.")
                .child(div().text_color(rgb(MUTED)).child("Manage local and server vaults, organize items, generate passwords, and import or export vault data."))
                .into_any_element(),
        }
    }

    fn open_folder(&mut self, id: &str, window: &mut Window, cx: &mut Context<Self>) {
        if !self.navigate(cx) {
            cx.notify();
            return;
        }
        if self.folders.trail(id).is_none() {
            self.error = "This folder is no longer available. Refresh the folder list.".into();
            cx.notify();
            return;
        }
        self.page = "Vault";
        self.filter = Filter::All;
        self.vault_scope = VaultScope::All;
        self.folder_in_view = Some(id.to_owned());
        self.folder_cards_open = true;
        self.selected_folders.clear();
        self.reset_folder_options(window, cx);
        self.search_debounce = None;
        self.search_query.zeroize();
        self.parsed_search = Default::default();
        self.search
            .update(cx, |state, cx| state.set_value("", window, cx));
        self.select_item(None);
        cx.notify();
    }

    fn folder_header(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let id = self.folder_in_view.clone().unwrap_or_default();
        let trail = self.folders.trail(&id);
        let current = trail
            .as_ref()
            .map(|t| t.current.clone())
            .unwrap_or("Folder unavailable".into());
        let ancestors = trail
            .as_ref()
            .map(|t| {
                t.ancestors
                    .iter()
                    .map(|c| (c.id.clone(), c.name.clone()))
                    .collect::<Vec<_>>()
            })
            .unwrap_or_default();
        let edit = id.clone();
        let delete = id;
        div()
            .flex_1()
            .min_w_0()
            .flex()
            .items_center()
            .flex_wrap()
            .gap_2()
            .child(
                Button::new("folders-root")
                    .ghost()
                    .label("My folders")
                    .text_color(rgb(design::BRAND))
                    .on_click(cx.listener(|this, _, window, cx| {
                        if this.navigate(cx) {
                            this.page = "My folders";
                            this.folder_in_view = None;
                            this.reset_folder_options(window, cx);
                            this.select_item(None);
                            this.folder_search
                                .update(cx, |state, cx| state.set_value("", window, cx));
                        }
                        cx.notify();
                    })),
            )
            .children(
                ancestors
                    .into_iter()
                    .enumerate()
                    .map(|(index, (id, name))| {
                        div().flex().items_center().gap_2().child("/").child(
                            Button::new(SharedString::from(format!("crumb-{index}")))
                                .ghost()
                                .label(name)
                                .text_color(rgb(design::BRAND))
                                .on_click(cx.listener(move |this, _, window, cx| {
                                    this.open_folder(&id, window, cx)
                                })),
                        )
                    }),
            )
            .child("/")
            .child(
                div()
                    .text_xl()
                    .font_weight(gpui::FontWeight::SEMIBOLD)
                    .child(current),
            )
            .when(trail.is_some(), |el| {
                el.child(
                    Button::new("folder-header-edit")
                        .label("Edit folder")
                        .disabled(self.job.is_some())
                        .on_click(cx.listener(move |this, _, window, cx| {
                            this.edit_folder(Some(edit.clone()), window, cx)
                        })),
                )
                .child(
                    Button::new("folder-header-delete")
                        .label("Delete folder")
                        .disabled(self.job.is_some())
                        .on_click(cx.listener(move |this, _, window, cx| {
                            this.confirm_folder_delete(&delete, window, cx)
                        })),
                )
                .child(
                    Button::new("folder-header-add")
                        .label("+ Add folder")
                        .primary()
                        .disabled(self.job.is_some())
                        .on_click(
                            cx.listener(|this, _, window, cx| this.edit_folder(None, window, cx)),
                        ),
                )
            })
    }

    fn toggle_folder_section(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.job.is_some() {
            return;
        }
        self.folder_cards_open = !self.folder_cards_open;
        self.folder_section_focus.focus(window);
        self.folder_reveal_focus = None;
        cx.notify();
    }

    fn toggle_folder_overflow(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.job.is_some() {
            return;
        }
        self.folder_cards_expanded = !self.folder_cards_expanded;
        self.folder_reveal_focus = self
            .folder_cards_expanded
            .then_some(self.folder_card_columns * 3);
        if !self.folder_cards_expanded {
            self.folder_overflow_focus.focus(window);
        }
        cx.notify();
    }

    fn folder_view(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let id = self.folder_in_view.as_deref().unwrap_or("");
        let Some(trail) = self.folders.trail(id) else {
            return div().flex_1().p_8().child("This folder is no longer available. Return to My folders or sync to check for changes.").into_any_element();
        };
        let cards = self
            .folders
            .rows(Some(id), &self.data.items)
            .unwrap_or_default();
        let cutoff = self.folder_card_columns * 3;
        let card_content_width = if self.folder_grid_width == 0.0 {
            214.0
        } else {
            ((self.folder_grid_width - (self.folder_card_columns - 1) as f32 * 12.0)
                / self.folder_card_columns as f32
                - 26.0)
                .max(0.0)
        };
        let count = cards.len();
        let shown = if self.folder_cards_expanded {
            count
        } else {
            count.min(cutoff)
        };
        let view = cx.entity().downgrade();
        let measured_route = id.to_owned();
        let focus_view = view.clone();
        let focus_route = measured_route.clone();
        let reveal = self.folder_reveal_focus.and_then(|index| {
            self.folder_card_focus
                .get(index)
                .map(|handle| (index, handle.clone()))
        });
        div().id("folder-view").flex_1().min_w_0().min_h_0().overflow_y_scroll().flex().flex_col().gap_4()
            .when(count>0,|el|el.child(
                div().flex_none().min_w_0().flex().flex_col().gap_3()
                    .child(div().id("folder-section-focus").track_focus(&self.folder_section_focus).rounded_lg().border_1().border_color(gpui::transparent_black())
                        .focus(|el|el.border_color(rgb(design::BRAND)))
                        .on_key_down(cx.listener(|this,event:&gpui::KeyDownEvent,window,cx|{
                            if !event.is_held && event.keystroke.modifiers==gpui::Modifiers::default() && matches!(event.keystroke.key.as_str(),"enter"|"space") {
                                cx.stop_propagation();this.toggle_folder_section(window,cx);
                            }
                        }))
                        .child(Button::new("folder-cards-toggle").ghost().tab_stop(false).w_full().justify_start()
                            .label(format!("{} Folders in {} ({count})",if self.folder_cards_open {"\u{25BE}"}else{"\u{25B8}"},trail.current))
                            .disabled(self.job.is_some())
                            .on_click(cx.listener(|this,_,window,cx|this.toggle_folder_section(window,cx))))))
                    .when(self.folder_cards_open,|el|el
                        .child(div().min_w_0()
                            .on_children_prepainted(move |bounds,window,cx|{
                                let Some(bounds)=bounds.first() else {return;};
                                let width=f32::from(bounds.size.width);
                                let columns=harbor_vault::folders::card_columns(width);
                                let view=view.clone();let route=measured_route.clone();
                                window.defer(cx,move |_,cx|{let _=view.update(cx,|this,cx|{
                                    if this.opened && this.folder_in_view.as_deref()==Some(&route) && this.folder_cards_open && (this.folder_card_columns!=columns || this.folder_grid_width!=width) {
                                        this.folder_card_columns=columns;this.folder_grid_width=width;cx.notify();
                                    }
                                });});
                            })
                            .child(div().min_w_0().grid().grid_cols(self.folder_card_columns as u16).gap_3()
                                .on_children_prepainted(move |bounds,window,cx|{
                                    if let Some((index,handle))=&reveal && let Some(bounds)=bounds.get(*index) {
                                        handle.focus(window);window.request_autoscroll(*bounds);
                                        let view=focus_view.clone();let route=focus_route.clone();
                                        cx.defer(move |cx|{let _=view.update(cx,|this,_|{
                                            if this.folder_in_view.as_deref()==Some(&route){this.folder_reveal_focus=None;}
                                        });});
                                    }
                                })
                                .id("folder-cards")
                                .children(cards.into_iter().take(shown).enumerate().map(|(index,card)|{
                                    let id=card.id;let keyboard_id=id.clone();let handle=self.folder_card_focus[index].clone();
                                    div().id(SharedString::from(format!("folder-card-focus-{id}"))).track_focus(&handle).min_w_0().h(px(88.)).overflow_hidden().rounded_lg().border_1().border_color(rgb(LINE))
                                        .focus(|el|el.border_color(rgb(design::BRAND)))
                                        .on_mouse_down(gpui::MouseButton::Left,move |_,window,_|handle.focus(window))
                                        .on_key_down(cx.listener(move |this,event:&gpui::KeyDownEvent,window,cx|{
                                            if !event.is_held && event.keystroke.modifiers==gpui::Modifiers::default() && matches!(event.keystroke.key.as_str(),"enter"|"space") {
                                                cx.stop_propagation();this.open_folder(&keyboard_id,window,cx);
                                            }
                                        }))
                                        .child(Button::new(SharedString::from(format!("folder-card-{id}"))).tab_stop(false).w_full().h(px(86.)).border_0().bg(rgb(0xffffff)).px_3().justify_start()
                                            .tooltip(card.name.clone())
                                            .child(div().w(px(card_content_width)).min_w_0().flex().items_center().gap_2()
                                            .child(div().size(px(32.)).flex_none().rounded_lg().bg(rgb(design::BRAND_SOFT)).flex().items_center().justify_center()
                                                .child(gpui_component::Icon::new(gpui_component::IconName::Folder).size(px(20.)).text_color(rgb(design::BRAND))))
                                            .child(div().flex_1().min_w_0().flex().flex_col().items_start().gap_1()
                                                .child(div().w_full().truncate().text_color(rgb(design::BRAND)).child(card.display_name))
                                                .when(card.nested_folders>0,|el|el.child(div().w_full().truncate().text_sm().text_color(rgb(MUTED)).child(count_label(card.nested_folders,"nested folder")))))
                                            .child(div().flex_none().text_sm().text_color(rgb(MUTED)).child(count_label(card.item_count,"item")))
                                            .child(gpui_component::Icon::new(gpui_component::IconName::ChevronRight).size(px(18.)).text_color(rgb(design::BRAND))))
                                            .disabled(self.job.is_some())
                                            .on_click(cx.listener(move |this,_,window,cx|this.open_folder(&id,window,cx))))
                                }))))
                        .when(count>cutoff,|el|el.child(
                            div().id("folder-overflow-focus").track_focus(&self.folder_overflow_focus).rounded_lg().border_1().border_color(gpui::transparent_black()).focus(|el|el.border_color(rgb(design::BRAND)))
                                .on_key_down(cx.listener(|this,event:&gpui::KeyDownEvent,window,cx|{
                                    if !event.is_held && event.keystroke.modifiers==gpui::Modifiers::default() && matches!(event.keystroke.key.as_str(),"enter"|"space") {
                                        cx.stop_propagation();this.toggle_folder_overflow(window,cx);
                                    }
                                }))
                                .child(Button::new("folder-overflow").ghost().tab_stop(false).w_full().justify_start().text_color(rgb(design::BRAND))
                                    .label(if self.folder_cards_expanded {"Show less \u{25B4}"}else{"Show all \u{25BE}"}).disabled(self.job.is_some())
                                    .on_click(cx.listener(|this,_,window,cx|this.toggle_folder_overflow(window,cx)))))
                    )
            ))
            .child(div().min_h(px(320.)).flex_shrink_0().flex_1().flex().child(self.table(cx)))
            .into_any_element()
    }

    fn folders_page(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let query = self.folder_search.read(cx).value().trim().to_lowercase();
        let rows: Vec<_> = self
            .folders
            .rows(None, &self.data.items)
            .unwrap_or_default()
            .into_iter()
            .filter(|row| row.name.to_lowercase().contains(&query))
            .collect();
        let visible: Vec<_> = rows.iter().map(|row| row.id.clone()).collect();
        let selected_visible = visible
            .iter()
            .filter(|id| self.managed_folder_selection.contains(id))
            .count();
        let all_visible = !visible.is_empty() && selected_visible == visible.len();
        div()
            .flex_1()
            .min_w_0()
            .min_h_0()
            .flex()
            .flex_col()
            .border_1()
            .border_color(rgb(LINE))
            .rounded_xl()
            .bg(rgb(0xffffff))
            .child(
                div()
                    .p_4()
                    .flex()
                    .items_center()
                    .gap_3()
                    .child(
                        div()
                            .flex_1()
                            .max_w(px(400.))
                            .child(Input::new(&self.folder_search).disabled(self.job.is_some())),
                    )
                    .child(div().flex_1())
                    .child(
                        Button::new("add-folder")
                            .label("+ Add folder")
                            .primary()
                            .disabled(self.job.is_some())
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.edit_folder(None, window, cx)
                            })),
                    ),
            )
            .child(
                div()
                    .px_4()
                    .py_3()
                    .flex()
                    .bg(rgb(design::BACKGROUND))
                    .border_y_1()
                    .border_color(rgb(LINE))
                    .child(
                        div().w(px(90.)).flex_none().child(
                            Button::new("select-visible-folders")
                                .ghost()
                                .label(if all_visible {
                                    "✓ All"
                                } else if selected_visible > 0 {
                                    "− Some"
                                } else {
                                    "□ All"
                                })
                                .tooltip(if all_visible {
                                    "Clear visible folder selection"
                                } else {
                                    "Select all visible folders"
                                })
                                .disabled(self.job.is_some() || visible.is_empty())
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    if this.job.is_some() {
                                        return;
                                    }
                                    if all_visible {
                                        this.managed_folder_selection
                                            .retain(|id| !visible.contains(id));
                                    } else {
                                        for id in &visible {
                                            if !this.managed_folder_selection.contains(id) {
                                                this.managed_folder_selection.push(id.clone());
                                            }
                                        }
                                    }
                                    cx.notify();
                                })),
                        ),
                    )
                    .child(div().flex_1().child("Name"))
                    .child(div().w(px(90.)).child("Items"))
                    .child(div().w(px(180.)).child("Options")),
            )
            .child(
                div()
                    .id("managed-folders")
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .children(rows.iter().enumerate().map(|(index, option)| {
                        let id = option.id.clone();
                        let edit_id = id.clone();
                        let delete_id = id.clone();
                        let selection_id = id.clone();
                        let count = option.item_count;
                        let label = if option.nested_folders == 0 {
                            option.display_name.clone()
                        } else {
                            format!(
                                "{} · {}",
                                option.display_name,
                                count_label(option.nested_folders, "nested folder")
                            )
                        };
                        div()
                            .px_4()
                            .py_3()
                            .flex()
                            .items_center()
                            .gap_3()
                            .border_b_1()
                            .border_color(rgb(LINE))
                            .child(
                                div().w(px(78.)).flex_none().child(
                                    Checkbox::new(SharedString::from(format!(
                                        "folder-select-{index}"
                                    )))
                                    .label("Select")
                                    .checked(self.managed_folder_selection.contains(&selection_id))
                                    .disabled(self.job.is_some())
                                    .on_click(cx.listener(move |this, checked, _, cx| {
                                        if this.job.is_some() {
                                            return;
                                        }
                                        this.managed_folder_selection
                                            .retain(|id| id != &selection_id);
                                        if *checked {
                                            this.managed_folder_selection
                                                .push(selection_id.clone());
                                        }
                                        cx.notify();
                                    })),
                                ),
                            )
                            .child(
                                Button::new(SharedString::from(format!("folder-view-{index}")))
                                    .ghost()
                                    .label(label)
                                    .text_color(rgb(design::BRAND))
                                    .flex_1()
                                    .min_w_0()
                                    .justify_start()
                                    .disabled(self.job.is_some())
                                    .on_click(cx.listener(move |this, _, window, cx| {
                                        this.open_folder(&id, window, cx);
                                    })),
                            )
                            .child(div().w(px(78.)).child(count.to_string()))
                            .child(
                                div()
                                    .w(px(180.))
                                    .flex()
                                    .gap_2()
                                    .child(
                                        Button::new(SharedString::from(format!(
                                            "folder-edit-{index}"
                                        )))
                                        .label("Edit")
                                        .disabled(self.job.is_some())
                                        .on_click(
                                            cx.listener(move |this, _, window, cx| {
                                                this.edit_folder(Some(edit_id.clone()), window, cx);
                                            }),
                                        ),
                                    )
                                    .child(
                                        Button::new(SharedString::from(format!(
                                            "folder-delete-{index}"
                                        )))
                                        .label("Delete")
                                        .danger()
                                        .disabled(self.job.is_some())
                                        .on_click(
                                            cx.listener(move |this, _, window, cx| {
                                                this.confirm_folder_delete(&delete_id, window, cx);
                                            }),
                                        ),
                                    ),
                            )
                    }))
                    .when(rows.is_empty(), |el| {
                        el.child(
                            div()
                                .p_8()
                                .flex()
                                .flex_col()
                                .gap_3()
                                .child(div().text_xl().child(if query.is_empty() {
                                    "No folders yet"
                                } else {
                                    "No results found"
                                }))
                                .child(div().text_color(rgb(MUTED)).child(if query.is_empty() {
                                    "Create folders to organize your items."
                                } else {
                                    "Try another folder name or clear the search."
                                })),
                        )
                    }),
            )
            .child(
                div()
                    .px_4()
                    .py_3()
                    .text_color(rgb(MUTED))
                    .child(count_label(rows.len(), "folder")),
            )
            .when(!self.managed_folder_selection.is_empty(), |el| {
                el.child(
                    div()
                        .p_3()
                        .flex()
                        .items_center()
                        .gap_3()
                        .border_t_1()
                        .border_color(rgb(LINE))
                        .bg(rgb(design::BRAND_SOFT))
                        .child(
                            div()
                                .flex_1()
                                .child(format!("{} selected", self.managed_folder_selection.len())),
                        )
                        .child(
                            Button::new("clear-folder-selection")
                                .label("Clear selection")
                                .disabled(self.job.is_some())
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.managed_folder_selection.clear();
                                    cx.notify();
                                })),
                        )
                        .child(
                            Button::new("delete-selected-folders")
                                .label("Delete selected")
                                .danger()
                                .disabled(self.job.is_some())
                                .on_click(cx.listener(|this, _, window, cx| {
                                    this.confirm_selected_folders(window, cx)
                                })),
                        ),
                )
            })
    }

    fn edit_folder(&mut self, id: Option<String>, window: &mut Window, cx: &mut Context<Self>) {
        if self.ssh_dialog_open || !self.navigate(cx) {
            return;
        }
        let original = match &id {
            Some(id) => match self
                .folders
                .options
                .iter()
                .find(|o| o.id.as_ref() == Some(id))
            {
                Some(option) => option.name.clone(),
                None => return,
            },
            None => String::new(),
        };
        let (leaf, original_parent) = harbor_vault::folders::split_name(&original);
        let parent_path = if id.is_none() {
            self.folder_in_view
                .as_ref()
                .and_then(|id| {
                    self.folders
                        .options
                        .iter()
                        .find(|o| o.id.as_ref() == Some(id))
                })
                .map(|o| o.name.trim_matches('/'))
        } else {
            original_parent
        };
        let name = input(window, cx, "Folder name", false);
        name.update(cx, |state, cx| state.set_value(leaf.to_owned(), window, cx));
        let mut parents = self.folders.parent_paths(id.as_deref());
        if let Some(parent) = parent_path.filter(|p| !parents.iter().any(|name| name == p)) {
            parents.push(parent.to_owned());
        }
        let choices = std::iter::once(FormChoice {
            value: "".into(),
            label: "None".into(),
        })
        .chain(parents.into_iter().map(|p| FormChoice {
            value: p.clone().into(),
            label: p.into(),
        }))
        .collect::<Vec<_>>();
        let parent = cx.new(|cx| {
            let mut state =
                SelectState::new(SearchableVec::new(choices), None, window, cx).searchable(true);
            state.set_selected_value(
                &SharedString::from(parent_path.unwrap_or("").to_owned()),
                window,
                cx,
            );
            state
        });
        self.folder_dialog = Some(FolderDialog::Edit(FolderEditor {
            id,
            original,
            name: name.clone(),
            parent,
        }));
        self.show_folder_dialog(window, cx);
        name.update(cx, |state, cx| state.focus(window, cx));
    }

    fn confirm_folder_delete(&mut self, id: &str, window: &mut Window, cx: &mut Context<Self>) {
        if self.ssh_dialog_open || !self.navigate(cx) {
            return;
        }
        let Some(option) = self
            .folders
            .options
            .iter()
            .find(|o| o.id.as_deref() == Some(id))
        else {
            return;
        };
        self.folder_dialog = Some(FolderDialog::Delete {
            folders: vec![(id.to_owned(), option.name.clone())],
        });
        self.show_folder_dialog(window, cx);
    }

    fn confirm_selected_folders(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.ssh_dialog_open || !self.navigate(cx) {
            return;
        }
        let folders: Vec<_> = self
            .folders
            .rows(None, &self.data.items)
            .unwrap_or_default()
            .into_iter()
            .filter(|row| self.managed_folder_selection.contains(&row.id))
            .map(|row| (row.id, row.name))
            .collect();
        if folders.is_empty() {
            return;
        }
        self.folder_dialog = Some(FolderDialog::Delete { folders });
        self.show_folder_dialog(window, cx);
    }

    fn submit_folder(&mut self, cx: &mut Context<Self>) {
        if self.job.is_some() || !self.opened {
            return;
        }
        match &self.folder_dialog {
            Some(FolderDialog::Edit(editor)) => {
                let parent = editor
                    .parent
                    .read(cx)
                    .selected_value()
                    .map(|v| v.as_ref())
                    .unwrap_or("");
                let name = match harbor_vault::folders::compose_name(
                    &editor.name.read(cx).value(),
                    parent,
                ) {
                    Ok(name) => name,
                    Err(error) => {
                        self.error = error.to_string();
                        self.notify_folder_dialog(cx);
                        cx.notify();
                        return;
                    }
                };
                let id = editor.id.clone();
                let original = editor.original.clone();
                self.start_job(
                    JobKind::SaveFolder,
                    move |backend| {
                        backend.save_folder(
                            id.as_deref(),
                            id.as_ref().map(|_| original.as_str()),
                            &name,
                        )
                    },
                    cx,
                );
            }
            Some(FolderDialog::Delete { folders }) => {
                let folders = folders.clone();
                self.start_job(
                    JobKind::DeleteFolder,
                    move |backend| backend.delete_folders(&folders),
                    cx,
                );
            }
            None => {}
        }
    }

    fn show_folder_dialog(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let weak = cx.entity().downgrade();
        let title = match &self.folder_dialog {
            Some(FolderDialog::Edit(editor)) if editor.id.is_some() => "Edit folder",
            Some(FolderDialog::Edit(_)) => "Add folder",
            Some(FolderDialog::Delete { folders }) if folders.len() > 1 => "Delete folders?",
            Some(FolderDialog::Delete { .. }) => "Delete folder?",
            None => return,
        };
        let owner = weak.clone();
        let body = cx.new(|_| FolderDialogBody { owner });
        self.folder_dialog_body = Some(body.clone());
        window.open_dialog(cx, move |dialog, _, _| {
            let accept = weak.clone();
            let cancel = weak.clone();
            dialog
                .title(title)
                .confirm()
                .w(px(520.))
                .child(body.clone())
                .on_ok(move |_, _, cx| {
                    let _ = accept.update(cx, |this, cx| this.submit_folder(cx));
                    false
                })
                .on_cancel(move |_, _, cx| {
                    cancel
                        .update(cx, |this, cx| {
                            if this.job.is_some() {
                                return false;
                            }
                            this.folder_dialog = None;
                            this.folder_dialog_body = None;
                            this.error.clear();
                            cx.notify();
                            true
                        })
                        .unwrap_or(true)
                })
                .footer(|_, _, _, _| Vec::<gpui::AnyElement>::new())
        });
        cx.notify();
    }

    fn notify_folder_dialog(&self, cx: &mut App) {
        self.row_menu.notify(cx);
        if let Some(body) = &self.login_approval_body {
            body.update(cx, |_, cx| cx.notify());
        }
        if let Some(body) = &self.generated_history_body {
            body.update(cx, |_, cx| cx.notify());
        }
        if let Some(body) = &self.history_dialog_body {
            body.update(cx, |_, cx| cx.notify());
        }
        if let Some(body) = &self.transfer_dialog_body {
            body.update(cx, |_, cx| cx.notify());
        }
        if let Some(body) = &self.reprompt_dialog_body {
            body.update(cx, |_, cx| cx.notify());
        }
        if let Some(body) = &self.settings_dialog_body {
            body.update(cx, |_, cx| cx.notify());
        }
        if let Some(body) = &self.generator_dialog_body {
            body.update(cx, |_, cx| cx.notify());
        }
        if let Some(body) = &self.item_batch_body {
            body.update(cx, |_, cx| cx.notify());
        }
        if let Some(body) = &self.folder_dialog_body {
            body.update(cx, |_, cx| cx.notify());
        }
    }

    fn reset_folder_options(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.item_scroll
            .scroll_to_item_strict(0, gpui::ScrollStrategy::Top);
        self.selected_items.clear();
        self.managed_folder_selection.clear();
        self.expanded_folder_options.clear();
        self.folder_keyboard
            .update(cx, |state, _| *state = FolderKeyboard::default());
        self.folder_option_search
            .update(cx, |state, cx| state.set_value("", window, cx));
    }

    fn begin_item_batch(
        &mut self,
        action: BatchAction,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.begin_item_batch_context(action, self.selected_items.clone(), None, window, cx);
    }

    fn begin_item_batch_context(
        &mut self,
        action: BatchAction,
        ids: Vec<String>,
        origin: Option<harbor_vault::assignment::Origin>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let item_origin = matches!(origin, Some(harbor_vault::assignment::Origin::Item));
        if self.ssh_dialog_open || !self.navigate(cx) {
            return;
        }
        let Some(backend) = &self.backend else {
            return;
        };
        let available = if item_origin && matches!(action, BatchAction::Assign) {
            backend
                .assignment_options(&ids, &harbor_vault::assignment::Origin::Item)
                .is_ok()
        } else {
            action.available(backend, &ids)
        };
        if !available {
            self.error = "Selected items or action availability changed.".into();
            cx.notify();
            return;
        }
        let assignment = if matches!(action, BatchAction::Assign) {
            let origin = origin.unwrap_or_else(|| harbor_vault::assignment::Origin::Selection {
                active_collection: match &self.vault_scope {
                    VaultScope::Collection { collection_id, .. } => Some(collection_id.clone()),
                    _ => None,
                },
            });
            match backend
                .assignment_options(&ids, &origin)
                .and_then(|options| AssignmentUi::new(options, origin, window, cx))
            {
                Ok(assignment) => Some(assignment),
                Err(error) => {
                    self.error = format!("{error:#}");
                    cx.notify();
                    return;
                }
            }
        } else {
            None
        };
        let requires_password = backend.batch_requires_password(&ids);
        if !action.confirms() && !requires_password {
            self.start_job(
                action.job(),
                move |backend| action.execute(backend, &ids, ""),
                cx,
            );
            if let Some(job) = &mut self.job {
                job.preserve_batch_selection = item_origin;
            }
            return;
        }
        self.batch_password = input(window, cx, "Master password", true);
        let folder = if matches!(action, BatchAction::Move) {
            let mut choices = vec![FormChoice {
                value: "unfiled".into(),
                label: "No folder".into(),
            }];
            for option in self
                .folders
                .options
                .iter()
                .filter(|option| option.id.is_some())
            {
                let id = option.id.as_ref().expect("Folder has an ID");
                let duplicate = self
                    .folders
                    .options
                    .iter()
                    .filter(|other| other.id.is_some() && other.name == option.name)
                    .count()
                    > 1;
                choices.push(FormChoice {
                    value: format!("folder:{id}").into(),
                    label: if duplicate {
                        format!("{} ({id})", option.name)
                    } else {
                        option.name.clone()
                    }
                    .into(),
                });
            }
            Some(cx.new(|cx| {
                let mut state = SelectState::new(SearchableVec::new(choices), None, window, cx)
                    .searchable(true);
                state.set_selected_value(&SharedString::from("unfiled"), window, cx);
                state
            }))
        } else {
            None
        };
        self.item_batch = Some(ItemBatch {
            assignment,
            ids,
            action,
            item_origin,
            requires_password,
            confirmed_password: !requires_password,
            password: Zeroizing::new(String::new()),
            focus: cx.focus_handle(),
            folder,
        });
        let owner = cx.entity().downgrade();
        let weak = owner.clone();
        let body = cx.new(|_| ItemBatchBody { owner });
        self.item_batch_body = Some(body.clone());
        window.open_dialog(cx, move |dialog, _, _| {
            let accept = weak.clone();
            let cancel = weak.clone();
            dialog
                .title(format!("{} selected items", action.label()))
                .confirm()
                .keyboard(false)
                .w(px(520.))
                .child(body.clone())
                .on_ok(move |_, window, cx| {
                    let _ = accept.update(cx, |this, cx| this.submit_item_batch(window, cx));
                    false
                })
                .on_cancel(move |_, window, cx| {
                    cancel
                        .update(cx, |this, cx| {
                            if this.job.is_some() {
                                return false;
                            }
                            this.item_batch = None;
                            this.item_batch_body = None;
                            window.blur();
                            this.batch_password = input(window, cx, "Master password", true);
                            this.error.clear();
                            cx.notify();
                            true
                        })
                        .unwrap_or(true)
                })
                .footer(|_, _, _, _| Vec::<gpui::AnyElement>::new())
        });
        if let Some(batch) = &self.item_batch {
            batch.focus.focus(window);
        }
        if requires_password {
            self.batch_password
                .update(cx, |state, cx| state.focus(window, cx));
        }
        cx.notify();
    }

    fn cancel_item_batch(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.job.is_some() {
            return;
        }
        self.item_batch = None;
        self.item_batch_body = None;
        window.blur();
        self.batch_password = input(window, cx, "Master password", true);
        self.error.clear();
        window.close_dialog(cx);
        cx.notify();
    }

    fn submit_item_batch(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.job.is_some() {
            return;
        }
        let Some(batch) = &self.item_batch else {
            return;
        };
        let ids = batch.ids.clone();
        let action = batch.action;
        let item_origin = batch.item_origin;
        let verifying = batch.requires_password && !batch.confirmed_password;
        if verifying {
            let password = Zeroizing::new(self.batch_password.read(cx).value().to_string());
            window.blur();
            self.batch_password = input(window, cx, "Master password", true);
            if let Some(batch) = &self.item_batch {
                batch.focus.focus(window);
            }
            if action.confirms() {
                let origin = self
                    .item_batch
                    .as_ref()
                    .and_then(|batch| batch.assignment.as_ref())
                    .map(|assignment| assignment.origin.clone());
                self.item_batch.as_mut().expect("Open batch").password =
                    Zeroizing::new(password.to_string());
                self.start_job(
                    JobKind::VerifyBatch,
                    move |backend| match origin {
                        Some(origin) => backend.validate_assignment(&ids, &origin, &password),
                        None => action.validate(backend, &ids, &password),
                    },
                    cx,
                );
            } else {
                self.start_job(
                    action.job(),
                    move |backend| action.execute(backend, &ids, &password),
                    cx,
                );
            }
        } else if action.confirms() {
            let assignment = match batch
                .assignment
                .as_ref()
                .map(|assignment| {
                    assignment
                        .target()
                        .map(|target| (assignment.origin.clone(), target))
                })
                .transpose()
            {
                Ok(assignment) => assignment,
                Err(error) => {
                    self.error = format!("{error:#}");
                    self.notify_folder_dialog(cx);
                    cx.notify();
                    return;
                }
            };
            let folder = if matches!(action, BatchAction::Move) {
                let choice = batch
                    .folder
                    .as_ref()
                    .and_then(|folder| folder.read(cx).selected_value());
                match choice.map(|value| value.as_ref()) {
                    Some("unfiled") => Some(FolderChoice::Unfiled),
                    Some(value) if value.starts_with("folder:") => {
                        Some(FolderChoice::Existing(value[7..].to_owned()))
                    }
                    _ => {
                        self.error = "Select a destination folder or No folder.".into();
                        cx.notify();
                        return;
                    }
                }
            } else {
                None
            };
            let password =
                std::mem::take(&mut self.item_batch.as_mut().expect("Open batch").password);
            self.clear_clipboard(cx);
            self.start_job(
                action.job(),
                move |backend| match assignment {
                    Some((origin, target)) => {
                        backend.assign_collections(&ids, &origin, &target, &password)
                    }
                    None => match folder {
                        Some(folder) => backend.move_items(&ids, &folder, &password),
                        None => action.execute(backend, &ids, &password),
                    },
                },
                cx,
            );
        }
        if let Some(job) = &mut self.job {
            job.preserve_batch_selection = item_origin;
        }
    }

    fn item_row(&self, item: &Item, cx: &mut Context<Self>) -> gpui::AnyElement {
        let id = item.id.clone();
        let context_id = id.clone();
        let context_owner = cx.entity().downgrade();
        let selection_id = id.clone();
        let subtitle = if let Some(backend) = self
            .backend
            .as_ref()
            .filter(|backend| backend.can_reveal(&id))
        {
            (if item.kind == Kind::Login && item.username.is_empty() {
                backend.login_subtitle(&id)
            } else {
                item.table_subtitle()
            })
            .unwrap_or_else(|error| format!("Subtitle unavailable: {error}"))
        } else {
            String::new()
        };
        div()
            .id(SharedString::from(format!("item-row-{id}")))
            .key_context("HarborItemRow")
            .w_full()
            .px_4()
            .h(px(56.))
            .flex_none()
            .border_b_1()
            .border_color(rgb(LINE))
            .flex()
            .items_center()
            .gap_3()
            .on_mouse_down(
                gpui::MouseButton::Right,
                cx.listener({
                    let id = item.id.clone();
                    move |this, event: &gpui::MouseDownEvent, window, cx| {
                        if event.modifiers.control && event.modifiers.shift
                            || this.job.is_some()
                            || window.has_active_dialog(cx)
                            || this.backend.as_ref().is_none_or(|backend| {
                                !backend
                                    .row_actions(&id)
                                    .is_ok_and(|actions| !actions.is_empty())
                            })
                        {
                            cx.stop_propagation();
                        }
                    }
                }),
            )
            .hover(|style| style.bg(rgb(design::BRAND_SOFT)))
            .when(self.selected.as_ref() == Some(&id), |el| {
                el.bg(rgb(design::BRAND_SOFT))
            })
            .when(self.item_cursor.as_ref() == Some(&id), |el| {
                el.border_color(rgb(design::BRAND))
            })
            .child(
                div().w(px(78.)).flex_none().child(
                    Checkbox::new(SharedString::from(format!("item-select-{id}")))
                        .h(px(32.))
                        .items_center()
                        .label("Select")
                        .checked(self.selected_items.contains(&id))
                        .disabled(
                            self.job.is_some()
                                || self.editor.is_some()
                                || !self
                                    .backend
                                    .as_ref()
                                    .is_some_and(|backend| backend.can_select_batch_item(&id))
                                || (self.selected_items.len() >= server::MAX_BATCH_ITEMS
                                    && !self.selected_items.contains(&id)),
                        )
                        .on_click(cx.listener(move |this, checked, _, cx| {
                            this.set_item_selection(&selection_id, *checked, cx);
                        })),
                ),
            )
            .child(
                Button::new(SharedString::from(format!("item-{id}")))
                    .custom(ButtonCustomVariant::new(cx).foreground(rgb(design::BRAND).into()))
                    .flex_1()
                    .min_w_0()
                    .justify_start()
                    .h(px(44.))
                    .overflow_hidden()
                    .tooltip(item.name.clone())
                    .child(
                        div()
                            .w_full()
                            .min_w_0()
                            .flex()
                            .flex_col()
                            .items_start()
                            .child(div().w_full().truncate().child(format!(
                                "{}{}",
                                item.name,
                                if item.favorite { "  ★" } else { "" }
                            )))
                            .when(!subtitle.is_empty(), |el| {
                                el.child(
                                    div()
                                        .w_full()
                                        .truncate()
                                        .text_xs()
                                        .text_color(rgb(MUTED))
                                        .child(subtitle),
                                )
                            }),
                    )
                    .text_color(rgb(design::BRAND))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        if this.navigate(cx) {
                            this.select_item(Some(id.clone()));
                        }
                        cx.notify();
                    })),
            )
            .child(
                div()
                    .w(px(108.))
                    .flex_none()
                    .truncate()
                    .text_sm()
                    .child(item.kind.label()),
            )
            .child(div().w(px(120.)).flex_none().truncate().text_sm().child(
                if item.folder.is_empty() {
                    "—".into()
                } else {
                    item.folder.clone()
                },
            ))
            .child(self.row_actions(item, cx))
            .context_menu(move |menu, _, cx| {
                row_menu_ui::context_popup(context_owner.clone(), context_id.clone(), menu, cx)
            })
            .into_any_element()
    }

    fn table(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let rows = self.search_rows(true);
        let (rows, search_error) = match rows {
            Ok(rows) => (rows, None),
            Err(error) => (Vec::new(), Some(format!("Search failed: {error:#}"))),
        };
        let count = rows.len();
        let visible: Vec<_> = rows
            .iter()
            .map(|index| &self.data.items[*index])
            .filter(|item| {
                self.backend
                    .as_ref()
                    .is_some_and(|backend| backend.can_select_batch_item(&item.id))
            })
            .map(|item| item.id.clone())
            .collect();
        let selected_visible = visible
            .iter()
            .filter(|id| self.selected_items.contains(id))
            .count();
        let all_visible = !visible.is_empty() && selected_visible == visible.len();
        div()
            .flex_1()
            .min_w_0()
            .min_h_0()
            .flex()
            .flex_col()
            .rounded_xl()
            .border_1()
            .border_color(rgb(LINE))
            .bg(rgb(0xffffff))
            .when_some(self.vault_directory.view_notice, |el, notice| {
                el.child(div().p_3().text_color(rgb(0xb91c1c)).child(notice))
            })
            .child(
                div()
                    .p_4()
                    .flex()
                    .items_center()
                    .gap_3()
                    .child(
                        div().flex_1().max_w(px(400.)).child(
                            Input::new(&self.search)
                                .disabled(self.job.is_some() || self.editor.is_some()),
                        ),
                    )
                    .child(self.folder_filter(cx))
                    .child(div().flex_1())
                    .when(self.filter == Filter::Trash, |el| {
                        el.child(
                            action("empty-trash", "Empty trash")
                                .disabled(
                                    self.job.is_some()
                                        || self.editor.is_some()
                                        || !self.data.items.iter().any(|item| item.trash),
                                )
                                .on_click(cx.listener(|this, _, window, cx| {
                                    this.confirm_empty_trash(window, cx)
                                })),
                        )
                    })
                    .when(self.remote, |el| {
                        el.child(
                            action("sync", "Sync")
                                .disabled(self.job.is_some())
                                .on_click(cx.listener(|this, _, _, cx| {
                                    if this.navigate(cx) {
                                        this.start_job(JobKind::Sync, |backend| backend.sync(), cx);
                                    }
                                })),
                        )
                    })
                    .child(
                        primary_action("add", "+ Add item")
                            .disabled(
                                self.job.is_some()
                                    || !self.creation_options.allows_kind(Kind::Login),
                            )
                            .when(
                                self.creation_options.ready
                                    && !self.creation_options.allows_kind(Kind::Login),
                                |el| {
                                    el.tooltip("Your organization policy restricts this item type.")
                                },
                            )
                            .when(!self.creation_options.ready, |el| {
                                el.tooltip(
                                    self.creation_options
                                        .notice
                                        .unwrap_or("Sync your vault to load creation permissions."),
                                )
                            })
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.begin_edit(Item::new(Kind::Login), window, cx);
                            })),
                    ),
            )
            .child(
                div().px_4().pb_4().flex().flex_wrap().gap_2().children(
                    [
                        Kind::Login,
                        Kind::Note,
                        Kind::Card,
                        Kind::Identity,
                        Kind::BankAccount,
                        Kind::DriversLicense,
                        Kind::Passport,
                        Kind::Ssh,
                    ]
                    .into_iter()
                    .map(|kind| {
                        Button::new(SharedString::from(format!("new-{}", kind.label())))
                            .ghost()
                            .label(format!("+ {}", kind.label()))
                            .disabled(
                                self.job.is_some() || !self.creation_options.allows_kind(kind),
                            )
                            .when(
                                self.creation_options.ready
                                    && !self.creation_options.allows_kind(kind),
                                |el| {
                                    el.tooltip("Your organization policy restricts this item type.")
                                },
                            )
                            .when(!self.creation_options.ready, |el| {
                                el.tooltip(
                                    self.creation_options
                                        .notice
                                        .unwrap_or("Sync your vault to load creation permissions."),
                                )
                            })
                            .on_click(cx.listener(move |this, _, window, cx| {
                                this.begin_edit(Item::new(kind), window, cx);
                            }))
                    }),
                ),
            )
            .child(
                div()
                    .px_4()
                    .py_3()
                    .bg(rgb(design::BACKGROUND))
                    .border_y_1()
                    .border_color(rgb(LINE))
                    .flex()
                    .text_sm()
                    .child(
                        div().w(px(90.)).flex_none().child(
                            Button::new("select-visible-items")
                                .ghost()
                                .label(if all_visible {
                                    "✓ All"
                                } else if selected_visible > 0 {
                                    "− Some"
                                } else {
                                    "□ All"
                                })
                                .tooltip("Select or clear visible items (maximum 500)")
                                .disabled(
                                    self.job.is_some()
                                        || self.editor.is_some()
                                        || visible.is_empty(),
                                )
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    if this.job.is_some() || this.editor.is_some() {
                                        return;
                                    }
                                    if this.selected_items.len() >= server::MAX_BATCH_ITEMS {
                                        this.selected_items.clear();
                                    } else if all_visible {
                                        this.selected_items.retain(|id| !visible.contains(id));
                                    } else {
                                        for id in &visible {
                                            if this.selected_items.len() == server::MAX_BATCH_ITEMS
                                            {
                                                break;
                                            }
                                            if !this.selected_items.contains(id) {
                                                this.selected_items.push(id.clone());
                                            }
                                        }
                                    }
                                    cx.notify();
                                })),
                        ),
                    )
                    .child(div().flex_1().child("Name"))
                    .child(div().w(px(120.)).child("Type"))
                    .child(div().w(px(120.)).child("My folder"))
                    .child(div().w(px(self.row_options_width())).flex_none()),
            )
            .child(
                div()
                    .id("items")
                    .key_context("HarborItemList")
                    .track_focus(&self.item_list_focus)
                    .border_1()
                    .border_color(gpui::rgba(0))
                    .focus(|style| style.border_color(rgb(design::BRAND)))
                    .on_action(cx.listener(|this, _: &PreviousVaultRow, window, cx| {
                        this.move_item_cursor(ItemMove::Previous, window, cx);
                    }))
                    .on_action(cx.listener(|this, _: &NextVaultRow, window, cx| {
                        this.move_item_cursor(ItemMove::Next, window, cx);
                    }))
                    .on_action(cx.listener(|this, _: &FirstVaultRow, window, cx| {
                        this.move_item_cursor(ItemMove::First, window, cx);
                    }))
                    .on_action(cx.listener(|this, _: &LastVaultRow, window, cx| {
                        this.move_item_cursor(ItemMove::Last, window, cx);
                    }))
                    .on_action(cx.listener(|this, _: &OpenVaultRow, window, cx| {
                        this.open_item_cursor(window, cx);
                    }))
                    .on_action(cx.listener(|this, _: &ToggleVaultRow, window, cx| {
                        this.toggle_item_cursor(window, cx);
                    }))
                    .flex_1()
                    .min_h_0()
                    .overflow_hidden()
                    .when(count > 0, |el| {
                        el.child(
                            gpui::uniform_list(
                                "item-rows",
                                count,
                                cx.processor(move |this, range: std::ops::Range<usize>, _, cx| {
                                    range
                                        .filter_map(|index| rows.get(index))
                                        .filter_map(|index| this.data.items.get(*index))
                                        .map(|item| this.item_row(item, cx))
                                        .collect::<Vec<_>>()
                                }),
                            )
                            .size_full()
                            .track_scroll(self.item_scroll.clone()),
                        )
                    })
                    .when_some(search_error.as_ref(), |el, error| {
                        el.child(div().p_8().text_color(rgb(0xa13333)).child(error.clone()))
                    })
                    .when(count == 0 && search_error.is_none(), |el| {
                        el.child(
                            div()
                                .p_8()
                                .flex()
                                .flex_col()
                                .gap_3()
                                .child(div().text_xl().child(
                                    if !self.search_query.trim().is_empty()
                                        || !self.selected_folders.is_empty()
                                    {
                                        "No results found"
                                    } else if self.filter == Filter::Trash {
                                        "No items in Trash"
                                    } else if self.filter == Filter::Archive {
                                        "No items in Archive"
                                    } else if self.folder_in_view.is_some() {
                                        "No items in this folder"
                                    } else {
                                        "No items to display"
                                    },
                                ))
                                .child(div().text_color(rgb(MUTED)).child(
                                    if !self.search_query.trim().is_empty()
                                        || !self.selected_folders.is_empty()
                                    {
                                        "Try another search or clear the My folders selection."
                                    } else if self.filter == Filter::Trash {
                                        "Items you move to Trash appear here."
                                    } else if self.filter == Filter::Archive {
                                        "Items you archive appear here."
                                    } else if self.folder_in_view.is_some() {
                                        "There are no active items directly in this folder."
                                    } else {
                                        "Add an item to keep your information secure."
                                    },
                                )),
                        )
                    }),
            )
            .child(div().px_4().py_3().text_sm().text_color(rgb(MUTED)).child(
                if search_error.is_some() {
                    "Search unavailable".into()
                } else {
                    count_label(count, "item")
                },
            ))
            .when(!self.selected_items.is_empty(), |el| {
                el.child(
                    div()
                        .p_3()
                        .flex()
                        .flex_wrap()
                        .items_center()
                        .gap_2()
                        .border_t_1()
                        .border_color(rgb(LINE))
                        .bg(rgb(design::BRAND_SOFT))
                        .child(
                            div()
                                .flex_1()
                                .child(format!("{} selected", self.selected_items.len())),
                        )
                        .child(
                            Button::new("clear-item-selection")
                                .label("Clear selection")
                                .disabled(self.job.is_some() || self.editor.is_some())
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.selected_items.clear();
                                    cx.notify();
                                })),
                        )
                        .when(
                            self.backend.as_ref().is_some_and(|backend| {
                                backend.can_move_batch(&self.selected_items)
                            }),
                            |el| {
                                el.child(
                                    Button::new("move-selected-items")
                                        .label("Add to folder")
                                        .disabled(self.job.is_some() || self.editor.is_some())
                                        .on_click(cx.listener(|this, _, window, cx| {
                                            this.begin_item_batch(BatchAction::Move, window, cx)
                                        })),
                                )
                            },
                        )
                        .when(
                            self.backend.as_ref().is_some_and(|backend| {
                                BatchAction::Assign.available(backend, &self.selected_items)
                            }),
                            |el| {
                                el.child(
                                    Button::new("assign-selected-collections")
                                        .label("Assign to Collections")
                                        .disabled(self.job.is_some() || self.editor.is_some())
                                        .on_click(cx.listener(|this, _, window, cx| {
                                            this.begin_item_batch(BatchAction::Assign, window, cx)
                                        })),
                                )
                            },
                        )
                        .children(
                            [
                                server::BatchLifecycle::Restore,
                                if self.filter == Filter::Trash {
                                    server::BatchLifecycle::Delete
                                } else {
                                    server::BatchLifecycle::Trash
                                },
                            ]
                            .into_iter()
                            .filter_map(|operation| {
                                let action = BatchAction::Lifecycle(operation);
                                self.backend
                                    .as_ref()
                                    .filter(|backend| {
                                        action.available(backend, &self.selected_items)
                                    })
                                    .map(|_| {
                                        Button::new(SharedString::from(format!(
                                            "batch-{operation:?}"
                                        )))
                                        .label(action.label())
                                        .when(action.dangerous(), |el| el.danger())
                                        .disabled(self.job.is_some() || self.editor.is_some())
                                        .on_click(
                                            cx.listener(move |this, _, window, cx| {
                                                this.begin_item_batch(action, window, cx)
                                            }),
                                        )
                                    })
                            }),
                        )
                        .when(
                            self.backend.as_ref().is_some_and(|backend| {
                                backend.can_archive_batch(&self.selected_items, true)
                            }),
                            |el| {
                                el.child(
                                    Button::new("archive-selected-items")
                                        .label("Archive")
                                        .disabled(self.job.is_some() || self.editor.is_some())
                                        .on_click(cx.listener(|this, _, window, cx| {
                                            this.begin_item_batch(BatchAction::Archive, window, cx)
                                        })),
                                )
                            },
                        )
                        .when(
                            self.backend.as_ref().is_some_and(|backend| {
                                backend.can_archive_batch(&self.selected_items, false)
                            }),
                            |el| {
                                el.child(
                                    Button::new("unarchive-selected-items")
                                        .label("Unarchive")
                                        .disabled(self.job.is_some() || self.editor.is_some())
                                        .on_click(cx.listener(|this, _, window, cx| {
                                            this.begin_item_batch(
                                                BatchAction::Unarchive,
                                                window,
                                                cx,
                                            )
                                        })),
                                )
                            },
                        ),
                )
            })
    }
}

impl Render for VaultUi {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let ids: Vec<_> = if self.opened && self.page == "Vault" {
            self.folder_in_view
                .as_deref()
                .and_then(|id| self.folders.rows(Some(id), &self.data.items))
                .unwrap_or_default()
                .into_iter()
                .map(|card| card.id)
                .collect()
        } else {
            Vec::new()
        };
        if self.folder_card_ids != ids {
            self.folder_cards_expanded = false;
            self.folder_reveal_focus = None;
            self.folder_card_focus = ids.iter().map(|_| cx.focus_handle()).collect();
            self.folder_card_ids = ids;
        }
        if !self.folder_cards_expanded
            && self
                .folder_card_focus
                .iter()
                .skip(self.folder_card_columns * 3)
                .any(|handle| handle.is_focused(window))
        {
            self.folder_overflow_focus.focus(window);
        }
        self.queue_reprompt(window, cx);
        let title = if self.page == "Vault" {
            FILTERS
                .iter()
                .find(|(filter, _)| *filter == self.filter)
                .map(|(_, label)| *label)
                .unwrap_or("All items")
        } else {
            self.page
        };
        let details_open = self.opened
            && self.page == "Vault"
            && (self.editor.is_some() || self.selected.is_some());
        if details_open && !self.details_was_open && !window.has_active_dialog(cx) {
            if let Some(editor) = &self.editor {
                editor.fields[0].update(cx, |state, cx| state.focus(window, cx));
            } else {
                self.details_focus.focus(window);
            }
        }
        self.details_was_open = details_open;
        let body = if !self.opened {
            self.auth(cx).into_any_element()
        } else {
            div()
                .size_full()
                .flex()
                .child(self.sidebar(cx))
                .child(
                    div()
                        .relative()
                        .flex_1()
                        .min_w_0()
                        .flex()
                        .flex_col()
                        .bg(rgb(0xffffff))
                        .child(
                            div()
                                .px_8()
                                .py_6()
                                .flex()
                                .items_center()
                                .gap_3()
                                .child(
                                    div()
                                        .size(px(36.))
                                        .rounded_lg()
                                        .bg(rgb(design::BRAND_SOFT))
                                        .flex()
                                        .items_center()
                                        .justify_center()
                                        .text_color(rgb(design::BRAND))
                                        .child("▦"),
                                )
                                .child(if self.page == "Vault" && self.folder_in_view.is_some() {
                                    self.folder_header(cx).into_any_element()
                                } else {
                                    div()
                                        .text_2xl()
                                        .font_weight(gpui::FontWeight::SEMIBOLD)
                                        .child(title)
                                        .into_any_element()
                                }),
                        )
                        .child(div().flex_1().min_h_0().px_8().pb_6().flex().gap_4().child(
                            if self.page == "Vault" {
                                if self.folder_in_view.is_some() {
                                    self.folder_view(cx).into_any_element()
                                } else {
                                    self.table(cx).into_any_element()
                                }
                            } else if self.page == "Send" {
                                self.send_page(cx)
                            } else if self.page == "My folders" {
                                self.folders_page(cx).into_any_element()
                            } else {
                                div()
                                    .id("tools-content")
                                    .flex_1()
                                    .overflow_y_scroll()
                                    .child(self.tools(cx))
                                    .into_any_element()
                            },
                        ))
                        .child(div().px_8().pb_3().child(self.messages()))
                        .when(details_open, |el| el.child(self.floating_details(cx)))
                        .when(self.page == "Send" && self.send.is_open(), |el| {
                            el.child(self.send_drawer(cx))
                        }),
                )
                .into_any_element()
        };
        div()
            .key_context("HarborVault")
            .on_action(
                cx.listener(|this, _: &gpui_component::input::Enter, _, cx| {
                    // Auth inputs already submit through PressEnter; prevent propagated Enter from reaching the IME.
                    if !this.opened {
                        cx.stop_propagation();
                    } else {
                        cx.propagate();
                    }
                }),
            )
            .on_action(cx.listener(|this, _: &CloseDetails, window, cx| {
                if !window.has_active_dialog(cx)
                    && this.page == "Vault"
                    && (this.editor.is_some() || this.selected.is_some())
                {
                    if this.navigate(cx) {
                        this.select_item(None);
                        this.search.update(cx, |state, cx| state.focus(window, cx));
                    }
                    cx.notify();
                    cx.stop_propagation();
                }
            }))
            .size_full()
            .bg(rgb(design::BACKGROUND))
            .text_color(rgb(INK))
            .text_sm()
            .on_action(cx.listener(|this, _: &LockVault, window, cx| this.lock(window, cx)))
            .on_any_mouse_down(cx.listener(|this, _, _, _| this.last_input = Instant::now()))
            .on_mouse_move(cx.listener(|this, _, _, _| this.last_input = Instant::now()))
            .on_scroll_wheel(cx.listener(|this, _, _, _| this.last_input = Instant::now()))
            .child(body)
            .children(Root::render_dialog_layer(window, cx))
    }
}

impl Drop for VaultUi {
    fn drop(&mut self) {
        if let Some(control) = &self.login_control
            && !(self.job.is_none() && self.sso_view.is_some())
            && !self
                .job
                .as_ref()
                .is_some_and(|job| matches!(job.kind, JobKind::SsoResume))
        {
            control.cancel();
        }
        if let Some(control) = self.job.as_ref().and_then(|job| job.transfer.as_ref()) {
            control.cancel();
        }
        self.shutdown_agent();
    }
}

pub(super) fn run(initial_signup: Option<harbor_vault::launch::SignupLaunch>) -> Result<()> {
    let backend = DesktopVault::new(vault::path()?)?;
    #[cfg(target_os = "windows")]
    let placement_path = harbor_vault::window_state::application_path();
    Application::new()
        .with_assets(design::NativeAssets)
        .run(move |cx: &mut App| {
            gpui_component::init(cx);
            if let Err(error) = design::configure_gpui(cx) {
                eprintln!("Cannot load native theme: {error:#}");
                cx.quit();
                return;
            }
            cx.bind_keys([
                KeyBinding::new("ctrl-l", LockVault, None),
                KeyBinding::new("cmd-l", LockVault, None),
                KeyBinding::new("up", PreviousVaultRow, Some("HarborItemList")),
                KeyBinding::new("down", NextVaultRow, Some("HarborItemList")),
                KeyBinding::new("home", FirstVaultRow, Some("HarborItemList")),
                KeyBinding::new("end", LastVaultRow, Some("HarborItemList")),
                KeyBinding::new(
                    "enter",
                    OpenVaultRow,
                    Some("HarborItemList && !HarborItemRow"),
                ),
                KeyBinding::new(
                    "space",
                    ToggleVaultRow,
                    Some("HarborItemList && !HarborItemRow"),
                ),
                KeyBinding::new("escape", CancelItemBatch, Some("HarborItemBatch")),
                KeyBinding::new("enter", ConfirmItemBatch, Some("HarborItemBatch")),
                KeyBinding::new("escape", CancelGenerator, Some("HarborGenerator")),
                KeyBinding::new("escape", CancelSettings, Some("HarborSettings")),
                KeyBinding::new("escape", CancelLoginApproval, Some("HarborLoginApproval")),
                KeyBinding::new("escape", CancelLogin, Some("HarborLoginVerification")),
                KeyBinding::new("escape", CancelPasswordHint, Some("HarborPasswordHint")),
                KeyBinding::new("escape", CancelSignup, Some("HarborSignup")),
                KeyBinding::new("escape", CancelPasswordChange, Some("HarborPasswordChange")),
                KeyBinding::new("escape", CancelSso, Some("HarborSso")),
                KeyBinding::new("escape", CancelReprompt, Some("HarborReprompt")),
                KeyBinding::new("escape", CancelCustomField, Some("HarborCustomField")),
                KeyBinding::new("escape", CancelTransfer, Some("HarborTransfer")),
                KeyBinding::new("enter", SubmitAttachmentUpload, Some("HarborAttachmentUpload")),
                KeyBinding::new("escape", CancelAttachmentUpload, Some("HarborAttachmentUpload")),
                KeyBinding::new("escape", ClosePasswordHistory, Some("HarborPasswordHistory")),
                KeyBinding::new("escape", CloseGeneratedHistory, Some("HarborGeneratedHistory")),
                KeyBinding::new("ctrl-enter", SubmitSend, Some("HarborSend")),
                KeyBinding::new("escape", CancelSend, Some("HarborSend")),
                KeyBinding::new("escape", CloseDetails, Some("HarborVault")),
            ]);
            #[cfg(target_os = "windows")]
            cx.bind_keys([
                KeyBinding::new("enter", ConfirmCapture, Some("HarborCaptureConfirmation")),
                KeyBinding::new("escape", CancelCapture, Some("HarborCaptureConfirmation")),
            ]);
            cx.on_window_closed(|cx| {
                if cx.windows().is_empty() {
                    cx.quit();
                }
            })
            .detach();
            let bounds = Bounds::centered(None, size(px(1400.), px(900.)), cx);
            if let Err(error) = cx.open_window(
                WindowOptions {
                    window_bounds: Some(WindowBounds::Windowed(bounds)),
                    window_min_size: Some(size(px(1180.), px(680.))),
                    titlebar: Some(TitlebarOptions {
                        title: Some("Harbor Vault".into()),
                        ..Default::default()
                    }),
                    ..Default::default()
                },
                move |window, cx| {
                    #[cfg(target_os = "windows")]
                    let placement_error = match &placement_path {
                        Ok(path) => harbor_vault::window_state::migrate_legacy(path, backend.path())
                            .and_then(|()| harbor_vault::window_placement::restore(path, window))
                            .err()
                            .map(|error| format!("Window placement: {error:#}")),
                        Err(error) => Some(format!("Window placement is unavailable: {error:#}")),
                    };
                    #[cfg(not(target_os = "windows"))]
                    let placement_error = None;
                    let view = cx.new(|cx| {
                        let mut view = VaultUi::new(backend, window, cx);
                        view.window_notice = placement_error.unwrap_or_default();
                        if let Some(handoff) = initial_signup {
                            view.open_signup_handoff(handoff, window, cx);
                        }
                        view
                    });
                    #[cfg(target_os = "windows")]
                    if let Ok(path) = &placement_path {
                    view.update(cx, |_, cx| {
                        let path = path.clone();
                        let mut save_task = None;
                        cx.observe_window_bounds(window, move |_, window, cx| {
                            drop(save_task.take());
                            let path = path.clone();
                            save_task = Some(cx.spawn_in(window, async move |weak, cx| {
                                Timer::after(Duration::from_millis(400)).await;
                                let _ = weak.update_in(cx, |this, window, cx| {
                                    if let Err(error) = harbor_vault::window_placement::remember(&path, window) {
                                        this.window_notice = format!("Cannot remember window bounds: {error:#}");
                                        cx.notify();
                                    }
                                });
                            }));
                        }).detach();
                    });
                    }
                    let weak = view.downgrade();
                    window.on_window_should_close(cx, move |window, cx| {
                        let should_close = weak
                            .update(cx, |this, cx| {
                                if this.block_send_close(cx) { cx.notify(); return false; }
                                if let Some(control)=this.job.as_ref().and_then(|job|job.transfer.as_ref())
                                    && !control.cancel() {
                                    this.error=match this.job.as_ref().map(|job|job.kind){Some(JobKind::ChangeSubmit|JobKind::ChangeConfirm)=>"Wait for the password update to finish before closing the window.",Some(JobKind::AnswerLoginApproval)=>"Wait for the login request response to finish before closing the window.",Some(JobKind::SsoUnlock|JobKind::SsoDeviceCheck|JobKind::SsoResume|JobKind::SsoWait|JobKind::SsoComplete)=>"Wait for the account encryption update to finish before closing the window.",Some(JobKind::TransferOwnership|JobKind::LeaveOwnership)=>"Wait for the organization operation to finish before closing the window.",Some(JobKind::UploadAttachment|JobKind::FixAttachment|JobKind::DeleteAttachment|JobKind::DownloadAttachment)=>"Wait for the attachment operation to finish before closing the window.",Some(JobKind::SaveSend|JobKind::FileSend|JobKind::DeleteSend|JobKind::RemoveSendAuth)=>"Wait for the Send operation to finish before closing the window.",_=>"Wait for import/export to finish before closing the window."}.into();
                                    this.notify_folder_dialog(cx);cx.notify();return false;
                                }
                                if this.editor.as_ref().is_some_and(|editor| editor.dirty(cx))
                                    || this.folder_dialog.is_some()
                                    || this.custom_field_dialog.is_some()
                                {
                                    this.error =
                                        "Save or cancel your changes before closing the window."
                                            .into();
                                    cx.notify();
                                    false
                                } else {
                                    this.transfer_picker=None;
                                    this.transfer_generation=this.transfer_generation.wrapping_add(1);
                                    this.clear_attachment_picker();
                                    this.shutdown_agent();
                                    this.clear_clipboard(cx);
                                    true
                                }
                            })
                            .unwrap_or(true);
                        #[cfg(target_os = "windows")]
                        if should_close
                            && let Ok(path) = &placement_path
                            && let Err(error) =
                                harbor_vault::window_placement::remember(path, window)
                        {
                            eprintln!("Cannot remember window bounds: {error:#}");
                        }
                        should_close
                    });
                    cx.new(|cx| Root::new(view, window, cx))
                },
            ) {
                eprintln!("Cannot open Harbor Vault: {error:#}");
                std::process::exit(1);
            }
            cx.activate(true);
        });
    Ok(())
}
