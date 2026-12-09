#![cfg_attr(target_os = "windows", windows_subsystem = "windows")]
mod native_entry;

fn main() -> anyhow::Result<()> {
    native_entry::run()
}
