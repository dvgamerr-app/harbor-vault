//! Direct import: signs in to another password manager and downloads the vault.
//!
//! The protocols are ports of the importers in Bitwarden's `clients` and `sdk-internal`
//! repositories (GPL-3.0). A download runs on its own thread and asks for codes through [`Event`].
use super::{Import, finish};
use anyhow::{Context, Result, bail, ensure};
use base64::Engine;
use reqwest::blocking::Client;
use ring::{digest, hmac, pbkdf2};
use serde_json::Value;
use std::{
    num::NonZeroU32,
    sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel},
    time::Duration,
};
use tokio::sync::mpsc::{UnboundedReceiver, UnboundedSender, unbounded_channel};
use zeroize::{Zeroize, Zeroizing};

mod browser;
mod keeper;
mod keeper_vault;
mod lastpass;
mod onepassword;
mod onepassword_sso;

type Bytes = Zeroizing<Vec<u8>>;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Service {
    LastPass,
    Keeper,
    OnePassword,
}

impl Service {
    pub const ALL: [Self; 3] = [Self::LastPass, Self::Keeper, Self::OnePassword];

    pub fn name(self) -> &'static str {
        match self {
            Self::LastPass => "LastPass",
            Self::Keeper => "Keeper",
            Self::OnePassword => "1Password",
        }
    }

    /// The places that accounts can be in: the label and the address.
    pub fn places(self) -> &'static [(&'static str, &'static str)] {
        match self {
            Self::LastPass => &[],
            Self::Keeper => &[
                ("US", "keepersecurity.com"),
                ("EU", "keepersecurity.eu"),
                ("AU", "keepersecurity.com.au"),
                ("CA", "keepersecurity.ca"),
                ("JP", "keepersecurity.jp"),
                ("US (GOV)", "govcloud.keepersecurity.us"),
            ],
            Self::OnePassword => &[
                ("1password.com", "1password.com"),
                ("1password.ca", "1password.ca"),
                ("1password.eu", "1password.eu"),
                ("ent.1password.com", "ent.1password.com"),
            ],
        }
    }
}

pub struct Account {
    pub service: Service,
    pub email: String,
    /// An address from [`Service::places`].
    pub place: &'static str,
    /// The part of a 1Password sign-in address before the place, such as `my`.
    pub subdomain: String,
    /// Also takes the items in shared folders of LastPass.
    pub shared: bool,
    /// Tells this computer from others, so that LastPass recognizes it.
    pub device: String,
}

/// What the person has to do next.
#[derive(Clone, Debug)]
pub struct Prompt {
    pub title: &'static str,
    pub text: &'static str,
    pub kind: Kind,
    /// The previous answer was wrong.
    pub rejected: bool,
    /// Offers to send another code.
    pub resend: bool,
    /// Offers to go back to the choice of methods.
    pub other: bool,
}

#[derive(Clone, Debug)]
pub enum Kind {
    Password,
    SecretKey,
    Code,
    Choice(Vec<&'static str>),
    /// Something to approve elsewhere.
    Wait,
}

impl Prompt {
    fn new(title: &'static str, text: &'static str, kind: Kind) -> Self {
        Self {
            title,
            text,
            kind,
            rejected: false,
            resend: false,
            other: false,
        }
    }
    fn rejected(mut self, rejected: bool) -> Self {
        self.rejected = rejected;
        self
    }
    fn resend(mut self) -> Self {
        self.resend = true;
        self
    }
    fn other(mut self) -> Self {
        self.other = true;
        self
    }
}

pub enum Reply {
    Text(Zeroizing<String>),
    Choice(usize),
    Resend,
    Other,
}

pub enum Event {
    Ask(Prompt),
    /// A page to open in the browser.
    Open(String),
    /// Nothing to answer: signing in or downloading.
    Busy,
    Done(Result<Download>),
}

pub struct Download {
    /// An unencrypted Bitwarden JSON export.
    pub document: Bytes,
    /// Items and folders that could not be read.
    pub skipped: Vec<String>,
}

/// Starts a download. Dropping the sender of the answers cancels it.
///
/// # Errors
/// Fails when the thread cannot be started.
pub fn start(account: Account) -> Result<(UnboundedReceiver<Event>, Sender<Reply>)> {
    let (events, receiver) = unbounded_channel();
    let (sender, replies) = channel();
    std::thread::Builder::new()
        .name("direct-import".into())
        .spawn(move || {
            let dialog = Dialog { events, replies };
            let result = download(&account, &dialog);
            // The window is gone when nobody listens.
            let _ = dialog.events.send(Event::Done(result));
        })
        .context("Cannot start the import")?;
    Ok((receiver, sender))
}

fn download(account: &Account, dialog: &Dialog) -> Result<Download> {
    let email = account.email.trim();
    ensure!(
        email.contains('@'),
        "Enter the email address of the account"
    );
    let (import, skipped) = match account.service {
        Service::LastPass => (lastpass::download(account, email, dialog)?, Vec::new()),
        Service::Keeper => keeper::download(account.place, email, dialog)?,
        Service::OnePassword => onepassword::download(account, email, dialog)?,
    };
    dialog.check()?;
    Ok(Download {
        document: finish(import)?,
        skipped,
    })
}

/// The worker's side of the questions.
struct Dialog {
    events: UnboundedSender<Event>,
    replies: Receiver<Reply>,
}

impl Dialog {
    fn show(&self, prompt: Prompt) {
        // An answer that crossed with an approval must not count for the next question.
        while self.replies.try_recv().is_ok() {}
        let _ = self.events.send(Event::Ask(prompt));
    }

    fn open(&self, page: String) {
        let _ = self.events.send(Event::Open(page));
    }

