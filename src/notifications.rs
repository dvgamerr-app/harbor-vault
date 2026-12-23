//! Server push for the unlocked account. A notification is only a trigger: its content is never
//! trusted, and the ordinary authenticated sync does the work.
use crate::{
    device_login::hub::{self, Invocation},
    server::Endpoints,
};
use anyhow::{Result, ensure};
use rand::Rng;
use serde::{Deserialize, de::IgnoredAny};
use std::{
    collections::VecDeque,
    sync::{Arc, Mutex, MutexGuard, PoisonError},
    time::{Duration, Instant},
};
use zeroize::Zeroizing;

const QUIET: Duration = Duration::from_secs(1);
const MAX_DELAY: Duration = Duration::from_secs(5);
const MIN_RETRY: Duration = Duration::from_secs(2);
/// The prototype's longest reconnect delay.
const MAX_RETRY: Duration = Duration::from_secs(5 * 60);
/// A connection this old proves the server is healthy again, so retries restart quickly.
const STABLE: Duration = Duration::from_secs(30);
const EXPIRY_MARGIN: Duration = Duration::from_secs(5);
const MAX_AUTH_REQUESTS: usize = 8;

/// What the application has to do; nothing else from the server is exposed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Signal {
    /// Run the ordinary sync, which also renews an expired access token.
    Sync,
    /// The server ended this account's sessions.
    LogOut,
    /// Another device asks to be approved; review it through the authenticated API.
    AuthRequest(String),
}

#[derive(Default)]
struct Pending {
    /// First and latest unreported sync trigger, so that bursts become one sync.
    sync: Option<(Instant, Instant)>,
    log_out: bool,
    auth_requests: VecDeque<String>,
}
impl Pending {
    fn sync(&mut self) {
        let now = Instant::now();
        self.sync.get_or_insert((now, now)).1 = now;
    }
    fn auth_request(&mut self, id: String) {
        if !self.auth_requests.contains(&id) && self.auth_requests.len() < MAX_AUTH_REQUESTS {
            self.auth_requests.push_back(id);
        }
    }
    fn take(&mut self) -> Option<Signal> {
        if std::mem::take(&mut self.log_out) {
            return Some(Signal::LogOut);
        }
        if let Some(id) = self.auth_requests.pop_front() {
            return Some(Signal::AuthRequest(id));
        }
        let (first, latest) = self.sync?;
        (latest.elapsed() >= QUIET || first.elapsed() >= MAX_DELAY).then(|| {
            self.sync = None;
            Signal::Sync
        })
    }
}

struct State {
    stopped: bool,
    access: Zeroizing<String>,
    expires: Instant,
    pending: Pending,
}
#[derive(Clone)]
struct Link(Arc<Mutex<State>>);
impl Link {
    fn lock(&self) -> MutexGuard<'_, State> {
        // Every update is a plain assignment, so a poisoned state is still consistent.
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }
    fn stop(&self) {
        let mut state = self.lock();
        state.stopped = true;
        state.access = Zeroizing::default();
    }
    fn stopped(&self) -> bool {
        self.lock().stopped
    }
}

/// The session's side of its listener: supplies renewed tokens and stops it when dropped.
#[derive(Default)]
pub(crate) struct Feed(Option<Link>);
impl Feed {
    pub(crate) fn publish(&self, access: &str, expires: Instant) {
        if let Some(link) = &self.0 {
            let mut state = link.lock();
            if !state.stopped {
                state.access = Zeroizing::new(access.to_owned());
                state.expires = expires;
            }
        }
    }
    /// Replaces any earlier listener of this session.
    ///
    /// # Errors
    /// Rejects an unsupported server environment or a worker that cannot be started.
    pub(crate) fn start(
        &mut self,
        endpoints: &Endpoints,
        device: String,
        access: &str,
        expires: Instant,
    ) -> Result<Listener> {
        ensure!(!device.is_empty(), "Missing device identifier");
        let url = hub::url(endpoints, "hub")?;
        let link = Link(Arc::new(Mutex::new(State {
            stopped: false,
            access: Zeroizing::new(access.to_owned()),
            expires,
            pending: Pending::default(),
        })));
        let worker = link.clone();
        std::thread::Builder::new()
            .name("notifications".into())
            .spawn(move || run(&worker, &url, &device))?;
        if let Some(previous) = self.0.replace(link.clone()) {
            previous.stop();
        }
        Ok(Listener(link))
    }
}
impl Drop for Feed {
    fn drop(&mut self) {
        if let Some(link) = &self.0 {
            link.stop();
        }
    }
}

