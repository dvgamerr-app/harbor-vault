//! Keeper: device approval, two-step login, single sign-on and the encrypted requests.
use super::*;
use p256::{PublicKey, SecretKey, ecdh::diffie_hellman, elliptic_curve::sec1::ToEncodedPoint};
use rsa::pkcs1::DecodeRsaPublicKey;
use std::{
    fmt,
    net::{TcpStream, ToSocketAddrs},
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
};
use tungstenite::{Message, WebSocket, stream::MaybeTlsStream};

const VERSION: &str = "ts17.0.0";
const DEVICE: &str = "TypeScript Keeper SDK";
const INVALID: &str = "Keeper sent an unknown answer";
const EXPIRED: &str = "login_token_expired";
const INTERRUPTED: &str = "The connection to the notifications of Keeper was interrupted";
const NOT_APPROVED: &str = "Keeper did not approve this device in time";

/// The public keys of Keeper servers, from number 1; the first six are RSA, the others P-256.
const SERVER_KEYS: [&str; 17] = [
    "MIIBCgKCAQEA9Z_CZzxiNUz8-npqI4V10-zW3AL7-M4UQDdd_17759Xzm0MOEfHOOsOgZxxNK1DEsbyCTCE05fd3Hz1mn1uGjXvm5HnN2mL_3TOVxyLU6VwH9EDInnj4DNMFifs69il3KlviT3llRgPCcjF4xrF8d4SR0_N3eqS1f9CBJPNEKEH-am5Xb_FqAlOUoXkILF0UYxA_jNLoWBSq-1W58e4xDI0p0GuP0lN8f97HBtfB7ijbtF-VxIXtxRy-4jA49zK-CQrGmWqIm5DzZcBvUtVGZ3UXd6LeMXMJOifvuCneGC2T2uB6G2g5yD54-onmKIETyNX0LtpR1MsZmKLgru5ugwIDAQAB",
    "MIIBCgKCAQEAkOpym7xC3sSysw5DAidLoVF7JUgnvXejbieDWmEiD-DQOKxzfQqYHoFfeeix__bx3wMW3I8cAc8zwZ1JO8hyB2ON732JE2Zp301GAUMnAK_rBhQWmYKP_-uXSKeTJPiuaW9PVG0oRJ4MEdS-t1vIA4eDPhI1EexHaY3P2wHKoV8twcGvdWUZB5gxEpMbx5CuvEXptnXEJlxKou3TZu9uwJIo0pgqVLUgRpW1RSRipgutpUslBnQ72Bdbsry0KKVTlcPsudAnnWUtsMJNgmyQbESPm-aVv-GzdVUFvWKpKkAxDpNArPMf0xt8VL2frw2LDe5_n9IMFogUiSYt156_mQIDAQAB",
    "MIIBCgKCAQEAyvxCWbLvtMRmq57oFg3mY4DWfkb1dir7b29E8UcwcKDcCsGTqoIhubU2pO46TVUXmFgC4E-Zlxt-9F-YA-MY7i_5GrDvySwAy4nbDhRL6Z0kz-rqUirgm9WWsP9v-X_BwzARqq83HNBuzAjf3UHgYDsKmCCarVAzRplZdT3Q5rnNiYPYSHzwfUhKEAyXk71UdtleD-bsMAmwnuYHLhDHiT279An_Ta93c9MTqa_Tq2Eirl_NXn1RdtbNohmMXldAH-C8uIh3Sz8erS4hZFSdUG1WlDsKpyRouNPQ3diorbO88wEAgpHjXkOLj63d1fYJBFG0yfu73U80aEZehQkSawIDAQAB",
    "MIIBCgKCAQEA0TVoXLpgluaqw3P011zFPSIzWhUMBqXT-Ocjy8NKjJbdrbs53eRFKk1waeB3hNn5JEKNVSNbUIe-MjacB9P34iCfKtdnrdDB8JXx0nIbIPzLtcJC4HCYASpjX_TVXrU9BgeCE3NUtnIxjHDy8PCbJyAS_Pv299Q_wpLWnkkjq70ZJ2_fX-ObbQaZHwsWKbRZ_5sD6rLfxNACTGI_jo9-vVug6AdNq96J7nUdYV1cG-INQwJJKMcAbKQcLrml8CMPc2mmf0KQ5MbS_KSbLXHUF-81AsZVHfQRSuigOStQKxgSGL5osY4NrEcODbEXtkuDrKNMsZYhijKiUHBj9vvgKwIDAQAB",
    "MIIBCgKCAQEAueOWC26w-HlOLW7s88WeWkXpjxK4mkjqngIzwbjnsU9145R51HvsILvjXJNdAuueVDHj3OOtQjfUM6eMMLr-3kaPv68y4FNusvB49uKc5ETI0HtHmHFSn9qAZvC7dQHSpYqC2TeCus-xKeUciQ5AmSfwpNtwzM6Oh2TO45zAqSA-QBSk_uv9TJu0e1W1AlNmizQtHX6je-mvqZCVHkzGFSQWQ8DBL9dHjviI2mmWfL_egAVVhBgTFXRHg5OmJbbPoHj217Yh-kHYA8IWEAHylboH6CVBdrNL4Na0fracQVTm-nOWdM95dKk3fH-KJYk_SmwB47ndWACLLi5epLl9vwIDAQAB",
    "MIIBCgKCAQEA2PJRM7-4R97rHwY_zCkFA8B3llawb6gF7oAZCpxprl6KB5z2cqLAvUfEOBtnr7RIturX04p3ThnwaFnAR7ADVZWBGOYuAyaLzGHDI5mvs8D-NewG9vw8qRkTT7Mb8fuOHC6-_lTp9AF2OA2H4QYiT1vt43KbuD0Y2CCVrOTKzDMXG8msl_JvAKt4axY9RGUtBbv0NmpkBCjLZri5AaTMgjLdu8XBXCqoLx7qZL-Bwiv4njw-ZAI4jIszJTdGzMtoQ0zL7LBj_TDUBI4Qhf2bZTZlUSL3xeDWOKmd8Frksw3oKyJ17oCQK-EGau6EaJRGyasBXl8uOEWmYYgqOWirNwIDAQAB",
    "BK9w6TZFxE6nFNbMfIpULCup2a8xc6w2tUTABjxny7yFmxW0dAEojwC6j6zb5nTlmb1dAx8nwo3qF7RPYGmloRM",
    "BKnhy0obglZJK-igwthNLdknoSXRrGB-mvFRzyb_L-DKKefWjYdFD2888qN1ROczz4n3keYSfKz9Koj90Z6w_tQ",
    "BAsPQdCpLIGXdWNLdAwx-3J5lNqUtKbaOMV56hUj8VzxE2USLHuHHuKDeno0ymJt-acxWV1xPlBfNUShhRTR77g",
    "BNYIh_Sv03nRZUUJveE8d2mxKLIDXv654UbshaItHrCJhd6cT7pdZ_XwbdyxAOCWMkBb9AZ4t1XRCsM8-wkEBRg",
    "BA6uNfeYSvqagwu4TOY6wFK4JyU5C200vJna0lH4PJ-SzGVXej8l9dElyQ58_ljfPs5Rq6zVVXpdDe8A7Y3WRhk",
    "BMjTIlXfohI8TDymsHxo0DqYysCy7yZGJ80WhgOBR4QUd6LBDA6-_318a-jCGW96zxXKMm8clDTKpE8w75KG-FY",
    "BJBDU1P1H21IwIdT2brKkPqbQR0Zl0TIHf7Bz_OO9jaNgIwydMkxt4GpBmkYoprZ_DHUGOrno2faB7pmTR7HhuI",
    "BJFF8j-dH7pDEw_U347w2CBM6xYM8Dk5fPPAktjib-opOqzvvbsER-WDHM4ONCSBf9O_obAHzCyygxmtpktDuiE",
    "BDKyWBvLbyZ-jMueORl3JwJnnEpCiZdN7yUvT0vOyjwpPBCDf6zfL4RWzvSkhAAFnwOni_1tQSl8dfXHbXqXsQ8",
    "BDXyZZnrl0tc2jdC5I61JjwkjK2kr7uet9tZjt8StTiJTAQQmnVOYBgbtP08PWDbecxnHghx3kJ8QXq1XE68y8c",
    "BFX68cb97m9_sweGdOVavFM3j5ot6gveg6xT4BtGahfGhKib-zdZyO9pwvv1cBda9ahkSzo1BQ4NVXp9qRyqVGU",
];

