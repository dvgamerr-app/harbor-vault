//! Carries passkey requests from the operating system's provider process to the open application.
#[cfg(target_os = "windows")]
use crate::passkey::Operation;
use crate::passkey::Question;
use anyhow::Context;
use serde::{Deserialize, Serialize};
use std::sync::{Arc, atomic::AtomicBool};
use tokio::sync::{mpsc, oneshot};

#[cfg(target_os = "macos")]
#[path = "passkey_provider/macos.rs"]
mod platform;
#[cfg(target_os = "windows")]
#[path = "passkey_provider/windows.rs"]
mod platform;
#[cfg(target_os = "windows")]
pub mod signed;
#[cfg(target_os = "windows")]
pub use platform::Connection;
pub use platform::publish;

/// What the provider process sends. Any program of this user can send it too, so the application
/// checks the signatures itself.
#[cfg(target_os = "windows")]
#[derive(Debug, Serialize, Deserialize)]
pub enum Request {
    Unlocked,
    /// A CTAP request as Windows encoded and signed it.
    Ask {
        operation: Operation,
        encoded: Vec<u8>,
        signature: Vec<u8>,
    },
    /// The signature of Windows Hello for that request.
    Verified(Vec<u8>),
}
#[derive(Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Reply {
    Unlocked(bool),
    /// The user approved an item that needs Windows Hello, above this window, or Touch ID to
    /// confirm them.
    Verify {
        window: usize,
        account: String,
    },
    /// The encoded answer for the website.
    Done(Vec<u8>),
    Declined,
    /// The vault holds no passkey for the request.
    NotFound,
    /// The vault already holds a passkey that the website excludes.
    Excluded,
    Failed,
}

/// A request waiting for the user, for as long as the system waits. Dropping it declines.
pub struct Approval {
    pub question: Question,
    replies: mpsc::UnboundedSender<Reply>,
    verified: oneshot::Receiver<()>,
}
impl Approval {
    /// False once the system cancelled the request.
    pub fn waiting(&self) -> bool {
        !self.replies.is_closed()
    }
    /// Reports whether the system still waits for the answer.
    pub fn reply(&self, reply: Reply) -> bool {
        self.replies.send(reply).is_ok()
    }
    /// True once, after Windows Hello or Touch ID confirmed the user.
    pub fn verified(&mut self) -> bool {
        self.verified.try_recv().is_ok()
    }
}

/// Listens for the provider process until the application exits.
pub fn spawn(unlocked: Arc<AtomicBool>, approvals: mpsc::Sender<Approval>) {
    std::thread::spawn(move || {
        let result = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .context("Cannot start the passkey runtime")
            .and_then(|runtime| runtime.block_on(platform::listen(&unlocked, &approvals)));
        if let Err(error) = result {
            eprintln!("Passkey requests are unavailable: {error:#}");
        }
    });
}
