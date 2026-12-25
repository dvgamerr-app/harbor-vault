//! Native SDK IPC backends over the protected Windows transport, without account authorization.
use crate::native_messaging::{self, Announcement, ClientId, Event, Server};
use anyhow::{Context, Result};
use bitwarden_ipc::{
    BroadcastGroup, BroadcastResolution, CommunicationBackend, CommunicationBackendReceiver,
    Endpoint, ErrorKind, HostId, InMemorySessionRepository, IncomingMessage, IpcClientImpl,
    IpcErrorKind, NoiseCryptoProvider, NoiseCryptoProviderState, OutgoingMessage, Source,
};
use bitwarden_shared_unlock::{SharedUnlockDriver, SharedUnlockPeer};
use serde::Serialize;
use std::{collections::BTreeMap, fmt, io, path::Path, sync::Arc};
use tokio::{
    sync::{Mutex, broadcast, mpsc, oneshot, watch},
    task::JoinHandle,
};

/// The two original desktop SDK endpoints, retained within the native process.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LocalEndpoint {
    Main,
    Renderer,
}
impl LocalEndpoint {
    fn index(self) -> usize {
        match self {
            Self::Main => 0,
            Self::Renderer => 1,
        }
    }
    fn source(self) -> Source {
        match self {
            Self::Main => Source::DesktopMain,
            Self::Renderer => Source::DesktopRenderer,
        }
    }
}

/// Payload-free transport failures, classified for the SDK's long-lived processing loop.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Error {
    Closed,
    Unreachable,
    Backpressure,
    Lagged,
    InvalidMessage,
    UnsupportedDestination,
    Transport,
}
impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Closed => "Native IPC host is closed",
            Self::Unreachable => "Native IPC destination is unreachable",
            Self::Backpressure => "Native IPC queue is full",
            Self::Lagged => "Native IPC receiver lagged",
            Self::InvalidMessage => "Invalid or oversized native IPC message",
            Self::UnsupportedDestination => "Unsupported native IPC destination",
            Self::Transport => "Native IPC transport could not queue the message",
        })
    }
}
impl std::error::Error for Error {}
impl IpcErrorKind for Error {
    fn kind(&self) -> ErrorKind {
        match self {
            Self::Closed => ErrorKind::Fatal,
            Self::Unreachable => ErrorKind::Unreachable,
            _ => ErrorKind::Other,
        }
    }
}

enum Command {
    Send {
        client: i32,
        payload: String,
        reply: oneshot::Sender<std::result::Result<(), Error>>,
    },
    Resolve {
        reply: oneshot::Sender<BroadcastResolution>,
    },
}
struct State {
    commands: mpsc::Sender<Command>,
    incoming: [broadcast::Sender<IncomingMessage>; 2],
    stopped: watch::Sender<bool>,
}

/// A cloneable transport view. Application messages should use the host's Noise client.
#[derive(Clone)]
pub struct Backend {
    state: Arc<State>,
    local: LocalEndpoint,
}
impl fmt::Debug for Backend {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Backend")
            .field("local", &self.local)
            .field("closed", &*self.state.stopped.borrow())
            .finish()
    }
}
/// One subscriber buffers independently from the time it is created.
pub struct Receiver {
    messages: Mutex<broadcast::Receiver<IncomingMessage>>,
    stopped: watch::Receiver<bool>,
}
impl fmt::Debug for Receiver {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Receiver")
            .field("closed", &*self.stopped.borrow())
            .finish()
    }
}
async fn stopped(mut state: watch::Receiver<bool>) {
    loop {
        if *state.borrow_and_update() {
            return;
        }
        if state.changed().await.is_err() {
            return;
        }
    }
}
impl CommunicationBackendReceiver for Receiver {
    type ReceiveError = Error;
    async fn receive(&self) -> std::result::Result<IncomingMessage, Error> {
        let mut messages = self.messages.lock().await;
        tokio::select! {biased;
            _=stopped(self.stopped.clone())=>Err(Error::Closed),
            message=messages.recv()=>message.map_err(|error|match error {broadcast::error::RecvError::Closed=>Error::Closed,broadcast::error::RecvError::Lagged(_)=>Error::Lagged}),
        }
    }
}