/// Writes the parts of a Protocol Buffers message.
#[derive(Default)]
pub(super) struct Writer(Bytes);
impl Writer {
    fn varint(&mut self, mut value: u64) {
        while value > 0x7f {
            self.0.push(value as u8 | 0x80);
            value >>= 7;
        }
        self.0.push(value as u8);
    }

    pub(super) fn number(mut self, field: u32, value: u64) -> Self {
        // A default value is not sent.
        if value != 0 {
            self.varint(u64::from(field) << 3);
            self.varint(value);
        }
        self
    }

    pub(super) fn bytes(mut self, field: u32, value: impl AsRef<[u8]>) -> Self {
        let value = value.as_ref();
        if !value.is_empty() {
            self.varint(u64::from(field) << 3 | 2);
            self.varint(value.len() as u64);
            self.0.extend_from_slice(value);
        }
        self
    }

    pub(super) fn finish(self) -> Bytes {
        self.0
    }
}

pub(super) enum Field<'a> {
    Number(u64),
    Bytes(&'a [u8]),
}

/// A Protocol Buffers message with its fields in the order they were sent.
pub(super) struct Fields<'a>(Vec<(u32, Field<'a>)>);
impl<'a> Fields<'a> {
    pub(super) fn read(mut data: &'a [u8]) -> Result<Self> {
        fn varint(data: &mut &[u8]) -> Result<u64> {
            let mut value = 0;
            for shift in (0..64).step_by(7) {
                let (byte, rest) = data.split_first().context(INVALID)?;
                *data = rest;
                value |= u64::from(byte & 0x7f) << shift;
                if byte & 0x80 == 0 {
                    return Ok(value);
                }
            }
            bail!(INVALID)
        }
        let mut fields = Vec::new();
        while !data.is_empty() {
            let key = varint(&mut data)?;
            let length = match key & 7 {
                0 => {
                    fields.push(((key >> 3) as u32, Field::Number(varint(&mut data)?)));
                    continue;
                }
                1 => 8,
                2 => usize::try_from(varint(&mut data)?)?,
                5 => 4,
                _ => bail!(INVALID),
            };
            let (value, rest) = data.split_at_checked(length).context(INVALID)?;
            data = rest;
            fields.push(((key >> 3) as u32, Field::Bytes(value)));
        }
        Ok(Self(fields))
    }

