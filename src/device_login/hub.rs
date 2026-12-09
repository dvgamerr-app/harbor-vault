//! Bounded anonymous SignalR MessagePack transport; notifications never authenticate a login.
use crate::login_challenge::LoginControl;
use anyhow::{Context, Result, ensure};
use serde::{
    Deserialize, Deserializer,
    de::{IgnoredAny, SeqAccess, Visitor},
};
use std::{
    fmt,
    io::{self, Cursor},
    net::{TcpStream, ToSocketAddrs},
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
        mpsc::{self, Receiver, TryRecvError},
    },
    time::{Duration, Instant},
};
use tungstenite::{
    Connector, Message, WebSocket, client_tls_with_config, protocol::WebSocketConfig,
    stream::MaybeTlsStream,
};

const MAX_FRAME: usize = 64 * 1024;
const HANDSHAKE_TIMEOUT: Duration = Duration::from_secs(15);
const READ_TIMEOUT: Duration = Duration::from_millis(200);
type Socket = WebSocket<MaybeTlsStream<TcpStream>>;

pub(super) enum Event {
    Approved,
    Failed(String),
}
pub(super) struct Hub {
    stop: Arc<AtomicBool>,
    events: Receiver<Event>,
}
impl Drop for Hub {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Release);
    }
}
impl Hub {
    pub(super) fn start(
        url: reqwest::Url,
        id: String,
        control: Arc<LoginControl>,
        expires: Option<Instant>,
    ) -> Self {
        Self::start_with(url, id, control, expires, None)
    }
    fn start_with(
        url: reqwest::Url,
        id: String,
        control: Arc<LoginControl>,
        expires: Option<Instant>,
        connector: Option<Connector>,
    ) -> Self {
        let stop = Arc::new(AtomicBool::new(false));
        let stopped = stop.clone();
        let (sender, events) = mpsc::sync_channel(1);
        std::thread::spawn(move || {
            let result = listen(url, &id, &control, expires, &stopped, connector);
            if !stopped.load(Ordering::Acquire) && control.check().is_ok() {
                let event = match result {
                    Ok(()) => Event::Approved,
                    Err(error) => Event::Failed(format!("{error:#}")),
                };
                let _ = sender.try_send(event);
            }
        });
        Self { stop, events }
    }
    pub(super) fn event(&self) -> Option<Event> {
        match self.events.try_recv() {
            Ok(event) => Some(event),
            Err(TryRecvError::Empty) => None,
            Err(TryRecvError::Disconnected) => Some(Event::Failed(
                "Login notification worker stopped unexpectedly. Resend the notification".into(),
            )),
        }
    }
}

