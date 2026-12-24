//! Carries passkey requests from the Windows provider process to the open application.
use crate::{
    native_messaging::{Announcement, ClientId, Event, Server, pipe_name, read_frame, write_frame},
    passkey::{Passkey, Question},
};
use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use std::{
    collections::HashMap,
    io::{ErrorKind, Write},
    path::PathBuf,
    process::{Command, Stdio},
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    time::Duration,
};
use tokio::{
    net::windows::named_pipe::{ClientOptions, NamedPipeClient},
    sync::{mpsc, oneshot},
    task::AbortHandle,
};
use windows_sys::Win32::Foundation::ERROR_PIPE_BUSY;

/// What the provider process sends. Windows signed the request that a question was taken from.
#[derive(Debug, Serialize, Deserialize)]
pub enum Request {
    Unlocked,
    Ask(Question),
    /// Windows Hello confirmed the user, as [`Reply::Verify`] asked for.
    Verified,
}
#[derive(Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Reply {
    Unlocked(bool),
    /// The user approved an item that needs Windows Hello to confirm them above this window.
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

/// A request waiting for the user, for as long as Windows waits. Dropping it declines.
pub struct Approval {
    pub question: Question,
    replies: mpsc::UnboundedSender<Reply>,
    verified: oneshot::Receiver<()>,
}
impl Approval {
    /// False once Windows cancelled the request.
    pub fn waiting(&self) -> bool {
        !self.replies.is_closed()
    }
    /// Reports whether Windows still waits for the answer.
    pub fn reply(&self, reply: Reply) -> bool {
        self.replies.send(reply).is_ok()
    }
    /// True once, after Windows Hello confirmed the user.
    pub fn verified(&mut self) -> bool {
        self.verified.try_recv().is_ok()
    }
}

fn scope() -> Result<PathBuf> {
    Ok(crate::native_messaging::default_scope()?.with_file_name("passkey"))
}

/// Listens for the provider process until the application exits.
pub fn spawn(unlocked: Arc<AtomicBool>, approvals: mpsc::Sender<Approval>) {
    std::thread::spawn(move || {
        let result = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .context("Cannot start the passkey runtime")
            .and_then(|runtime| runtime.block_on(listen(&unlocked, &approvals)));
        if let Err(error) = result {
            eprintln!("Passkey requests are unavailable: {error:#}");
        }
    });
}

struct Waiting {
    task: AbortHandle,
    verified: Option<oneshot::Sender<()>>,
}

async fn listen(unlocked: &AtomicBool, approvals: &mpsc::Sender<Approval>) -> Result<()> {
    let (events, mut received) = mpsc::channel(8);
    let server = Arc::new(Server::start(&scope()?, events)?);
    let mut waiting: HashMap<ClientId, Waiting> = HashMap::new();
    while let Some(event) = received.recv().await {
        match event {
            Event::Connected { .. } => {}
            Event::Message { client, payload } => match serde_json::from_str(&payload) {
                Ok(Request::Unlocked) => {
                    let unlocked = unlocked.load(Ordering::Relaxed);
                    send(&server, client, &Reply::Unlocked(unlocked));
                }
                Ok(Request::Ask(question)) if !waiting.contains_key(&client) => {
                    let (replies, mut answers) = mpsc::unbounded_channel();
                    let (verified, confirmation) = oneshot::channel();
                    let sent = approvals.try_send(Approval {
                        question,
                        replies,
                        verified: confirmation,
                    });
                    if sent.is_err() {
                        send(&server, client, &Reply::Declined);
                        continue;
                    }
                    let server = server.clone();
                    let task = tokio::spawn(async move {
                        loop {
                            let reply = answers.recv().await.unwrap_or(Reply::Declined);
                            send(&server, client, &reply);
                            if !matches!(reply, Reply::Verify { .. }) {
                                break;
                            }
                        }
                    });
                    waiting.insert(
                        client,
                        Waiting {
                            task: task.abort_handle(),
                            verified: Some(verified),
                        },
                    );
                }
                Ok(Request::Verified) if waiting.contains_key(&client) => {
                    if let Some(verified) = waiting
                        .get_mut(&client)
                        .and_then(|request| request.verified.take())
                    {
                        // A request that already ended has nobody left to tell.
                        let _ = verified.send(());
                    }
                }
                _ => send(&server, client, &Reply::Declined),
            },
            Event::Disconnected { client } => {
                // Aborting drops the receiver, which tells the window that the request is gone.
                if let Some(request) = waiting.remove(&client) {
                    request.task.abort();
                }
            }
            Event::ListenerError { message } => anyhow::bail!(message),
        }
    }
    Ok(())
}

fn send(server: &Server, client: ClientId, reply: &Reply) {
    let sent = serde_json::to_string(reply)
        .context("Cannot encode the answer")
        .and_then(|reply| server.send_to(client, &reply));
    if let Err(error) = sent {
        eprintln!("Cannot answer a passkey request: {error:#}");
    }
}

/// A connection to the running application. Dropping it withdraws an open question.
pub struct Connection(NamedPipeClient);
impl Connection {
    /// `None` when no application is listening.
    ///
    /// # Errors
    /// Fails when the application cannot be reached.
    pub async fn open() -> Result<Option<Self>> {
        let name = pipe_name(&scope()?)?;
        let mut pipe = loop {
            match ClientOptions::new().open(&name) {
                Ok(pipe) => break pipe,
                Err(error) if error.kind() == ErrorKind::NotFound => return Ok(None),
                Err(error) if error.raw_os_error() == Some(ERROR_PIPE_BUSY as i32) => {
                    tokio::time::sleep(Duration::from_millis(25)).await;
                }
                Err(error) => return Err(error).context("Cannot reach Harbor Vault"),
            }
        };
        write_frame(&mut pipe, &serde_json::to_vec(&Announcement::Autofill)?).await?;
        Ok(Some(Self(pipe)))
    }

    /// # Errors
    /// Fails when the application closes the connection without an answer.
    pub async fn ask(&mut self, request: &Request) -> Result<Reply> {
        write_frame(&mut self.0, &serde_json::to_vec(request)?).await?;
        let reply = read_frame(&mut self.0)
            .await?
            .context("Harbor Vault closed the request")?;
        Ok(serde_json::from_slice(&reply)?)
    }
}

/// Gives Windows the websites and account names of the passkeys to offer. Does nothing when the
/// provider package is not installed.
///
/// # Errors
/// Fails when the provider process does not start or reports a failure.
pub fn publish(passkeys: &[Passkey]) -> Result<()> {
    let provider = PathBuf::from(std::env::var_os("LOCALAPPDATA").context("No local data folder")?)
        .join(r"Microsoft\WindowsApps\harbor-vault-passkey.exe");
    // An execution alias is a link that only starting it can follow.
    if provider.symlink_metadata().is_err() {
        return Ok(());
    }
    let mut child = Command::new(provider)
        .arg("sync")
        .stdin(Stdio::piped())
        .spawn()
        .context("Cannot start the passkey provider")?;
    child
        .stdin
        .take()
        .context("The passkey provider takes no input")?
        .write_all(&serde_json::to_vec(passkeys)?)?;
    anyhow::ensure!(
        child.wait()?.success(),
        "Windows did not accept the passkey list"
    );
    Ok(())
}
