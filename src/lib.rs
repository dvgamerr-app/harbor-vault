//! Shared native vault, protocol and desktop behavior used by both user interfaces.
mod account_order;
pub mod account_page;
pub mod account_state;
mod admin_request;
pub mod advanced_search;
pub mod agent;
pub mod assignment;
mod atomic_file;
pub mod auth_help;
pub mod auth_requests;
mod authenticated_account;
pub mod background_sync;
pub mod biometric_unlock;
#[cfg(target_os = "windows")]
pub mod browser_host;
pub mod clipboard;
pub mod creation;
mod csv_import;
pub mod custom_fields;
pub mod design;
pub mod desktop;
pub mod device_login;
mod device_seal;
pub mod diagnostics;
pub mod document_date;
pub mod duo;
mod export_policy;
pub mod folders;
pub mod forwarders;
pub mod generator;
pub mod generator_history;
pub mod generator_preferences;
#[cfg(target_os = "windows")]
pub mod ipc;
pub mod item_dates;
mod key_connector;
pub mod launch;
pub mod local_backup;
pub mod locale;
pub mod login_challenge;
pub mod login_prefs;
#[cfg(feature = "gpui-preview")]
pub mod look;
pub mod native_messaging;
#[cfg(feature = "gpui-preview")]
pub mod note_markdown;
pub mod notifications;
pub mod organizations;
mod ownership_events;
pub mod passkey;
#[cfg(any(target_os = "windows", target_os = "macos"))]
pub mod passkey_provider;
pub mod password_change;
pub mod password_display;
pub mod password_health;
pub mod password_history;
pub mod password_policy;
mod password_prelogin;
pub mod pin_unlock;
pub mod program_import;
pub mod protected_transfer;
pub mod qr_code;
pub mod registration;
mod remember_device;
mod restrictions;
pub mod row_actions;
pub mod row_copy;
pub mod screen_capture;
pub mod search;
mod search_hostname;
pub mod self_check;
pub mod send;
pub mod send_crypto;
mod send_inventory;
pub mod send_policy;
mod send_validation;
pub mod server;
mod server_blob;
mod server_cache;
mod server_export;
mod server_org;
pub mod session;
pub mod session_timeout;
pub mod shared_unlock_account;
#[cfg(target_os = "windows")]
pub mod shared_unlock_driver;
#[cfg(target_os = "windows")]
pub mod shared_unlock_runtime;
pub mod shared_unlock_state;
pub mod signup;
pub mod ssh_keys;
pub mod sso;
pub mod structured;
pub mod system_events;
pub mod totp;
pub mod tray;
mod trusted_device;
pub mod updater;
pub mod uri_launch;
pub mod v2_crypto;
pub mod vault;
pub mod vault_appearance;
pub mod vault_transfer;
mod webauthn_login;
pub mod website_icons;
#[cfg(target_os = "windows")]
pub mod window_placement;
#[cfg(target_os = "macos")]
#[path = "window_placement_macos.rs"]
pub mod window_placement;
pub mod window_state;
