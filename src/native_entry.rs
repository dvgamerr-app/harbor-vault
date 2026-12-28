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
        Command::DuoCallback { channel, link } => {
            harbor_vault::duo::deliver(&channel, &link)?;
            #[cfg(target_os = "windows")]
            harbor_vault::tray::reveal_running();
            Ok(())
        }
        Command::App => {
            harbor_vault::diagnostics::record(
                harbor_vault::diagnostics::Level::Info,
                "app",
                "Started",
            );
            if let Err(error) = harbor_vault::duo::restore_links() {
                harbor_vault::diagnostics::record(
                    harbor_vault::diagnostics::Level::Error,
                    "duo",
                    &format!("{error:#}"),
                );
            }
            desktop::run(None)
        }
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
