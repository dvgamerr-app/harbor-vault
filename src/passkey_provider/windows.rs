//! The named pipe between the application and the provider process that Windows starts.
use super::{Approval, Reply, Request, signed};
use crate::{
    native_messaging::{Announcement, ClientId, Event, Server, pipe_name, read_frame, write_frame},
    passkey::Passkey,
};
use anyhow::{Context, Result};
use sha2::{Digest, Sha256};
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

fn scope() -> Result<PathBuf> {
    Ok(crate::native_messaging::default_scope()?.with_file_name("passkey"))
}

struct Waiting {
    /// Identifies the request that Windows Hello has to confirm.
    hash: [u8; 32],
    task: AbortHandle,
    verified: Option<oneshot::Sender<()>>,
}

pub(super) async fn listen(
    unlocked: &AtomicBool,
    approvals: &mpsc::Sender<Approval>,
) -> Result<()> {
    let (events, mut received) = mpsc::channel(8);
    let server = Arc::new(Server::start(&scope()?, None, events)?);
    let mut waiting: HashMap<ClientId, Waiting> = HashMap::new();
    while let Some(event) = received.recv().await {
        match event {
            Event::Connected { .. } => {}
            Event::Message { client, payload } => match serde_json::from_str(&payload) {
                Ok(Request::Unlocked) => {
                    let unlocked = unlocked.load(Ordering::Relaxed);
                    send(&server, client, &Reply::Unlocked(unlocked));
                }
                Ok(Request::Ask {
                    operation,
                    encoded,
                    signature,
                }) if !waiting.contains_key(&client) => {
                    let hash = Sha256::digest(&encoded).into();
                    let question = signed::verify_request(&hash, &signature)
                        .and_then(|()| signed::question(operation, &encoded))
                        .and_then(|question| question.context("Unsupported key type"));
                    let question = match question {
                        Ok(question) => question,
                        Err(error) => {
                            eprintln!("Refused a passkey request: {error:#}");
                            send(&server, client, &Reply::Failed);
                            continue;
                        }
                    };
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
                            hash,
                            task: task.abort_handle(),
                            verified: Some(verified),
                        },
                    );
                }
                Ok(Request::Verified(signature)) if waiting.contains_key(&client) => {
                    let request = waiting.get_mut(&client).expect("Checked above");
                    if let Err(error) = signed::verify_user(&request.hash, &signature) {
                        eprintln!("Refused a Windows Hello result: {error:#}");
                        // As below, this ends the request in the window.
                        request.task.abort();
                        send(&server, client, &Reply::Failed);
                    } else if let Some(verified) = request.verified.take() {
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

/// Gives Windows the websites and account names of the passkeys to offer. False when the provider
/// package is not installed, so nothing was sent.
///
/// # Errors
/// Fails when the provider process does not start or reports a failure.
pub fn publish(passkeys: &[Passkey]) -> Result<bool> {
    const TIMEOUT: Duration = Duration::from_secs(30);
    let provider = PathBuf::from(std::env::var_os("LOCALAPPDATA").context("No local data folder")?)
        .join(r"Microsoft\WindowsApps\harbor-vault-passkey.exe");
    // An execution alias is a link that only starting it can follow.
    if provider.symlink_metadata().is_err() {
        return Ok(false);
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
    let deadline = std::time::Instant::now() + TIMEOUT;
    let status = loop {
        if let Some(status) = child.try_wait()? {
            break status;
        }
        if std::time::Instant::now() >= deadline {
            child.kill()?;
            child.wait()?;
            anyhow::bail!("The passkey provider did not finish");
        }
        std::thread::sleep(Duration::from_millis(100));
    };
    anyhow::ensure!(status.success(), "Windows did not accept the passkey list");
    Ok(true)
}