    /// The last value counts, as the format demands.
    pub(super) fn number(&self, field: u32) -> u64 {
        self.0
            .iter()
            .rev()
            .find_map(|(id, value)| match value {
                Field::Number(value) if *id == field => Some(*value),
                _ => None,
            })
            .unwrap_or(0)
    }

    pub(super) fn all(&self, field: u32) -> impl Iterator<Item = &'a [u8]> {
        self.0.iter().filter_map(move |(id, value)| match value {
            Field::Bytes(value) if *id == field => Some(*value),
            _ => None,
        })
    }

    pub(super) fn bytes(&self, field: u32) -> &'a [u8] {
        self.all(field).last().unwrap_or(&[])
    }

    fn text(&self, field: u32) -> String {
        String::from_utf8_lossy(self.bytes(field)).into_owned()
    }
}

/// A request that Keeper refused.
#[derive(Debug)]
struct Refused {
    status: u16,
    body: String,
}
impl fmt::Display for Refused {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let body: Value = serde_json::from_str(&self.body).unwrap_or_default();
        let text = body["message"].as_str().or(body["error"].as_str());
        match text {
            Some(text) => write!(f, "Keeper refused the request: {text}"),
            None => write!(f, "Keeper refused the request ({})", self.status),
        }
    }
}
impl std::error::Error for Refused {}

fn refused(error: &anyhow::Error, reason: &str) -> bool {
    error
        .downcast_ref::<Refused>()
        .is_some_and(|error| error.body.contains(reason))
}

/// Whether the server refused what was typed, and not the request itself.
fn mistyped(error: &anyhow::Error) -> bool {
    error.is::<Refused>() && !refused(error, EXPIRED) && !refused(error, "throttled")
}

/// The nonce, the data and its tag.
fn sealed(key: &[u8], data: &[u8]) -> Result<Vec<u8>> {
    let nonce = *random::<12>();
    Ok([&nonce[..], &seal(key, nonce, data)?].concat())
}

pub(super) fn opened(key: &[u8], data: &[u8]) -> Result<Bytes> {
    let (nonce, data) = data.split_at_checked(12).context(INVALID)?;
    open(key, nonce, data, &[])
}

fn shared_key(secret: &SecretKey, public: &[u8]) -> Result<Zeroizing<[u8; 32]>> {
    let public = PublicKey::from_sec1_bytes(public).ok().context(INVALID)?;
    let shared = diffie_hellman(secret.to_nonzero_scalar(), public.as_affine());
    Ok(Zeroizing::new(sha256(&[shared.raw_secret_bytes()])))
}

fn public_key(secret: &SecretKey) -> Vec<u8> {
    let point = secret.public_key().to_encoded_point(false);
    point.as_bytes().to_vec()
}

/// Encrypts a transmission key for the server.
fn for_server(key: &[u8], id: u32) -> Result<Vec<u8>> {
    let public = (id as usize)
        .checked_sub(1)
        .and_then(|index| SERVER_KEYS.get(index))
        .context("Keeper asked for an unknown server key")?;
    let public = decode64(public)?;
    if id <= 6 {
        let public = rsa::RsaPublicKey::from_pkcs1_der(&public)?;
        return Ok(public.encrypt(&mut rand::rngs::OsRng, rsa::Pkcs1v15Encrypt, key)?);
    }
    let secret = SecretKey::random(&mut rand::rngs::OsRng);
    let sealed = sealed(shared_key(&secret, &public)?.as_ref(), key)?;
    Ok([public_key(&secret), sealed].concat())
}

/// A request in the envelope that every Keeper server expects.
fn envelope(payload: &[u8], session: &[u8], key: &[u8], id: u32) -> Result<Vec<u8>> {
    let payload = Writer::default()
        .bytes(1, payload)
        .bytes(2, session)
        .finish();
    let request = Writer::default()
        .bytes(1, for_server(key, id)?)
        .number(2, id.into())
        .bytes(3, "en_US")
        .bytes(4, sealed(key, &payload)?)
        .finish();
    Ok(request.to_vec())
}