fn alive(control: &LoginControl, expires: Option<Instant>, stop: &AtomicBool) -> Result<()> {
    control.check()?;
    ensure!(
        !stop.load(Ordering::Acquire),
        "Login notification connection stopped"
    );
    ensure!(
        expires.is_none_or(|expires| Instant::now() < expires),
        "Login request expired. Sign in again"
    );
    Ok(())
}
fn timeout(socket: &Socket, read: Duration) -> Result<()> {
    let stream = match socket.get_ref() {
        MaybeTlsStream::Rustls(stream) => &stream.sock,
        _ => anyhow::bail!("Login notifications require TLS"),
    };
    stream.set_read_timeout(Some(read))?;
    stream.set_write_timeout(Some(Duration::from_secs(2)))?;
    Ok(())
}
fn read(socket: &mut Socket) -> Result<Option<Message>> {
    match socket.read() {
        Ok(message) => Ok(Some(message)),
        Err(tungstenite::Error::Io(error))
            if matches!(
                error.kind(),
                io::ErrorKind::WouldBlock | io::ErrorKind::TimedOut
            ) =>
        {
            Ok(None)
        }
        Err(_) => {
            anyhow::bail!("Login notification connection was interrupted. Resend the notification")
        }
    }
}
fn listen(
    url: reqwest::Url,
    id: &str,
    control: &LoginControl,
    expires: Option<Instant>,
    stop: &AtomicBool,
    connector: Option<Connector>,
) -> Result<()> {
    ensure!(
        url.scheme() == "wss" && url.username().is_empty() && url.password().is_none(),
        "Invalid notification endpoint"
    );
    let host = url.host_str().context("Missing notification host")?;
    let addresses: Vec<_> = (host, url.port_or_known_default().unwrap_or(443))
        .to_socket_addrs()
        .map_err(|_| anyhow::anyhow!("Cannot resolve login notification host"))?
        .take(8)
        .collect();
    let connect_deadline = Instant::now() + HANDSHAKE_TIMEOUT;
    let mut connected = None;
    for address in addresses {
        alive(control, expires, stop)?;
        let remaining = connect_deadline.saturating_duration_since(Instant::now());
        if remaining.is_zero() {
            break;
        }
        if let Ok(stream) =
            TcpStream::connect_timeout(&address, remaining.min(Duration::from_secs(3)))
        {
            connected = Some(stream);
            break;
        }
    }
    let stream =
        connected.context("Cannot connect to login notifications. Resend the notification")?;
    stream.set_read_timeout(Some(HANDSHAKE_TIMEOUT))?;
    stream.set_write_timeout(Some(HANDSHAKE_TIMEOUT))?;
    let config = WebSocketConfig::default()
        .max_message_size(Some(MAX_FRAME))
        .max_frame_size(Some(MAX_FRAME))
        .read_buffer_size(8192)
        .write_buffer_size(0)
        .max_write_buffer_size(MAX_FRAME);
    let (mut socket, _) = client_tls_with_config(url.as_str(), stream, Some(config), connector)
        .map_err(|_| {
            anyhow::anyhow!("Cannot establish secure login notifications. Resend the notification")
        })?;
    timeout(&socket, READ_TIMEOUT)?;
    alive(control, expires, stop)?;
    socket
        .send(Message::Text(
            "{\"protocol\":\"messagepack\",\"version\":1}\u{1e}".into(),
        ))
        .map_err(|_| anyhow::anyhow!("Cannot start login notifications"))?;
    let handshake_deadline = Instant::now() + HANDSHAKE_TIMEOUT;
    let mut handshake = Vec::new();
    let mut frames = Vec::new();
    loop {
        alive(control, expires, stop)?;
        ensure!(
            Instant::now() < handshake_deadline,
            "Login notification handshake timed out"
        );
        let Some(message) = read(&mut socket)? else {
            continue;
        };
        match message {
            Message::Text(text) => handshake.extend_from_slice(text.as_bytes()),
            Message::Binary(bytes) => handshake.extend_from_slice(&bytes),
            Message::Ping(_) | Message::Pong(_) => {
                socket
                    .flush()
                    .context("Cannot acknowledge notification ping")?;
                continue;
            }
            _ => anyhow::bail!("Login notifications closed during handshake"),
        }
        if let Some(end) = handshake.iter().position(|&byte| byte == 0x1e) {
            ensure!(
                end <= 4096,
                "Login notification handshake exceeds its size limit"
            );
            let reply: serde_json::Value = serde_json::from_slice(&handshake[..end])
                .context("Invalid notification handshake")?;
            ensure!(
                reply.is_object() && reply.get("error").is_none(),
                "Server rejected the login notification protocol"
            );
            frames.extend_from_slice(&handshake[end + 1..]);
            break;
        }
        ensure!(
            handshake.len() <= 4096,
            "Login notification handshake exceeds its size limit"
        );
    }
    let mut received = Instant::now();
    let mut ping = Instant::now();
    loop {
        alive(control, expires, stop)?;
        if consume(&mut frames, id)? {
            return Ok(());
        }
        ensure!(
            received.elapsed() < Duration::from_secs(30),
            "Login notifications timed out. Resend the notification"
        );
        if ping.elapsed() >= Duration::from_secs(15) {
            socket
                .send(Message::Binary(vec![2, 0x91, 6].into()))
                .context("Cannot keep login notifications alive")?;
            ping = Instant::now();
        }
        let Some(message) = read(&mut socket)? else {
            continue;
        };
        received = Instant::now();
        match message {
            Message::Binary(bytes) => {
                ensure!(
                    frames.len() + bytes.len() <= MAX_FRAME * 2,
                    "Login notification buffer exceeds its size limit"
                );
                frames.extend_from_slice(&bytes);
            }
            Message::Ping(_) | Message::Pong(_) => {
                socket
                    .flush()
                    .context("Cannot acknowledge notification ping")?;
            }
            Message::Text(_) => anyhow::bail!("Expected MessagePack login notifications"),
            _ => anyhow::bail!("Login notification connection closed. Resend the notification"),
        }
    }
}