#[derive(Serialize)]
struct WireMessage<'a> {
    destination: &'a Endpoint,
    payload: &'a [u8],
    #[serde(skip_serializing_if = "Option::is_none")]
    topic: Option<&'a str>,
}
#[derive(Serialize)]
struct Envelope<'a> {
    #[serde(rename = "type")]
    kind: &'static str,
    message: WireMessage<'a>,
    #[serde(rename = "originalSource", skip_serializing_if = "Option::is_none")]
    original_source: Option<Source>,
}
struct FrameBuffer(Vec<u8>);
impl io::Write for FrameBuffer {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        if self
            .0
            .len()
            .checked_add(bytes.len())
            .is_none_or(|size| size > native_messaging::MAX_FRAME_BYTES)
        {
            return Err(io::Error::other("Native IPC frame exceeds its size limit"));
        }
        self.0.extend_from_slice(bytes);
        Ok(bytes.len())
    }
    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}
fn encode(message: &OutgoingMessage, local: LocalEndpoint) -> std::result::Result<String, Error> {
    let mut bytes = FrameBuffer(Vec::new());
    let renderer = local == LocalEndpoint::Renderer;
    let envelope = Envelope {
        kind: if renderer {
            "forwarded-bitwarden-ipc-message"
        } else {
            "bitwarden-ipc-message"
        },
        message: WireMessage {
            destination: &message.destination,
            payload: &message.payload,
            topic: message.topic.as_deref(),
        },
        original_source: renderer.then_some(Source::DesktopRenderer),
    };
    serde_json::to_writer(&mut bytes, &envelope).map_err(|_| Error::InvalidMessage)?;
    String::from_utf8(bytes.0).map_err(|_| Error::InvalidMessage)
}
impl CommunicationBackend for Backend {
    type SendError = Error;
    type Receiver = Receiver;
    async fn send(&self, message: OutgoingMessage) -> std::result::Result<(), Error> {
        if *self.state.stopped.borrow() {
            return Err(Error::Closed);
        }
        let local = match &message.destination {
            Endpoint::DesktopMain => Some(LocalEndpoint::Main),
            Endpoint::DesktopRenderer => Some(LocalEndpoint::Renderer),
            _ => None,
        };
        if let Some(target) = local {
            if target == self.local {
                return Err(Error::UnsupportedDestination);
            }
            if message.payload.len() > native_messaging::MAX_FRAME_BYTES
                || message
                    .topic
                    .as_ref()
                    .is_some_and(|topic| topic.len() > native_messaging::MAX_FRAME_BYTES)
            {
                return Err(Error::InvalidMessage);
            }
            return self.state.incoming[target.index()]
                .send(IncomingMessage {
                    payload: message.payload,
                    destination: message.destination,
                    source: self.local.source(),
                    topic: message.topic,
                })
                .map(|_| ())
                .map_err(|_| Error::Unreachable);
        }
        let id = match &message.destination {
            Endpoint::BrowserBackground { id: HostId::Id(id) }
            | Endpoint::Cli { id: HostId::Id(id) } => *id,
            _ => return Err(Error::UnsupportedDestination),
        };
        let payload = encode(&message, self.local)?;
        let (reply, received) = oneshot::channel();
        self.state
            .commands
            .try_send(Command::Send {
                client: id,
                payload,
                reply,
            })
            .map_err(|error| match error {
                mpsc::error::TrySendError::Full(_) => Error::Backpressure,
                mpsc::error::TrySendError::Closed(_) => Error::Closed,
            })?;
        received.await.map_err(|_| Error::Closed)?
    }
    async fn resolve(&self, group: &BroadcastGroup) -> BroadcastResolution {
        if *self.state.stopped.borrow()
            || self.local != LocalEndpoint::Main
            || !matches!(group, BroadcastGroup::AllBrowserBackground)
        {
            return BroadcastResolution::Unsupported;
        }
        let (reply, received) = oneshot::channel();
        if self
            .state
            .commands
            .try_send(Command::Resolve { reply })
            .is_err()
        {
            return BroadcastResolution::Unsupported;
        }
        received.await.unwrap_or(BroadcastResolution::Unsupported)
    }
    async fn subscribe(&self) -> Receiver {
        Receiver {
            messages: Mutex::new(self.state.incoming[self.local.index()].subscribe()),
            stopped: self.state.stopped.subscribe(),
        }
    }
}

