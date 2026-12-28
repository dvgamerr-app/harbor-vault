//! Local Windows pipe listener and native-host proxy; neither registers a browser host.
mod client;
pub(crate) use client::client_program;
mod security;
use super::{Announcement, CHANNEL_CAPACITY, MAX_FRAME_BYTES, read_frame, write_frame};
use anyhow::{Context, Result, ensure};
use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use security::Security;
use sha2::{Digest, Sha256};
use std::{
    collections::HashMap,
    fmt,
    path::{Path, PathBuf},
    sync::{Arc, Mutex},
    time::Duration,
};
use tokio::{
    io::{AsyncRead, AsyncWrite},
    net::windows::named_pipe::{ClientOptions, NamedPipeClient, NamedPipeServer},
    sync::{broadcast, mpsc, watch},
    task::{JoinHandle, JoinSet},
};

/// An ID assigned by this listener, never taken from a client's message.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct ClientId(i32);
impl ClientId {
    pub fn get(self) -> i32 {
        self.0
    }
}
/// Connection-bound host events, with announcement delivered before any data.
pub enum Event {
    Connected {
        client: ClientId,
        announcement: Announcement,
    },
    Message {
        client: ClientId,
        payload: String,
    },
    Disconnected {
        client: ClientId,
    },
    ListenerError {
        message: String,
    },
}
impl fmt::Debug for Event {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Connected {
                client,
                announcement,
            } => f
                .debug_struct("Connected")
                .field("client", client)
                .field("announcement", announcement)
                .finish(),
            Self::Message { client, payload } => f
                .debug_struct("Message")
                .field("client", client)
                .field("payload_bytes", &payload.len())
                .finish(),
            Self::Disconnected { client } => f
                .debug_struct("Disconnected")
                .field("client", client)
                .finish(),
            Self::ListenerError { message } => f
                .debug_struct("ListenerError")
                .field("message", message)
                .finish(),
        }
    }
}
type Clients = Arc<Mutex<HashMap<ClientId, mpsc::Sender<String>>>>;
struct Listener {
    name: String,
    program: Option<PathBuf>,
    security: Security,
    clients: Clients,
    broadcasts: broadcast::Sender<String>,
    events: mpsc::Sender<Event>,
    stop: watch::Sender<bool>,
    stopped: watch::Receiver<bool>,
}
struct Registration {
    clients: Clients,
    id: ClientId,
}
impl Drop for Registration {
    fn drop(&mut self) {
        // A canceled/panicking connection must also lose its targeted sender.
        self.clients
            .lock()
            .unwrap_or_else(|error| error.into_inner())
            .remove(&self.id);
    }
}
/// Owns the listener and all accepted clients on one protected, product-scoped pipe.
pub struct Server {
    name: String,
    clients: Clients,
    broadcast: broadcast::Sender<String>,
    stop: watch::Sender<bool>,
    task: Option<JoinHandle<Result<()>>>,
}
impl Server {
    /// Starts on the current Tokio runtime, rejecting a pre-existing pipe instance. Only processes
    /// of `program` may connect when it is given.
    /// # Errors
    /// Reports invalid scope, security descriptor and pipe creation failures before returning.
    pub fn start(
        scope: &Path,
        program: Option<PathBuf>,
        events: mpsc::Sender<Event>,
    ) -> Result<Self> {
        let name = pipe_name(scope)?;
        let security = Security::current_user()?;
        let first = security.create(&name, true)?;
        let clients = Clients::default();
        let (broadcast, _) = broadcast::channel(CHANNEL_CAPACITY);
        let (stop, stopped) = watch::channel(false);
        let listener = Listener {
            name: name.clone(),
            program,
            security,
            clients: clients.clone(),
            broadcasts: broadcast.clone(),
            events,
            stop: stop.clone(),
            stopped,
        };
        let task = tokio::spawn(listen(first, listener));
        Ok(Self {
            name,
            clients,
            broadcast,
            stop,
            task: Some(task),
        })
    }
    pub fn name(&self) -> &str {
        &self.name
    }
    /// Returns only currently announced connections.
    /// # Errors
    /// Reports a poisoned client registry.
    pub fn client_ids(&self) -> Result<Vec<ClientId>> {
        Ok(self
            .clients
            .lock()
            .map_err(|_| anyhow::anyhow!("Native client registry is unavailable"))?
            .keys()
            .copied()
            .collect())
    }
    /// Queues one UTF-8 message for a specific live connection, without broadcasting it.
    /// # Errors
    /// Rejects oversized messages, disconnected clients and full queues.
    pub fn send_to(&self, client: ClientId, payload: &str) -> Result<()> {
        ensure!(
            payload.len() <= MAX_FRAME_BYTES,
            "Native frame exceeds 1 MiB"
        );
        let sender = self
            .clients
            .lock()
            .map_err(|_| anyhow::anyhow!("Native client registry is unavailable"))?
            .get(&client)
            .cloned()
            .context("Native client is no longer connected")?;
        sender
            .try_send(payload.to_owned())
            .map_err(|error| match error {
                mpsc::error::TrySendError::Full(_) => {
                    anyhow::anyhow!("Native client queue is full")
                }
                mpsc::error::TrySendError::Closed(_) => {
                    anyhow::anyhow!("Native client is no longer connected")
                }
            })
    }
    /// Broadcasts a bounded message; zero announced receivers is a successful no-op.
    /// # Errors
    /// Rejects oversized frames.
    pub fn broadcast(&self, payload: &str) -> Result<usize> {
        ensure!(
            payload.len() <= MAX_FRAME_BYTES,
            "Native frame exceeds 1 MiB"
        );
        Ok(self.broadcast.send(payload.to_owned()).unwrap_or(0))
    }
    pub fn stop(&self) {
        self.stop.send_replace(true);
    }
    /// Stops accepting and waits for all owned connection tasks to release their handles.
    /// # Errors
    /// Reports listener/task failures after shutting down its clients.
    pub async fn close(mut self) -> Result<()> {
        self.stop();
        if let Some(task) = self.task.take() {
            task.await.context("Native listener task failed")??;
        }
        Ok(())
    }
}
impl Drop for Server {
    fn drop(&mut self) {
        self.stop();
    }
}

