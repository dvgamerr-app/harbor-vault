#![cfg_attr(target_os = "windows", windows_subsystem = "windows")]
#[path = "egui_reference.rs"]
mod reference;
use harbor_vault::{
    launch::{self, Command, PreviewOptions},
    self_check,
};

fn main() -> anyhow::Result<()> {
    match launch::parse(std::env::args_os().skip(1))? {
        Command::App => reference::run(PreviewOptions::default()),
        Command::Signup(_) | Command::DuoCallback { .. } => {
            anyhow::bail!("Sign-in links require the native harbor-vault application")
        }
        Command::Preview(options) => reference::run(options),
        Command::SelfTest { pipe } => self_check::run(pipe),
        Command::Help => {
            println!(
                "Harbor Vault reference\n\nNo options: open the retained reference desktop.\n\n{}",
                launch::HELP
            );
            Ok(())
        }
    }
}
