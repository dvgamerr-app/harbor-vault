#[path = "gpui_preview.rs"]
mod desktop;
#[path = "egui_reference.rs"]
mod reference;
use harbor_vault::{
    launch::{self, Command},
    self_check,
};

pub fn run() -> anyhow::Result<()> {
    match launch::parse(std::env::args_os().skip(1))? {
        // Without this, starting the app again while it is in the tray opens a second copy.
        #[cfg(target_os = "windows")]
        Command::App if harbor_vault::tray::reveal_running() => Ok(()),
        Command::App => desktop::run(None),
        Command::Signup(handoff) => desktop::run(Some(handoff)),
        Command::Preview(options) => reference::run(options),
        Command::SelfTest { pipe } => self_check::run(pipe),
        Command::Help => {
            println!(
                "Harbor Vault\n\nNo options: open the native GPUI desktop.\n\n{}",
                launch::HELP
            );
            Ok(())
        }
    }
}