async fn canceled(mut stop: watch::Receiver<bool>) {
    if *stop.borrow() {
        return;
    }
    while stop.changed().await.is_ok() {
        if *stop.borrow() {
            return;
        }
    }
}
async fn event(
    events: &mpsc::Sender<Event>,
    stop: &watch::Receiver<bool>,
    value: Event,
) -> Result<bool> {
    tokio::select! {
        _=canceled(stop.clone())=>Ok(false),
        result=events.send(value)=>{result.context("Native host event consumer closed")?;Ok(true)}
    }
}
async fn listen(mut pending: NamedPipeServer, listener: Listener) -> Result<()> {
    let Listener {
        name,
        program,
        security,
        clients,
        broadcasts,
        events,
        stop,
        stopped,
    } = listener;
    let mut next = Some(1_i32);
    let mut tasks = JoinSet::new();
    let outcome:Result<()>=async {
        loop {
            tokio::select! {
                _=canceled(stopped.clone())=>break,
                result=pending.connect()=>{
                    result.context("Cannot accept native client")?;
                    // Too many open connections must not end the listener; one closes sooner or later.
                    let replacement=loop {
                        match security.create(&name,false) {
                            Ok(replacement)=>break replacement,
                            Err(error)=>eprintln!("Cannot accept another native client yet: {error:#}"),
                        }
                        tokio::select! {
                            _=canceled(stopped.clone())=>return Ok(()),
                            ()=tokio::time::sleep(Duration::from_secs(1))=>{}
                        }
                    };
                    let stream=std::mem::replace(&mut pending,replacement);
                    if let Some(program)=&program && let Err(error)=client::ensure_program(&stream,program) {
                        eprintln!("Refused a native client: {error:#}");
                        continue;
                    }
                    let value=next.context("Native client IDs exhausted")?;
                    next=value.checked_add(1);
                    let id=ClientId(value);
                    tasks.spawn(connection(stream,id,clients.clone(),broadcasts.subscribe(),events.clone(),stopped.clone()));
                }
                Some(result)=tasks.join_next(),if !tasks.is_empty()=>{
                    match result {Ok(Ok(()))=>{},Ok(Err(error))=>eprintln!("Native messaging connection closed: {error:#}"),Err(error)=>eprintln!("Native messaging connection task failed: {error}")}
                }
            }
        }
        Ok(())
    }.await;
    stop.send_replace(true);
    drop(pending);
    while let Some(result) = tasks.join_next().await {
        match result {
            Ok(Ok(())) => {}
            Ok(Err(error)) => eprintln!("Native messaging connection closed: {error:#}"),
            Err(error) => eprintln!("Native messaging connection task failed: {error}"),
        }
    }
    if let Err(error) = &outcome
        && events
            .try_send(Event::ListenerError {
                message: format!("{error:#}"),
            })
            .is_err()
    {
        eprintln!("Native listener failed: {error:#}");
    }
    outcome
}
async fn connection(
    mut pipe: NamedPipeServer,
    id: ClientId,
    clients: Clients,
    mut broadcasts: broadcast::Receiver<String>,
    events: mpsc::Sender<Event>,
    stop: watch::Receiver<bool>,
) -> Result<()> {
    let first = tokio::select! {_=canceled(stop.clone())=>return Ok(()),frame=tokio::time::timeout(Duration::from_secs(10),read_frame(&mut pipe))=>frame.context("Native client did not announce itself")??};
    let Some(first) = first else { return Ok(()) };
    let announcement: Announcement = serde_json::from_slice(&first)
        .map_err(|_| anyhow::anyhow!("Invalid native client announcement"))?;
    let (sender, mut outgoing) = mpsc::channel::<String>(CHANNEL_CAPACITY);
    clients
        .lock()
        .map_err(|_| anyhow::anyhow!("Native client registry is unavailable"))?
        .insert(id, sender);
    let registration = Registration { clients, id };
    let result:Result<()>=async {
        if !event(&events,&stop,Event::Connected{client:id,announcement}).await? {return Ok(());}
        let (mut input,mut output)=tokio::io::split(pipe);
        let receive=async {
            while let Some(payload)=read_frame(&mut input).await? {
                let payload=String::from_utf8(payload).context("Native client sent invalid UTF-8")?;
                if !event(&events,&stop,Event::Message{client:id,payload}).await? {break;}
            }
            Ok::<(),anyhow::Error>(())
        };
        let send=async {
            loop {
                let payload=tokio::select! {
                    payload=outgoing.recv()=>match payload {Some(payload)=>payload,None=>return Ok(())},
                    payload=broadcasts.recv()=>match payload {Ok(payload)=>payload,Err(error)=>return Err(anyhow::anyhow!("Native broadcast queue closed or lagged: {error}"))},
                };
                write_frame(&mut output,payload.as_bytes()).await?;
            }
        };
        // Both directions retain partial-frame state until the whole connection closes.
        tokio::select! {_=canceled(stop.clone())=>Ok(()),result=receive=>result,result=send=>result}
    }.await;
    drop(registration);
    event(&events, &stop, Event::Disconnected { client: id }).await?;
    result
}