/// An approval or a code that arrives while the person is asked.
struct Push {
    kind: u64,
    message: Value,
}
impl Push {
    const DNA: u64 = 1;
    const SESSION: u64 = 7;

    fn text(&self, name: &str) -> &str {
        self.message[name].as_str().unwrap_or("")
    }

    /// The login token of a code that was already checked.
    fn token(&self) -> Option<Result<Bytes>> {
        let token = self.text("encryptedLoginToken");
        (self.kind == Self::DNA && self.text("event") == "received_totp" && !token.is_empty())
            .then(|| decode64(token))
    }

    fn passcode(&self) -> Option<&str> {
        Some(self.text("passcode")).filter(|code| self.kind == Self::DNA && !code.is_empty())
    }
}

/// Reads the notifications of the server until it is dropped.
struct Socket {
    pushes: Receiver<Result<Push>>,
    stop: Arc<AtomicBool>,
}
impl Drop for Socket {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Release);
    }
}
impl Socket {
    fn open(url: &str, key: Bytes) -> Result<Self> {
        let failed = "Cannot connect to the notifications of Keeper";
        let host = reqwest::Url::parse(url)?
            .host_str()
            .context(failed)?
            .to_owned();
        let time = Duration::from_secs(15);
        let stream = (host.as_str(), 443)
            .to_socket_addrs()
            .context(failed)?
            .find_map(|address| TcpStream::connect_timeout(&address, time).ok())
            .context(failed)?;
        stream.set_read_timeout(Some(time))?;
        stream.set_write_timeout(Some(time))?;
        // The error of the library could show the address with its token.
        let (mut socket, _) =
            tungstenite::client_tls(url, stream).map_err(|_| anyhow::anyhow!(failed))?;
        if let MaybeTlsStream::Rustls(stream) = socket.get_ref() {
            stream
                .sock
                .set_read_timeout(Some(Duration::from_millis(500)))?;
        }
        let (sender, pushes) = channel();
        let stop = Arc::new(AtomicBool::new(false));
        let stopped = stop.clone();
        std::thread::spawn(move || {
            while !stopped.load(Ordering::Acquire) {
                match next(&mut socket, &key) {
                    Ok(None) => {}
                    Ok(Some(push)) => {
                        let _ = sender.send(Ok(push));
                    }
                    Err(error) => {
                        let _ = sender.send(Err(error));
                        return;
                    }
                }
            }
            // The server notices the end either way.
            let _ = socket.close(None);
        });
        Ok(Self { pushes, stop })
    }
}

fn next(socket: &mut WebSocket<MaybeTlsStream<TcpStream>>, key: &[u8]) -> Result<Option<Push>> {
    use std::io::ErrorKind::{TimedOut, WouldBlock};
    let data = match socket.read() {
        Ok(Message::Binary(data)) => data,
        Ok(_) => return Ok(None),
        Err(tungstenite::Error::Io(error)) if matches!(error.kind(), TimedOut | WouldBlock) => {
            return Ok(None);
        }
        Err(_) => bail!(INTERRUPTED),
    };
    let data = opened(key, &data)?;
    let fields = Fields::read(&data)?;
    Ok(Some(Push {
        kind: fields.number(1),
        message: serde_json::from_slice(fields.bytes(2)).unwrap_or_default(),
    }))
}

/// What ends a question.
enum Step {
    Text(Zeroizing<String>),
    Resend,
    Other,
    Push(Push),
}

/// The answer to a login request.
struct Login {
    state: u64,
    data_key: Bytes,
    data_key_type: u64,
    token: Bytes,
    session: Bytes,
    message: String,
    url: String,
    /// Kind and identifier of each two-step login method.
    channels: Vec<(u64, Vec<u8>)>,
    iterations: u32,
    salt: Vec<u8>,
    detail: String,
}
impl Login {
    fn read(data: &[u8]) -> Result<Self> {
        let fields = Fields::read(data)?;
        let copy = |field| Zeroizing::new(fields.bytes(field).to_vec());
        let salt = Fields::read(fields.all(12).next().unwrap_or(&[]))?;
        Ok(Self {
            state: fields.number(1),
            data_key: copy(4),
            data_key_type: fields.number(5),
            token: copy(6),
            session: copy(7),
            message: fields.text(9),
            url: fields.text(10),
            channels: fields
                .all(11)
                .map(|channel| {
                    let channel = Fields::read(channel)?;
                    Ok((channel.number(1), channel.bytes(2).to_vec()))
                })
                .collect::<Result<_>>()?,
            iterations: salt.number(1) as u32,
            salt: salt.bytes(2).to_vec(),
            detail: fields.text(14),
        })
    }
}

