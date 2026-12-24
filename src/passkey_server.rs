//! The passkey provider process that Windows starts through COM. It checks that a request comes
//! from Windows, opens Harbor Vault and asks it. Runs only from a package (installer/passkey-dev.ps1).
#![cfg_attr(target_os = "windows", windows_subsystem = "windows")]

#[cfg(target_os = "windows")]
#[path = "passkey_server/windows.rs"]
mod provider;

#[cfg(target_os = "windows")]
fn main() -> anyhow::Result<()> {
    provider::main()
}

#[cfg(not(target_os = "windows"))]
fn main() -> anyhow::Result<()> {
    anyhow::bail!("The passkey provider is available on Windows only")
}