    /// Waits a moment for an answer.
    fn poll(&self, time: Duration) -> Result<Option<Reply>> {
        match self.replies.recv_timeout(time) {
            Ok(reply) => {
                let _ = self.events.send(Event::Busy);
                Ok(Some(reply))
            }
            Err(RecvTimeoutError::Timeout) => Ok(None),
            Err(RecvTimeoutError::Disconnected) => bail!("The import was canceled"),
        }
    }

    /// Fails once the import is canceled.
    fn check(&self) -> Result<()> {
        self.poll(Duration::ZERO).map(|_| ())
    }

    fn ask(&self, prompt: Prompt) -> Result<Reply> {
        self.show(prompt);
        loop {
            if let Some(reply) = self.poll(Duration::from_secs(1))? {
                return Ok(reply);
            }
        }
    }

    fn text(&self, prompt: Prompt) -> Result<Zeroizing<String>> {
        match self.ask(prompt)? {
            Reply::Text(text) => Ok(text),
            _ => bail!("The import was canceled"),
        }
    }

    /// The place of the chosen option; a single option needs no question.
    fn choose(
        &self,
        title: &'static str,
        text: &'static str,
        options: Vec<&'static str>,
    ) -> Result<usize> {
        if options.len() == 1 {
            return Ok(0);
        }
        let count = options.len();
        match self.ask(Prompt::new(title, text, Kind::Choice(options)))? {
            Reply::Choice(index) if index < count => Ok(index),
            _ => bail!("The import was canceled"),
        }
    }
}

fn client() -> Result<Client> {
    Ok(Client::builder()
        .https_only(true)
        .connect_timeout(Duration::from_secs(30))
        .timeout(Duration::from_secs(60))
        .build()?)
}

/// Base64 in either alphabet, with or without padding.
fn decode64(text: &str) -> Result<Bytes> {
    let mut text: String = text
        .trim()
        .trim_end_matches('=')
        .chars()
        .map(|ch| match ch {
            '-' => '+',
            '_' => '/',
            ch => ch,
        })
        .collect();
    let bytes = base64::engine::general_purpose::STANDARD_NO_PAD.decode(&text);
    text.zeroize();
    bytes
        .map(Zeroizing::new)
        .map_err(|_| anyhow::anyhow!("The server sent invalid data"))
}

fn encode64(bytes: &[u8]) -> String {
    base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(bytes)
}

fn sha256(parts: &[&[u8]]) -> [u8; 32] {
    let mut context = digest::Context::new(&digest::SHA256);
    parts.iter().for_each(|part| context.update(part));
    context.finish().as_ref().try_into().expect("SHA-256 size")
}

fn hmac256(key: &[u8], message: &[u8]) -> [u8; 32] {
    hmac::sign(&hmac::Key::new(hmac::HMAC_SHA256, key), message)
        .as_ref()
        .try_into()
        .expect("HMAC-SHA256 size")
}

/// PBKDF2 with HMAC-SHA256.
fn stretch(password: &[u8], salt: &[u8], iterations: u32) -> Result<Zeroizing<[u8; 32]>> {
    let iterations = NonZeroU32::new(iterations)
        .filter(|count| count.get() <= 10_000_000)
        .context("The server sent an invalid iteration count")?;
    let mut key = Zeroizing::new([0; 32]);
    pbkdf2::derive(
        pbkdf2::PBKDF2_HMAC_SHA256,
        iterations,
        salt,
        password,
        key.as_mut(),
    );
    Ok(key)
}

fn random<const N: usize>() -> Zeroizing<[u8; N]> {
    let mut bytes = Zeroizing::new([0; N]);
    rand::RngCore::fill_bytes(&mut rand::rngs::OsRng, bytes.as_mut());
    bytes
}

/// AES-256-GCM of `data`, with the tag at the end.
fn seal(key: &[u8], nonce: [u8; 12], data: &[u8]) -> Result<Vec<u8>> {
    let key = gcm(key)?;
    let mut data = data.to_vec();
    key.seal_in_place_append_tag(
        ring::aead::Nonce::assume_unique_for_key(nonce),
        ring::aead::Aad::empty(),
        &mut data,
    )
    .map_err(|_| anyhow::anyhow!("Cannot encrypt the request"))?;
    Ok(data)
}

fn open(key: &[u8], nonce: &[u8], data: &[u8], aad: &[u8]) -> Result<Bytes> {
    let key = gcm(key)?;
    let nonce = ring::aead::Nonce::try_assume_unique_for_key(nonce)
        .map_err(|_| anyhow::anyhow!("The server sent invalid data"))?;
    let mut data = Zeroizing::new(data.to_vec());
    let length = key
        .open_in_place(nonce, ring::aead::Aad::from(aad), &mut data)
        .map_err(|_| anyhow::anyhow!("The data of the server cannot be decrypted"))?
        .len();
    data.truncate(length);
    Ok(data)
}

fn gcm(key: &[u8]) -> Result<ring::aead::LessSafeKey> {
    ring::aead::UnboundKey::new(&ring::aead::AES_256_GCM, key)
        .map(ring::aead::LessSafeKey::new)
        .map_err(|_| anyhow::anyhow!("The server sent an invalid key"))
}

/// The value of a query or fragment parameter.
fn parameter(url: &str, name: &str) -> Option<Zeroizing<String>> {
    let url = reqwest::Url::parse(url).ok()?;
    let fragment = reqwest::Url::parse(&format!("https://x/?{}", url.fragment().unwrap_or("")));
    [Some(url), fragment.ok()]
        .into_iter()
        .flatten()
        .find_map(|url| {
            url.query_pairs()
                .find(|(key, _)| key == name)
                .map(|(_, value)| Zeroizing::new(value.into_owned()))
        })
        .filter(|value| !value.is_empty())
}