pub(super) fn download(
    server: &str,
    email: &str,
    dialog: &Dialog,
) -> Result<(Import, Vec<String>)> {
    let mut keeper = Keeper {
        http: client()?,
        server: server.into(),
        key: 7,
        email,
        dialog,
        secret: SecretKey::random(&mut rand::rngs::OsRng),
        device: Bytes::default(),
        messages: random::<16>().to_vec(),
        password: Zeroizing::default(),
    };
    let (session, data_key) = keeper.sign_in()?;
    let mut pages = Vec::new();
    let mut token = Vec::new();
    loop {
        dialog.check()?;
        let request = Writer::default().bytes(1, &token).finish();
        let page = keeper.send("vault/sync_down", &request, &session)?;
        let fields = Fields::read(&page)?;
        token = fields.bytes(1).to_vec();
        let more = fields.number(2) != 0;
        pages.push(page);
        if !more {
            break;
        }
    }
    keeper_vault::read(&pages, &data_key)
}

struct Keeper<'a> {
    http: Client,
    server: String,
    /// The number of the server's key.
    key: u32,
    email: &'a str,
    dialog: &'a Dialog,
    secret: SecretKey,
    device: Bytes,
    /// Links the notifications to this sign-in.
    messages: Vec<u8>,
    password: Zeroizing<String>,
}