#[derive(Deserialize)]
struct Notification {
    #[serde(rename = "Type", alias = "type", alias = "TYPE")]
    kind: u8,
    #[serde(rename = "Payload", alias = "payload", alias = "PAYLOAD")]
    payload: Payload,
}
#[derive(Deserialize)]
struct Payload {
    #[serde(rename = "Id", alias = "id", alias = "ID")]
    id: String,
}
enum Packet {
    Notification(Notification),
    Other,
    Close,
}
impl<'de> Deserialize<'de> for Packet {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> std::result::Result<Self, D::Error> {
        struct PacketVisitor;
        impl<'de> Visitor<'de> for PacketVisitor {
            type Value = Packet;
            fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str("SignalR message array")
            }
            fn visit_seq<A: SeqAccess<'de>>(
                self,
                mut seq: A,
            ) -> std::result::Result<Packet, A::Error> {
                let kind: u8 = seq
                    .next_element()?
                    .ok_or_else(|| serde::de::Error::custom("Missing message type"))?;
                let result = if kind == 1 {
                    let _: IgnoredAny = seq
                        .next_element()?
                        .ok_or_else(|| serde::de::Error::custom("Missing headers"))?;
                    let _: IgnoredAny = seq
                        .next_element()?
                        .ok_or_else(|| serde::de::Error::custom("Missing invocation ID"))?;
                    let target: &str = seq
                        .next_element()?
                        .ok_or_else(|| serde::de::Error::custom("Missing invocation target"))?;
                    if target.eq_ignore_ascii_case("AuthRequestResponseRecieved") {
                        let arguments: Vec<Notification> =
                            seq.next_element()?.ok_or_else(|| {
                                serde::de::Error::custom("Missing notification arguments")
                            })?;
                        if arguments.len() != 1 {
                            return Err(serde::de::Error::custom(
                                "Invalid notification argument count",
                            ));
                        }
                        Packet::Notification(
                            arguments.into_iter().next().expect("Exactly one argument"),
                        )
                    } else {
                        Packet::Other
                    }
                } else if kind == 7 {
                    Packet::Close
                } else {
                    Packet::Other
                };
                while seq.next_element::<IgnoredAny>()?.is_some() {}
                Ok(result)
            }
        }
        deserializer.deserialize_seq(PacketVisitor)
    }
}
fn packet(bytes: &[u8]) -> Result<Packet> {
    // The borrowed pass checks lengths before the cursor pass can allocate an advertised field.
    let mut decoder = rmp_serde::Deserializer::from_read_ref(bytes);
    decoder.set_max_depth(16);
    let packet = Packet::deserialize(&mut decoder).context("Invalid SignalR notification")?;
    let mut checked = rmp_serde::Deserializer::new(Cursor::new(bytes));
    checked.set_max_depth(16);
    IgnoredAny::deserialize(&mut checked).context("Invalid SignalR message boundaries")?;
    ensure!(
        checked.position() == bytes.len() as u64,
        "Trailing notification data"
    );
    Ok(packet)
}
fn consume(buffer: &mut Vec<u8>, id: &str) -> Result<bool> {
    loop {
        let mut length = 0usize;
        let mut prefix = None;
        for (index, &byte) in buffer.iter().take(5).enumerate() {
            ensure!(index < 4 || byte <= 7, "Invalid notification length prefix");
            length |= usize::from(byte & 0x7f) << (index * 7);
            if byte & 0x80 == 0 {
                prefix = Some(index + 1);
                break;
            }
        }
        let Some(prefix) = prefix else {
            return Ok(false);
        };
        ensure!(
            length > 0 && length <= MAX_FRAME,
            "Notification exceeds its size limit"
        );
        if buffer.len() < prefix + length {
            return Ok(false);
        }
        let parsed = packet(&buffer[prefix..prefix + length])?;
        buffer.drain(..prefix + length);
        match parsed {
            Packet::Notification(notification)
                if notification.kind == 16 && notification.payload.id == id =>
            {
                return Ok(true);
            }
            Packet::Close => {
                anyhow::bail!("Server closed login notifications. Resend the notification")
            }
            _ => {}
        }
    }
}