/// Production Noise client with the pinned SDK's in-memory per-peer sessions.
pub type NativeClient = IpcClientImpl<
    NoiseCryptoProvider,
    Backend,
    InMemorySessionRepository<NoiseCryptoProviderState>,
>;

/// Stops this host and all of its backends, including copies held by SDK tasks.
#[derive(Clone, Debug)]
pub struct Stop {
    stopped: watch::Sender<bool>,
}
impl Stop {
    pub fn stop(&self) {
        self.stopped.send_replace(true);
    }
    pub fn is_stopped(&self) -> bool {
        *self.stopped.borrow()
    }
    pub(crate) fn subscribe(&self) -> watch::Receiver<bool> {
        self.stopped.subscribe()
    }
}

/// Owns one protected pipe, the router, and exactly one SDK client per local endpoint.
pub struct Host {
    state: Arc<State>,
    clients: [Arc<NativeClient>; 2],
    task: Option<JoinHandle<Result<()>>>,
}
impl fmt::Debug for Host {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Host")
            .field("closed", &*self.state.stopped.borrow())
            .finish()
    }
}
impl Host {
    /// Starts a scoped native host on the current Tokio runtime; clients start separately. Only the
    /// proxy installed beside this program may connect.
    /// # Errors
    /// Reports pipe/security creation failure without registering any browser host.
    pub fn start(scope: &Path) -> Result<Self> {
        let (events, received) = mpsc::channel(native_messaging::CHANNEL_CAPACITY);
        let proxy = crate::browser_host::proxy()?;
        let server = Server::start(scope, Some(proxy), events)?;
        let (commands, input) = mpsc::channel(native_messaging::CHANNEL_CAPACITY);
        let (main, _) = broadcast::channel(native_messaging::CHANNEL_CAPACITY);
        let (renderer, _) = broadcast::channel(native_messaging::CHANNEL_CAPACITY);
        let (stop, _) = watch::channel(false);
        let state = Arc::new(State {
            commands,
            incoming: [main, renderer],
            stopped: stop,
        });
        let clients = [LocalEndpoint::Main, LocalEndpoint::Renderer].map(|local| {
            Arc::new(IpcClientImpl::new(
                NoiseCryptoProvider::new(),
                Backend {
                    state: state.clone(),
                    local,
                },
                InMemorySessionRepository::default(),
            ))
        });
        let task = tokio::spawn(route(server, state.clone(), received, input));
        Ok(Self {
            state,
            clients,
            task: Some(task),
        })
    }
    pub fn backend(&self, local: LocalEndpoint) -> Backend {
        Backend {
            state: self.state.clone(),
            local,
        }
    }
    pub fn client(&self, local: LocalEndpoint) -> Arc<NativeClient> {
        self.clients[local.index()].clone()
    }
    /// Creates the source shared-unlock peer over the renderer's encrypted SDK client.
    /// The caller must set destinations before start and own its cancellation/account guards.
    pub fn create_peer<D: SharedUnlockDriver + Send + Sync + 'static>(
        &self,
        driver: D,
    ) -> SharedUnlockPeer<D> {
        SharedUnlockPeer::create(driver, self.client(LocalEndpoint::Renderer))
    }
    pub fn stop(&self) {
        self.state.stopped.send_replace(true);
    }
    pub fn stop_signal(&self) -> Stop {
        Stop {
            stopped: self.state.stopped.clone(),
        }
    }
    /// Stops routing, wakes subscribers and waits for all pipe handles to close.
    /// # Errors
    /// Reports router/listener failures after releasing the owned transport.
    pub async fn close(mut self) -> Result<()> {
        self.stop();
        if let Some(task) = self.task.take() {
            task.await.context("Native IPC router task failed")??;
        }
        Ok(())
    }
}
impl Drop for Host {
    fn drop(&mut self) {
        self.stop();
    }
}