impl Keeper<'_> {
    fn send(&mut self, endpoint: &str, request: &[u8], session: &[u8]) -> Result<Bytes> {
        for _ in 0..3 {
            let key = random::<32>();
            let response = self
                .http
                .post(format!("https://{}/api/rest/{endpoint}", self.server))
                .header("content-type", "application/octet-stream")
                .body(envelope(request, session, key.as_ref(), self.key)?)
                .send()
                .map_err(reqwest::Error::without_url)
                .context("Cannot connect to Keeper")?;
            let status = response.status();
            let body = Zeroizing::new(response.bytes()?.to_vec());
            if status.is_success() {
                return if body.is_empty() {
                    Ok(body)
                } else {
                    opened(key.as_ref(), &body)
                };
            }
            let text = String::from_utf8_lossy(&body).into_owned();
            let answer: Value = serde_json::from_str(&text).unwrap_or_default();
            // The server uses another key.
            match answer["key_id"].as_u64() {
                Some(id) if answer["error"] == "key" => self.key = u32::try_from(id)?,
                _ => {
                    return Err(Refused {
                        status: status.as_u16(),
                        body: text,
                    }
                    .into());
                }
            }
        }
        bail!("Keeper did not accept any known server key")
    }

    fn call(&mut self, endpoint: &str, request: Writer) -> Result<Bytes> {
        self.send(
            &format!("authentication/{endpoint}"),
            &request.finish(),
            &[],
        )
    }

    /// Listens for approvals. A failure is reported only when an approval is needed.
    fn listen(&self) -> Socket {
        self.connect().unwrap_or_else(|error| {
            let (sender, pushes) = channel();
            let _ = sender.send(Err(error));
            Socket {
                pushes,
                stop: Arc::default(),
            }
        })
    }

    fn connect(&self) -> Result<Socket> {
        let key = Zeroizing::new(random::<32>().to_vec());
        let now = u64::try_from(chrono::Utc::now().timestamp_millis())?;
        let request = Writer::default()
            .bytes(1, &self.messages)
            .bytes(2, &self.device)
            .number(3, now)
            .finish();
        let request = encode64(&envelope(&request, &[], &key, self.key)?);
        let host = self.server.replace("govcloud.", "");
        Socket::open(
            &format!("wss://push.services.{host}/wss_open_connection/{request}"),
            key,
        )
    }

    /// Starts to sign in, or goes on with a login token.
    fn start(&mut self, token: &[u8], method: u64) -> Result<Login> {
        let name = if token.is_empty() { self.email } else { "" };
        let request = Writer::default()
            .bytes(1, &self.device)
            .bytes(2, name)
            .bytes(3, VERSION)
            .bytes(4, &self.messages)
            .bytes(5, token)
            .number(8, method);
        Login::read(&self.call("start_login", request)?)
    }

    /// A slow approval outlives the login token; the device is approved by then.
    fn go_on(&mut self, token: &[u8]) -> Result<Login> {
        match self.start(token, 1) {
            Err(error) if refused(&error, EXPIRED) => self.start(&[], 1),
            result => result,
        }
    }

    fn sign_in(&mut self) -> Result<(Bytes, Bytes)> {
        let device = Writer::default()
            .bytes(1, VERSION)
            .bytes(2, DEVICE)
            .bytes(3, public_key(&self.secret));
        let device = self.call("register_device", device)?;
        self.device = Zeroizing::new(Fields::read(&device)?.bytes(1).to_vec());
        let mut socket = self.listen();
        let mut login = self.start(&[], 1)?;
        for _ in 0..10 {
            let message = &login.message;
            login = match login.state {
                13 => self.check_password(&login)?,
                8 => {
                    let server = login.detail.to_lowercase();
                    ensure!(
                        reqwest::Url::parse(&format!("https://{server}/"))
                            .is_ok_and(|url| url.host_str() == Some(server.as_str())),
                        INVALID
                    );
                    self.server = server;
                    let device = Writer::default()
                        .bytes(1, &self.device)
                        .bytes(2, VERSION)
                        .bytes(3, DEVICE)
                        .bytes(4, public_key(&self.secret));
                    match self.call("register_device_in_region", device) {
                        Err(error) if !refused(&error, "exists") => return Err(error),
                        _ => {}
                    }
                    // Approvals arrive in the region of the account.
                    socket = self.listen();
                    self.start(&[], 1)?
                }
                2 => {
                    let ways = [Approval::Email, Approval::Push, Approval::TwoStep];
                    self.approve(&login, &socket, &ways)?
                }
                17 => self.approve(&login, &socket, &[Approval::Push, Approval::Admin])?,
                9 => self.single_sign_on(&login)?,
                12 => self.two_step(&login, &socket)?,
                99 => return self.finish(login),
                4 | 5 => bail!("Keeper locked this device: {message}"),
                6 => bail!("Keeper locked the account: {message}"),
                7 => bail!("The Keeper license has expired: {message}"),
                3 => bail!("The Keeper account needs an upgrade: {message}"),
                10 => bail!("This kind of single sign-on is not supported: {message}"),
                state => bail!("Keeper sent an unknown login state ({state}): {message}"),
            };
        }
        bail!("Keeper asked for too many steps")
    }

    fn finish(&self, login: Login) -> Result<(Bytes, Bytes)> {
        ensure!(
            !login.session.is_empty() && !login.data_key.is_empty(),
            INVALID
        );
        let key = match login.data_key_type {
            1 => {
                let (public, data) = login.data_key.split_at_checked(65).context(INVALID)?;
                opened(shared_key(&self.secret, public)?.as_ref(), data)?
            }
            2 => password_key(&self.password, &login.data_key)?,
            _ => bail!("Keeper encrypted the vault in an unknown way"),
        };
        Ok((login.session, key))
    }

    fn check_password(&mut self, login: &Login) -> Result<Login> {
        ensure!(!login.salt.is_empty() && !login.token.is_empty(), INVALID);
        let iterations = if login.iterations == 0 {
            100_000
        } else {
            login.iterations
        };
        let mut token = login.token.clone();
        let mut rejected = false;
        loop {
            self.password = self.dialog.text(
                Prompt::new(
                    "Keeper master password",
                    "Enter the master password of your Keeper account. It is used only to sign in and to decrypt the vault on this computer.",
                    Kind::Password,
                )
                .rejected(rejected),
            )?;
            let key = stretch(self.password.as_bytes(), &login.salt, iterations)?;
            let hash = sha256(&[key.as_ref()]);
            let request = |token: &[u8]| Writer::default().bytes(2, hash).bytes(3, token);
            let mut answer = self.call("validate_auth_hash", request(&token));
            if answer.as_ref().is_err_and(|error| refused(error, EXPIRED)) {
                // Typing took longer than the login token lasts.
                let next = self.start(&[], 1)?;
                if next.state != 13 {
                    return Ok(next);
                }
                token = next.token.clone();
                answer = self.call("validate_auth_hash", request(&token));
            }
            match answer {
                Ok(answer) => return Login::read(&answer),
                Err(error) if mistyped(&error) => rejected = true,
                Err(error) => return Err(error),
            }
        }
    }

    fn single_sign_on(&mut self, login: &Login) -> Result<Login> {
        ensure!(login.url.starts_with("https://"), INVALID);
        let key = random::<32>();
        let request = Writer::default()
            .bytes(1, &self.messages)
            .bytes(2, VERSION)
            .bytes(5, "vault")
            .number(9, 1)
            .finish();
        let request = encode64(&envelope(&request, &[], key.as_ref(), self.key)?);
        self.dialog.open(format!("{}?payload={request}", login.url));
        let mut rejected = false;
        loop {
            let token = self.dialog.text(
                Prompt::new(
                    "Sign in to Keeper in the browser",
                    "Sign in on the page that opened in the browser. Then copy the login token that the page shows and paste it here.",
                    Kind::Code,
                )
                .rejected(rejected),
            )?;
            let Ok(answer) = decode64(&token).and_then(|token| opened(key.as_ref(), &token)) else {
                rejected = true;
                continue;
            };
            let token = Fields::read(&answer)?.bytes(4).to_vec();
            ensure!(!token.is_empty(), INVALID);
            return self.start(&token, 3);
        }
    }

    fn wait(&self, prompt: Prompt, socket: &Socket) -> Result<Step> {
        // A code can be typed without the notifications.
        let needed = matches!(prompt.kind, Kind::Wait);
        self.dialog.show(prompt);
        loop {
            match socket.pushes.try_recv() {
                Ok(Ok(push)) => {
                    let _ = self.dialog.events.send(Event::Busy);
                    return Ok(Step::Push(push));
                }
                Ok(Err(error)) if needed => return Err(error),
                Err(std::sync::mpsc::TryRecvError::Disconnected) if needed => bail!(INTERRUPTED),
                _ => {}
            }
            match self.dialog.poll(Duration::from_millis(200))? {
                Some(Reply::Text(text)) => return Ok(Step::Text(text)),
                Some(Reply::Resend) => return Ok(Step::Resend),
                Some(Reply::Other) => return Ok(Step::Other),
                Some(Reply::Choice(_)) | None => {}
            }
        }
    }

    fn push(&mut self, token: &[u8], kind: u64) -> Result<()> {
        let request = Writer::default().bytes(1, token).number(2, kind);
        self.call("2fa_send_push", request).map(|_| ())
    }

    fn check_code(&mut self, token: &[u8], channel: &[u8], kind: u64, code: &str) -> Result<Bytes> {
        let request = Writer::default()
            .bytes(1, token)
            .number(2, kind)
            .bytes(3, code.trim())
            .bytes(4, channel);
        let answer = self.call("2fa_validate", request)?;
        let token = Fields::read(&answer)?.bytes(1).to_vec();
        ensure!(!token.is_empty(), INVALID);
        Ok(Zeroizing::new(token))
    }

    fn approve(&mut self, login: &Login, socket: &Socket, ways: &[Approval]) -> Result<Login> {
        loop {
            let way = self.dialog.choose(
                "Approve this device in Keeper",
                "Keeper does not know this device yet. Choose how to approve it.",
                ways.iter().map(|way| way.name()).collect(),
            )?;
            let next = match ways[way] {
                Approval::TwoStep => self.approve_by_code(&login.token, socket)?,
                way => self.approve_elsewhere(way, &login.token, socket)?,
            };
            if let Some(login) = next {
                return Ok(login);
            }
        }
    }

    /// Any two-step login method also approves the device; nothing means another way.
    fn approve_by_code(&mut self, token: &[u8], socket: &Socket) -> Result<Option<Login>> {
        // The server sends a message when the method needs one.
        self.push(token, 0)?;
        let mut rejected = false;
        loop {
            let prompt = Prompt::new(
                "Approve this device in Keeper",
                "Enter the code of your two-step login method for Keeper, or approve the sign-in on your device.",
                Kind::Code,
            );
            let code = match self.wait(prompt.rejected(rejected).resend().other(), socket)? {
                Step::Text(code) => code,
                Step::Resend => {
                    self.push(token, 0)?;
                    rejected = false;
                    continue;
                }
                Step::Other => return Ok(None),
                Step::Push(push) => {
                    let token = match (push.token(), push.passcode()) {
                        (Some(token), _) => token?,
                        (None, Some(code)) => self.check_code(token, &[], 0, code)?,
                        (None, None) => bail!(NOT_APPROVED),
                    };
                    return self.start(&token, 1).map(Some);
                }
            };
            match self.check_code(token, &[], 0, &code) {
                Ok(token) => return self.start(&token, 1).map(Some),
                Err(error) if refused(&error, EXPIRED) => return self.start(&[], 1).map(Some),
                Err(error) if mistyped(&error) => rejected = true,
                Err(error) => return Err(error),
            }
        }
    }

    fn approve_elsewhere(
        &mut self,
        way: Approval,
        token: &[u8],
        socket: &Socket,
    ) -> Result<Option<Login>> {
        let request = |keeper: &Self, channel: &str| {
            Writer::default()
                .bytes(1, &keeper.device)
                .bytes(2, keeper.email)
                .bytes(3, channel)
                .bytes(4, &keeper.messages)
                .bytes(5, VERSION)
        };
        match way {
            Approval::Email => {
                let request = request(self, "email");
                self.call("request_device_verification", request)?;
            }
            Approval::Push => self.push(token, 2)?,
            _ => {
                let request = request(self, "");
                let answer = self.call("request_device_admin_approval", request)?;
                ensure!(
                    answer.is_empty() || Fields::read(&answer)?.number(5) == 1,
                    "Keeper refused to ask the administrator"
                );
            }
        }
        let mut rejected = false;
        loop {
            let prompt = match way {
                Approval::Email => Prompt::new(
                    "Check your email",
                    "Enter the code from the email that Keeper sent, or open its link.",
                    Kind::Code,
                )
                .rejected(rejected)
                .resend(),
                Approval::Push => Prompt::new(
                    "Approve this device in Keeper",
                    "Approve the request in Keeper on a device where you are signed in.",
                    Kind::Wait,
                ),
                _ => Prompt::new(
                    "Approve this device in Keeper",
                    "Keeper asked your administrator. This goes on when the request is approved.",
                    Kind::Wait,
                ),
            };
            match self.wait(prompt.other(), socket)? {
                Step::Other => return Ok(None),
                Step::Resend => {
                    let request = request(self, "email_resend");
                    self.call("request_device_verification", request)?;
                    rejected = false;
                }
                Step::Text(code) => {
                    let request = Writer::default()
                        .bytes(1, self.email.to_lowercase())
                        .bytes(2, VERSION)
                        .bytes(3, code.trim());
                    match self.call("validate_device_verification_code", request) {
                        Ok(_) => return self.go_on(token).map(Some),
                        Err(error) if mistyped(&error) => rejected = true,
                        Err(error) => return Err(error),
                    }
                }
                Step::Push(push) => {
                    ensure!(
                        push.kind == Push::SESSION
                            && push.text("username").eq_ignore_ascii_case(self.email)
                            && (push.text("command") == "device_verified"
                                || (push.text("message") == "device_approved"
                                    && push.message["approved"] == true)),
                        NOT_APPROVED
                    );
                    return self.go_on(token).map(Some);
                }
            }
        }
    }

    fn two_step(&mut self, login: &Login, socket: &Socket) -> Result<Login> {
        // Kinds of methods and codes, as the server numbers them.
        const METHODS: [(u64, u64, &str); 3] = [
            (1, 1, "Authenticator app"),
            (2, 2, "Text message"),
            (9, 7, "Keeper DNA"),
        ];
        let methods: Vec<_> = login
            .channels
            .iter()
            .filter_map(|(kind, id)| {
                let method = METHODS.iter().find(|method| method.0 == *kind)?;
                Some((method.1, method.2, id.as_slice()))
            })
            .collect();
        ensure!(
            !methods.is_empty(),
            "Keeper offers no two-step login method that is supported here. An authenticator app, text message or Keeper DNA is needed"
        );
        let token = login.token.as_slice();
        loop {
            let index = self.dialog.choose(
                "Keeper two-step login",
                "Choose a two-step login method.",
                methods.iter().map(|method| method.1).collect(),
            )?;
            let (kind, _, channel) = methods[index];
            match kind {
                2 => self.push(token, 1)?,
                7 => self.push(token, 6)?,
                _ => {}
            }
            let mut rejected = false;
            loop {
                let mut prompt = match kind {
                    1 => Prompt::new(
                        "Keeper two-step login",
                        "Enter the code from your authenticator app for Keeper.",
                        Kind::Code,
                    ),
                    2 => Prompt::new(
                        "Keeper two-step login",
                        "Enter the code from the text message that Keeper sent.",
                        Kind::Code,
                    )
                    .resend(),
                    _ => Prompt::new(
                        "Keeper two-step login",
                        "Approve the sign-in on your Keeper DNA device.",
                        Kind::Wait,
                    ),
                }
                .rejected(rejected);
                if methods.len() > 1 {
                    prompt = prompt.other();
                }
                let code = match self.wait(prompt, socket)? {
                    Step::Other => break,
                    Step::Resend => {
                        self.push(token, 1)?;
                        rejected = false;
                        continue;
                    }
                    Step::Text(code) => code,
                    // Only Keeper DNA answers here.
                    Step::Push(_) if kind != 7 => continue,
                    Step::Push(push) => {
                        let code = push.passcode().context(NOT_APPROVED)?;
                        let token = self.check_code(token, channel, kind, code)?;
                        return self.start(&token, 1);
                    }
                };
                match self.check_code(token, channel, kind, &code) {
                    Ok(token) => return self.start(&token, 1),
                    Err(error) if refused(&error, EXPIRED) => return self.start(&[], 1),
                    Err(error) if mistyped(&error) => rejected = true,
                    Err(error) => return Err(error),
                }
            }
        }
    }
}