/// Product-local scope shared by the application and its native-host binary.
/// # Errors
/// Rejects missing or relative LOCALAPPDATA.
pub fn default_scope() -> Result<PathBuf> {
    let root =
        PathBuf::from(std::env::var_os("LOCALAPPDATA").context("LOCALAPPDATA is unavailable")?);
    ensure!(root.is_absolute(), "LOCALAPPDATA must be absolute");
    Ok(root.join("Harbor Vault").join("native-messaging"))
}
/// Builds an isolated Harbor pipe name, distinct from installed Bitwarden sockets.
/// # Errors
/// Rejects relative or empty scopes.
pub fn pipe_name(scope: &Path) -> Result<String> {
    ensure!(scope.is_absolute(), "Native IPC scope must be absolute");
    let hash = URL_SAFE_NO_PAD.encode(Sha256::digest(
        scope.as_os_str().to_string_lossy().as_bytes(),
    ));
    Ok(format!(r"\\.\pipe\{hash}.s.harbor-vault"))
}
async fn connect(name: &str) -> Result<NamedPipeClient> {
    tokio::time::timeout(Duration::from_secs(5), async {
        loop {
            match ClientOptions::new().open(name) {
                Ok(client) => return Ok(client),
                Err(error) if error.raw_os_error() == Some(231) => {
                    tokio::time::sleep(Duration::from_millis(25)).await
                }
                Err(error) => return Err(error),
            }
        }
    })
    .await
    .context("Native messaging pipe remained busy")?
    .context("Cannot connect to the native messaging host")
}
/// Announces the browser/CLI before forwarding native-endian stdin/stdout frames.
/// # Errors
/// Reports connection, malformed frame/UTF-8, size and stream failures without logging payloads.
pub async fn proxy(
    scope: &Path,
    announcement: &Announcement,
    mut input: impl AsyncRead + Unpin,
    mut output: impl AsyncWrite + Unpin,
) -> Result<()> {
    let mut pipe = connect(&pipe_name(scope)?).await?;
    write_frame(&mut pipe, &serde_json::to_vec(announcement)?).await?;
    write_frame(&mut output, br#"{"command":"connected"}"#).await?;
    let (mut reader, mut writer) = tokio::io::split(pipe);
    let from_browser = async {
        while let Some(payload) = read_frame(&mut input).await? {
            std::str::from_utf8(&payload).context("Native input is not UTF-8")?;
            write_frame(&mut writer, &payload).await?;
        }
        Ok::<(), anyhow::Error>(())
    };
    let from_host = async {
        while let Some(payload) = read_frame(&mut reader).await? {
            std::str::from_utf8(&payload).context("Native host sent invalid UTF-8")?;
            write_frame(&mut output, &payload).await?;
        }
        write_frame(&mut output, br#"{"command":"disconnected"}"#).await
    };
    tokio::select! {result=from_browser=>result,result=from_host=>result}
}