fn incoming(
    state: &State,
    roles: &BTreeMap<i32, Announcement>,
    client: ClientId,
    payload: &str,
) -> std::result::Result<(), Error> {
    let mut envelope: serde_json::Value =
        serde_json::from_str(payload).map_err(|_| Error::InvalidMessage)?;
    if envelope["type"].as_str() != Some("bitwarden-ipc-message") {
        return Ok(());
    }
    let message: OutgoingMessage =
        serde_json::from_value(envelope["message"].take()).map_err(|_| Error::InvalidMessage)?;
    let target = match message.destination {
        Endpoint::DesktopMain => LocalEndpoint::Main,
        Endpoint::DesktopRenderer => LocalEndpoint::Renderer,
        _ => return Ok(()),
    };
    let source = match roles.get(&client.get()) {
        Some(Announcement::Cli) => Source::Cli {
            id: HostId::Id(client.get()),
        },
        Some(_) => Source::BrowserBackground {
            id: HostId::Id(client.get()),
        },
        None => return Err(Error::Unreachable),
    };
    state.incoming[target.index()]
        .send(IncomingMessage {
            payload: message.payload,
            destination: message.destination,
            source,
            topic: message.topic,
        })
        .map(|_| ())
        .map_err(|_| Error::Unreachable)
}
async fn route(
    server: Server,
    state: Arc<State>,
    mut events: mpsc::Receiver<Event>,
    mut commands: mpsc::Receiver<Command>,
) -> Result<()> {
    let mut roles = BTreeMap::new();
    let stop = state.stopped.subscribe();
    let outcome:Result<()>=async {loop {tokio::select! {
        _=stopped(stop.clone())=>break,
        event=events.recv()=>match event.context("Native IPC event stream closed")? {
            Event::Connected {client,announcement}=>{roles.insert(client.get(),announcement);},
            Event::Disconnected {client}=>{roles.remove(&client.get());},
            Event::Message {client,payload}=>{if let Err(error)=incoming(&state,&roles,client,&payload){eprintln!("Native IPC message rejected: {error}");}},
            Event::ListenerError {message}=>anyhow::bail!("Native IPC listener failed: {message}"),
        },
        command=commands.recv()=>match command.context("Native IPC command stream closed")? {
            Command::Send {client,payload,reply}=>{
                let target=server.client_ids()?.into_iter().find(|id|id.get()==client);
                let result=match target {Some(id)=>server.send_to(id,&payload).map_err(|_|Error::Transport),None=>Err(Error::Unreachable)};
                let _=reply.send(result);
            },
            Command::Resolve {reply}=>{
                let mut ids=server.client_ids()?;ids.sort_unstable_by_key(|id|id.get());
                let endpoints=ids.into_iter().filter(|id|roles.get(&id.get()).is_some_and(|role|!matches!(role,Announcement::Cli))).map(|id|Endpoint::BrowserBackground {id:HostId::Id(id.get())}).collect();
                let _=reply.send(BroadcastResolution::Endpoints(endpoints));
            },
        },
    }}Ok(())}.await;
    state.stopped.send_replace(true);
    let closed = server.close().await;
    match (outcome, closed) {
        (Err(error), Err(close)) => {
            Err(error.context(format!("Native IPC teardown also failed: {close:#}")))
        }
        (Err(error), _) | (_, Err(error)) => Err(error),
        _ => Ok(()),
    }
}