#[derive(Clone, Copy)]
enum Approval {
    Email,
    Push,
    TwoStep,
    Admin,
}
impl Approval {
    fn name(self) -> &'static str {
        match self {
            Self::Email => "Email",
            Self::Push => "Keeper on another device",
            Self::TwoStep => "Two-step login code",
            Self::Admin => "Ask the administrator",
        }
    }
}

/// The data key under the password: version, iterations, salt, IV and the key twice.
fn password_key(password: &str, data: &[u8]) -> Result<Bytes> {
    use aes::cipher::{BlockDecryptMut, KeyIvInit, block_padding::NoPadding};
    let damaged = "The key of the Keeper vault is damaged";
    ensure!(data.len() == 100 && data[0] == 1, damaged);
    let iterations = u32::from_be_bytes([0, data[1], data[2], data[3]]);
    let key = stretch(password.as_bytes(), &data[4..20], iterations)?;
    let mut keys = cbc::Decryptor::<aes::Aes256>::new_from_slices(key.as_ref(), &data[20..36])
        .expect("Key and IV size")
        .decrypt_padded_vec_mut::<NoPadding>(&data[36..])
        .map(Zeroizing::new)
        .map_err(|_| anyhow::anyhow!(damaged))?;
    ensure!(keys[..32] == keys[32..], damaged);
    keys.truncate(32);
    Ok(keys)
}
