//! Argument boundary shared by the native and reference desktop entry points.
use crate::self_check::PipeCheck;
use anyhow::{Context, Result, bail, ensure};
use std::{ffi::OsString, path::PathBuf};
use zeroize::Zeroizing;

/// A parsed personal Signup proof; Debug is inherited from the redacted link.
#[derive(Debug, PartialEq, Eq)]
pub struct SignupLaunch {
    verification: crate::registration::VerificationLink,
}
impl SignupLaunch {
    /// Validates a link against the explicitly selected environment without network IO.
    ///
    /// # Errors
    /// Rejects invalid or mismatched environments, routes and proof parameters.
    pub fn new(address: &str, text: &str) -> Result<Self> {
        Ok(Self {
            verification: crate::registration::VerificationLink::parse(address, text)?,
        })
    }
    /// Returns the selected server without exposing the proof.
    pub fn address(&self) -> &str {
        self.verification.address()
    }
    /// Transfers the parsed memory-only proof to the registration controller.
    pub fn into_verification(self) -> crate::registration::VerificationLink {
        self.verification
    }
}

#[derive(Default, Debug, PartialEq, Eq)]
pub struct PreviewOptions {
    pub demo: bool,
    pub screenshot: Option<PathBuf>,
}
#[derive(Debug, PartialEq, Eq)]
pub enum Command {
    App,
    Signup(SignupLaunch),
    Preview(PreviewOptions),
    SelfTest {
        pipe: PipeCheck,
    },
    /// A link that the browser opened after Duo, with the channel of the waiting instance.
    DuoCallback {
        channel: String,
        link: Zeroizing<String>,
    },
    Help,
}
pub fn parse(arguments: impl IntoIterator<Item = OsString>) -> Result<Command> {
    let mut arguments = arguments.into_iter();
    let mut preview = PreviewOptions::default();
    let mut self_test = false;
    let mut native_pipe = false;
    let mut help = false;
    let mut signup_link = None;
    let mut signup_server = None;
    while let Some(argument) = arguments.next() {
        match argument.to_str() {
            Some("--duo-callback") => {
                let mut text = || {
                    arguments
                        .next()
                        .and_then(|text| text.into_string().ok())
                        .context("Invalid sign-in link")
                };
                let (channel, link) = (text()?, Zeroizing::new(text()?));
                ensure!(arguments.next().is_none(), "Invalid sign-in link");
                return Ok(Command::DuoCallback { channel, link });
            }
            Some("--signup-link") => {
                ensure!(signup_link.is_none(), "Repeated --signup-link");
                let text = arguments
                    .next()
                    .context("--signup-link needs a verification link")?;
                let text = text.to_str().context("Verification link must be UTF-8")?;
                ensure!(
                    !text.is_empty() && !text.starts_with("--"),
                    "--signup-link needs a verification link"
                );
                signup_link = Some(Zeroizing::new(text.to_owned()));
            }
            Some("--server") => {
                ensure!(signup_server.is_none(), "Repeated --server");
                let address = arguments
                    .next()
                    .context("--server needs a selected environment")?;
                let address = address.to_str().context("Server address must be UTF-8")?;
                ensure!(
                    !address.is_empty() && !address.starts_with("--"),
                    "--server needs a selected environment"
                );
                signup_server = Some(address.to_owned());
            }
            Some("--demo") => {
                ensure!(!preview.demo, "Repeated --demo");
                preview.demo = true;
            }
            Some("--screenshot") => {
                ensure!(preview.screenshot.is_none(), "Repeated --screenshot");
                let path = arguments.next().context("--screenshot needs a PNG path")?;
                ensure!(
                    !path.is_empty() && !path.to_str().is_some_and(|text| text.starts_with("--")),
                    "--screenshot needs a PNG path"
                );
                preview.screenshot = Some(path.into());
            }
            Some("--self-test") => {
                ensure!(!self_test, "Repeated --self-test");
                self_test = true;
            }
            Some("--self-test-pipe") => {
                ensure!(!native_pipe, "Repeated --self-test-pipe");
                native_pipe = true;
            }
            Some("--help" | "-h") => {
                ensure!(!help, "Repeated --help");
                help = true;
            }
            _ => bail!("Unknown argument; use --help"),
        }
    }
    let has_preview = preview.demo || preview.screenshot.is_some();
    if signup_link.is_some() || signup_server.is_some() {
        ensure!(
            !has_preview && !self_test && !native_pipe && !help,
            "Signup handoff cannot be combined with other commands"
        );
        let link = signup_link.context("--server requires --signup-link")?;
        let address = signup_server.context("--signup-link requires --server")?;
        return Ok(Command::Signup(SignupLaunch::new(&address, &link)?));
    }
    if help {
        ensure!(
            !has_preview && !self_test && !native_pipe,
            "Use --help without other options"
        );
        return Ok(Command::Help);
    }
    ensure!(
        !native_pipe || self_test,
        "--self-test-pipe requires --self-test"
    );
    if self_test {
        ensure!(
            !has_preview,
            "Self-test cannot be combined with preview options"
        );
        return Ok(Command::SelfTest {
            pipe: if native_pipe {
                PipeCheck::Native
            } else {
                PipeCheck::Skip
            },
        });
    }
    Ok(if has_preview {
        Command::Preview(preview)
    } else {
        Command::App
    })
}

pub const HELP: &str = "--signup-link <HTTPS link> --server <environment>\n                            Continue native personal Signup on the selected server.\n                            Environment: Bitwarden US, Bitwarden EU, or HTTPS base URL.\n--self-test [--self-test-pipe]  Run diagnostics without opening a vault.\n--demo                      Open the isolated reference sample preview.\n--screenshot <PNG path>      Capture the reference UI and exit.\n--help, -h                  Show this help.\n\nSignup CLI proofs can be visible to local process inspection; masked in-app link entry avoids command-line exposure.\nReference previews use egui; they are not GPUI screenshots.\nUse harbor-vault-egui explicitly for the retained reference desktop.";