/// A running listener, independent of the vault so it can be polled while the vault is busy.
/// Dropping it stops the connection; so does locking or signing out of its session.
pub struct Listener(Link);
impl Listener {
    /// Returns the next due signal without blocking on the network or the vault.
    pub fn poll(&self) -> Option<Signal> {
        let mut state = self.0.lock();
        if state.stopped {
            return None;
        }
        state.pending.take()
    }
    /// True once its session ended or a newer listener replaced it.
    pub fn is_stopped(&self) -> bool {
        self.0.stopped()
    }
}
impl Drop for Listener {
    fn drop(&mut self) {
        self.0.stop();
    }
}

fn run(link: &Link, url: &reqwest::Url, device: &str) {
    let mut delay = MIN_RETRY;
    while !link.stopped() {
        let (access, expires) = {
            let state = link.lock();
            (state.access.clone(), state.expires)
        };
        let mut connected = None;
        if expires <= Instant::now() + EXPIRY_MARGIN {
            // Only the session may spend the refresh token; its sync renews the access token.
            link.lock().pending.sync();
        } else if let Err(error) = hub::listen(
            url.clone(),
            Some(&access),
            None,
            || {
                ensure!(!link.stopped(), "Notification listener stopped");
                Ok(())
            },
            || {
                connected = Some(Instant::now());
                // Catch up on anything that happened while disconnected.
                link.lock().pending.sync();
            },
            |notification: Notification| {
                apply(notification, device, &mut link.lock().pending);
                false
            },
        ) && !link.stopped()
        {
            eprintln!("Notifications: {error:#}; reconnecting");
        }
        if connected.is_some_and(|at| at.elapsed() >= STABLE) {
            delay = MIN_RETRY;
        }
        // Jitter keeps many clients from reconnecting at once after a server restart.
        let resume = Instant::now() + delay.mul_f64(rand::thread_rng().gen_range(0.5..1.0));
        delay = (delay * 2).min(MAX_RETRY);
        while Instant::now() < resume && !link.stopped() {
            // A renewed token ends the wait early.
            if expires <= Instant::now() + EXPIRY_MARGIN && link.lock().expires != expires {
                break;
            }
            std::thread::sleep(Duration::from_millis(200));
        }
    }
}

#[derive(Deserialize)]
struct Notification {
    #[serde(rename = "ContextId", alias = "contextId", default)]
    context: Option<String>,
    #[serde(rename = "Type", alias = "type")]
    kind: u32,
    #[serde(rename = "Payload", alias = "payload", default)]
    payload: Option<Payload>,
}
impl Invocation for Notification {
    const TARGET: &'static str = "ReceiveMessage";
}
/// Payload shapes differ per type; anything unrecognised is kept out rather than rejected.
#[derive(Deserialize)]
#[serde(untagged)]
enum Payload {
    Fields {
        #[serde(rename = "Id", alias = "id", default)]
        id: Option<String>,
        #[serde(rename = "Reason", alias = "reason", default)]
        reason: Option<u8>,
    },
    Unknown(IgnoredAny),
}

fn apply(notification: Notification, device: &str, pending: &mut Pending) {
    if notification
        .context
        .is_some_and(|context| context.eq_ignore_ascii_case(device))
    {
        return;
    }
    let (id, reason) = match notification.payload {
        Some(Payload::Fields { id, reason }) => (id, reason),
        Some(Payload::Unknown(_)) | None => (None, None),
    };
    match notification.kind {
        // Ciphers, folders, vault, organization keys, settings, Sends and organization policy.
        0..=10 | 12..=14 | 17..=19 | 25 => pending.sync(),
        // A KDF change (0) or key rotation (1) keeps the session, as in the prototype.
        11 if matches!(reason, Some(0 | 1)) => pending.sync(),
        11 => pending.log_out = true,
        15 => {
            if let Some(id) = id.filter(|id| crate::server::validate_identifier(id).is_ok()) {
                pending.auth_request(id);
            }
        }
        _ => {}
    }
}
