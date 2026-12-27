use crate::session::verify as verify_binding;
use crate::ssh_keys;
use crate::vault::{Contents, Item, Kind};
use anyhow::{Context, Result, bail, ensure};
use base64::{Engine, engine::general_purpose::STANDARD};
use ring::signature::{Ed25519KeyPair, KeyPair};
use sha2::{Digest, Sha256};
use std::{
    collections::HashSet,
    path::Path,
    sync::{Arc, Mutex},
};
use tokio::{
    io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt},
    sync::{mpsc, oneshot},
    time::{Duration, timeout},
};

const MAX_FRAME: usize = 256 * 1024;
pub const APPROVAL_SECONDS: u64 = 60;
const UNLOCK_SECONDS: u64 = 60;
const MAX_KNOWN_BYTES: u64 = 256 * 1024;
pub struct Approval {
    pub name: String,
    pub fingerprint: String,
    pub digest: String,
    pub host: String,
    /// Approving also covers later sign-ins with this key to this verified host.
    pub remembers: bool,
    pub generation: u64,
    pub created: std::time::Instant,
    pub reply: oneshot::Sender<bool>,
}
#[derive(Default)]
pub struct State {
    pub data: Option<Contents>,
    pub enabled: bool,
    pub generation: u64,
    pub status: String,
    /// Set by an owner that can ask for an unlock; requests to a locked vault then wait for it.
    pub asks_unlock: bool,
    /// A request started waiting for an unlock; the owner clears it.
    pub unlock_requested: bool,
    /// Approved key and host fingerprints. The owner clears them when the vault locks.
    pub remembered: HashSet<(String, String)>,
    /// Public keys of the vault that was open last. While it is locked they answer key listings,
    /// so only a request to sign with one of them asks for an unlock.
    pub known: Vec<Vec<u8>>,
}
impl State {
    fn usable(&self) -> impl Iterator<Item = &Item> {
        self.data
            .iter()
            .flat_map(|data| &data.items)
            .filter(|i| i.kind == Kind::Ssh && !i.trash && !i.archived)
    }
    fn knows(&self, blob: &[u8]) -> bool {
        self.known.iter().any(|known| known == blob)
    }
    /// Takes the public keys of the open vault; true when they changed.
    ///
    /// # Errors
    /// Fails on a key without a readable public part.
    pub fn learn(&mut self) -> Result<bool> {
        if self.data.is_none() {
            return Ok(false);
        }
        let known = self
            .usable()
            .map(|i| public_blob(&i.secret))
            .collect::<Result<Vec<_>>>()?;
        let changed = known != self.known;
        self.known = known;
        Ok(changed)
    }
}
pub type Shared = Arc<Mutex<State>>;

/// Reads the public keys remembered beside `base`.
///
/// # Errors
/// Fails on an unreadable, oversized or invalid file.
pub fn load_known(base: &Path) -> Result<Vec<Vec<u8>>> {
    let file = match std::fs::File::open(base.with_extension("ssh-public-keys")) {
        Ok(file) => file,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(error) => return Err(error).context("Cannot open remembered SSH public keys"),
    };
    let mut bytes = Vec::new();
    std::io::Read::read_to_end(
        &mut std::io::Read::take(file, MAX_KNOWN_BYTES + 1),
        &mut bytes,
    )?;
    ensure!(
        bytes.len() as u64 <= MAX_KNOWN_BYTES,
        "Remembered SSH public keys are too large"
    );
    serde_json::from_slice::<Vec<String>>(&bytes)?
        .iter()
        .map(|key| {
            STANDARD
                .decode(key)
                .context("Invalid remembered SSH public key")
        })
        .collect()
}
/// Remembers public keys beside `base`; an empty list removes the file. Names stay in the vault.
///
/// # Errors
/// Fails when the file cannot be replaced or removed.
pub fn save_known(base: &Path, known: &[Vec<u8>]) -> Result<()> {
    let path = base.with_extension("ssh-public-keys");
    if known.is_empty() {
        return match std::fs::remove_file(&path) {
            Err(error) if error.kind() != std::io::ErrorKind::NotFound => {
                Err(error).context("Cannot forget SSH public keys")
            }
            _ => Ok(()),
        };
    }
    let keys: Vec<_> = known.iter().map(|key| STANDARD.encode(key)).collect();
    let pending = base.with_extension("ssh-public-keys.pending");
    crate::atomic_file::replace(&pending, &path, &serde_json::to_vec(&keys)?)
        .context("Cannot remember SSH public keys")
}

pub fn put_string(buf: &mut Vec<u8>, bytes: &[u8]) {
    buf.extend_from_slice(&(bytes.len() as u32).to_be_bytes());
    buf.extend_from_slice(bytes);
}
pub fn read_string<'a>(bytes: &mut &'a [u8]) -> Option<&'a [u8]> {
    let n = u32::from_be_bytes(bytes.get(..4)?.try_into().ok()?) as usize;
    let value = bytes.get(4..4usize.checked_add(n)?)?;
    *bytes = bytes.get(4 + n..)?;
    Some(value)
}
/// The signing pair of an Ed25519 key.
///
/// # Errors
/// Returns an error for invalid keys and other key types.
pub fn key(secret: &str) -> Result<Ed25519KeyPair> {
    let key = ssh_keys::parse(secret)?;
    let pair = key.key_data().ed25519().context("Not an Ed25519 key")?;
    Ed25519KeyPair::from_seed_and_public_key(&pair.private.to_bytes(), &pair.public.0)
        .map_err(|_| anyhow::anyhow!("Invalid Ed25519 key"))
}
fn public_blob_from_key(key: &Ed25519KeyPair) -> Vec<u8> {
    let mut blob = vec![];
    put_string(&mut blob, b"ssh-ed25519");
    put_string(&mut blob, key.public_key().as_ref());
    blob
}
pub fn public_blob(secret: &str) -> Result<Vec<u8>> {
    Ok(ssh_keys::parse(secret)?.public_key().to_bytes()?)
}
pub fn public_line(secret: &str, name: &str) -> Result<String> {
    Ok(public_metadata(secret, name)?.public_key)
}
#[derive(Debug, PartialEq, Eq)]
pub struct PublicMetadata {
    pub public_key: String,
    pub fingerprint: String,
}
pub fn public_metadata(secret: &str, name: &str) -> Result<PublicMetadata> {
    let blob = public_blob(secret)?;
    let algorithm = read_string(&mut blob.as_slice())
        .and_then(|name| std::str::from_utf8(name).ok())
        .context("Missing SSH algorithm")?
        .to_owned();
    Ok(PublicMetadata {
        public_key: format!(
            "{algorithm} {} {}",
            STANDARD.encode(&blob),
            name.replace(['\r', '\n'], " ")
        ),
        fingerprint: fingerprint(&blob),
    })
}
pub fn fingerprint(blob: &[u8]) -> String {
    format!(
        "SHA256:{}",
        base64::engine::general_purpose::STANDARD_NO_PAD.encode(Sha256::digest(blob))
    )
}
pub fn generate() -> String {
    let mut seed = zeroize::Zeroizing::new([0; 32]);
    use rand::RngCore;
    rand::rngs::OsRng.fill_bytes(seed.as_mut());
    let key = Ed25519KeyPair::from_seed_unchecked(seed.as_ref())
        .expect("A 32-byte Ed25519 seed is valid");
    let mut check = [0; 4];
    rand::rngs::OsRng.fill_bytes(&mut check);
    let mut private = zeroize::Zeroizing::new(Vec::new());
    private.extend_from_slice(&check);
    private.extend_from_slice(&check);
    put_string(&mut private, b"ssh-ed25519");
    put_string(&mut private, key.public_key().as_ref());
    let mut pair = zeroize::Zeroizing::new(Vec::from(seed.as_ref()));
    pair.extend_from_slice(key.public_key().as_ref());
    put_string(&mut private, &pair);
    put_string(&mut private, b"");
    let padding = 8 - private.len() % 8;
    for byte in 1..=padding {
        private.push(byte as u8);
    }
    let mut packet = zeroize::Zeroizing::new(Vec::from(b"openssh-key-v1\0".as_slice()));
    put_string(&mut packet, b"none");
    put_string(&mut packet, b"none");
    put_string(&mut packet, b"");
    packet.extend_from_slice(&1u32.to_be_bytes());
    put_string(&mut packet, &public_blob_from_key(&key));
    put_string(&mut packet, &private);
    let encoded = zeroize::Zeroizing::new(STANDARD.encode(&packet));
    let mut value = String::from("-----BEGIN OPENSSH PRIVATE KEY-----\n");
    for line in encoded.as_bytes().chunks(70) {
        value.push_str(std::str::from_utf8(line).expect("Base64 is ASCII"));
        value.push('\n');
    }
    value.push_str("-----END OPENSSH PRIVATE KEY-----\n");
    value
}
pub fn endpoint() -> String {
    #[cfg(windows)]
    {
        r"\\.\pipe\openssh-ssh-agent".into()
    }
    #[cfg(unix)]
    {
        std::env::temp_dir()
            .join(format!("harbor-vault-agent-{}", current_uid()))
            .join("agent.sock")
            .display()
            .to_string()
    }
}
pub fn spawn(shared: Shared, approvals: mpsc::Sender<Approval>) {
    std::thread::spawn(move || {
        let result = (|| -> Result<()> {
            let runtime = tokio::runtime::Builder::new_multi_thread()
                .worker_threads(2)
                .enable_all()
                .build()?;
            runtime.block_on(async {
                loop {
                    while !shared.lock().expect("Agent state poisoned").enabled {
                        shared.lock().expect("Agent state poisoned").status="Disabled".into();
                        tokio::time::sleep(Duration::from_millis(200)).await;
                    }
                    tokio::select! {
                        result=listen(shared.clone(),approvals.clone()) => {
                            if let Err(error)=result {shared.lock().expect("Agent state poisoned").status=format!("Agent unavailable: {error:#}");}
                            // The pipe may still be held by an old connection or another agent.
                            tokio::select! {()=tokio::time::sleep(Duration::from_secs(5))=>{},()=wait_disabled(&shared)=>{}}
                        },
                        ()=wait_disabled(&shared)=>{},
                    }
                }
                #[expect(unreachable_code, reason="agent loop runs until the application exits")]
                Ok::<(),anyhow::Error>(())
            })
        })();
        if let Err(error) = result {
            shared.lock().expect("Agent state poisoned").status =
                format!("Agent unavailable: {error:#}");
        }
    });
}
async fn wait_disabled(shared: &Shared) {
    loop {
        tokio::time::sleep(Duration::from_millis(100)).await;
        if !shared.lock().expect("Agent state poisoned").enabled {
            return;
        }
    }
}
/// Asks the owner to unlock and waits. A timeout leaves the request to a locked vault, which signs
/// nothing.
async fn wait_unlocked(shared: &Shared) {
    {
        let mut state = shared.lock().expect("Agent state poisoned");
        if !state.asks_unlock || !state.enabled || state.data.is_some() {
            return;
        }
        state.unlock_requested = true;
    }
    let unlocked = async {
        loop {
            tokio::time::sleep(Duration::from_millis(100)).await;
            let state = shared.lock().expect("Agent state poisoned");
            if !state.enabled || state.data.is_some() {
                return;
            }
        }
    };
    let _ = timeout(Duration::from_secs(UNLOCK_SECONDS), unlocked).await;
}
async fn listen(shared: Shared, approvals: mpsc::Sender<Approval>) -> Result<()> {
    #[cfg(windows)]
    {
        use tokio::net::windows::named_pipe::ServerOptions;
        // First-instance creation refuses an existing agent instead of competing for its pipe.
        let mut server = ServerOptions::new()
            .first_pipe_instance(true)
            .reject_remote_clients(true)
            .create(endpoint())?;
        shared.lock().expect("Agent state poisoned").status =
            "Listening · Windows OpenSSH pipe".into();
        loop {
            server.connect().await?;
            let next = ServerOptions::new()
                .reject_remote_clients(true)
                .create(endpoint())?;
            let stream = std::mem::replace(&mut server, next);
            let s = shared.clone();
            let a = approvals.clone();
            tokio::spawn(async move {
                if let Err(e) = connection(stream, s.clone(), a).await {
                    s.lock().expect("Agent state poisoned").status =
                        format!("SSH connection ended: {e}");
                }
            });
        }
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::{DirBuilderExt, FileTypeExt, MetadataExt, PermissionsExt};
        let path = std::path::PathBuf::from(endpoint());
        let parent = path.parent().context("No socket directory")?;
        if !parent.exists() {
            std::fs::DirBuilder::new().mode(0o700).create(parent)?;
        }
        let metadata = std::fs::symlink_metadata(parent)?;
        ensure!(
            metadata.is_dir()
                && !metadata.file_type().is_symlink()
                && metadata.uid() == current_uid(),
            "Agent directory must belong to the current user"
        );
        std::fs::set_permissions(parent, std::fs::Permissions::from_mode(0o700))?;
        if let Ok(metadata) = std::fs::symlink_metadata(&path) {
            ensure!(
                metadata.file_type().is_socket() && metadata.uid() == current_uid(),
                "Agent socket is not owned by the current user"
            );
            match tokio::net::UnixStream::connect(&path).await {
                Ok(_) => bail!("Another agent already owns this socket"),
                Err(error) if error.kind() == std::io::ErrorKind::ConnectionRefused => {
                    std::fs::remove_file(&path)?
                }
                Err(error) => return Err(error.into()),
            }
        }
        let listener = tokio::net::UnixListener::bind(&path)?;
        let _cleanup = SocketCleanup(path.clone());
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o600))?;
        shared.lock().expect("Agent state poisoned").status =
            format!("Listening · {}", path.display());
        loop {
            let (stream, _) = listener.accept().await?;
            let s = shared.clone();
            let a = approvals.clone();
            tokio::spawn(async move {
                if let Err(e) = connection(stream, s.clone(), a).await {
                    s.lock().expect("Agent state poisoned").status =
                        format!("SSH connection ended: {e}");
                }
            });
        }
    }
}
pub(crate) async fn connection<S: AsyncRead + AsyncWrite + Unpin>(
    mut stream: S,
    shared: Shared,
    approvals: mpsc::Sender<Approval>,
) -> Result<()> {
    let mut binding: Option<(Vec<u8>, String)> = None;
    let mut bound = false;
    loop {
        let length = match timeout(Duration::from_secs(120), stream.read_u32()).await {
            Ok(Ok(n)) => n as usize,
            _ => return Ok(()),
        };
        ensure!(
            (1..=MAX_FRAME).contains(&length),
            "SSH frame size is invalid"
        );
        let mut body = vec![0; length];
        timeout(Duration::from_secs(10), stream.read_exact(&mut body)).await??;
        if body[0] == 27 {
            let result = if bound {
                Err(anyhow::anyhow!("Repeated session binding is not supported"))
            } else {
                verify_binding(&body[1..])
            };
            bound = true;
            let reply = if result.is_ok() { 6 } else { 5 };
            // Without a verified host every signature on this connection needs its own approval.
            binding = match result {
                Ok(value) => Some(value),
                Err(error) => {
                    shared.lock().expect("Agent state poisoned").status =
                        format!("SSH server not verified: {error}");
                    None
                }
            };
            stream.write_u32(1).await?;
            stream.write_all(&[reply]).await?;
            continue;
        }
        if body[0] == 13
            && let Some((session, _)) = &binding
        {
            let mut payload = &body[1..];
            read_string(&mut payload).context("Missing public key")?;
            let mut signed = read_string(&mut payload).context("Missing data")?;
            ensure!(
                read_string(&mut signed) == Some(session.as_slice()),
                "Signing session does not match verified host binding"
            );
        }
        // OpenSSH lists keys for every connection, also those that sign in with a key file.
        if body[0] == 13
            && read_string(&mut &body[1..])
                .is_some_and(|blob| shared.lock().expect("Agent state poisoned").knows(blob))
        {
            wait_unlocked(&shared).await;
        }
        let handled = handle_with_host(
            &body,
            &shared,
            &approvals,
            binding.as_ref().map(|(_, host)| host.as_str()),
        );
        let handled = tokio::select! {
            handled = handled => handled,
            // A client that gave up must not leave its approval request on screen.
            early = stream.read_u8() => {
                ensure!(early.is_err(), "SSH client sent data before its reply");
                return Ok(());
            }
        };
        let response = handled.unwrap_or_else(|error| {
            shared.lock().expect("Agent state poisoned").status =
                format!("SSH request rejected: {error}");
            vec![5]
        });
        stream.write_u32(response.len() as u32).await?;
        stream.write_all(&response).await?;
    }
}
pub async fn handle(
    body: &[u8],
    shared: &Shared,
    approvals: &mpsc::Sender<Approval>,
) -> Result<Vec<u8>> {
    handle_with_host(body, shared, approvals, None).await
}
async fn handle_with_host(
    body: &[u8],
    shared: &Shared,
    approvals: &mpsc::Sender<Approval>,
    host: Option<&str>,
) -> Result<Vec<u8>> {
    let Some((&kind, mut rest)) = body.split_first() else {
        bail!("Empty SSH message")
    };
    if kind == 11 {
        ensure!(rest.is_empty(), "Invalid identities request");
        let state = shared.lock().expect("Agent state poisoned");
        let mut response = vec![12];
        if !state.enabled || state.data.is_none() {
            let known: &[_] = if state.enabled { &state.known } else { &[] };
            response.extend_from_slice(&(known.len() as u32).to_be_bytes());
            for blob in known {
                put_string(&mut response, blob);
                put_string(&mut response, b"Harbor Vault (locked)");
            }
            return Ok(response);
        }
        let items: Vec<_> = state.usable().collect();
        response.extend_from_slice(&(items.len() as u32).to_be_bytes());
        for i in items {
            put_string(&mut response, &public_blob(&i.secret)?);
            put_string(&mut response, i.name.as_bytes());
        }
        return Ok(response);
    }
    ensure!(kind == 13, "Unsupported SSH request");
    let blob = read_string(&mut rest).context("Missing SSH public key")?;
    let message = read_string(&mut rest).context("Missing signing payload")?;
    let flags = u32::from_be_bytes(rest.try_into().context("Invalid signing flags")?);
    let rsa = read_string(&mut &blob[..]) == Some(b"ssh-rsa".as_slice());
    ensure!(
        if rsa {
            matches!(flags, ssh_keys::RSA_SHA2_256 | ssh_keys::RSA_SHA2_512)
        } else {
            flags == 0
        },
        "Unsupported signing flags"
    );
    // Only a verified host is remembered: without one, an approval would cover any server.
    let grant = host.map(|host| (fingerprint(blob), host.to_owned()));
    let (id, name, generation, approved) = {
        let state = shared.lock().expect("Agent state poisoned");
        ensure!(state.enabled, "SSH agent disabled");
        let data = state.data.as_ref().context("Unlock your vault to sign")?;
        let item = data
            .items
            .iter()
            .find(|i| {
                i.kind == Kind::Ssh
                    && !i.trash
                    && !i.archived
                    && public_blob(&i.secret).is_ok_and(|b| b == blob)
            })
            .context("Key not found")?;
        (
            item.id.clone(),
            item.name.clone(),
            state.generation,
            grant
                .as_ref()
                .is_some_and(|grant| state.remembered.contains(grant)),
        )
    };
    if !approved {
        let (reply, answer) = oneshot::channel();
        approvals
            .try_send(Approval {
                name,
                fingerprint: fingerprint(blob),
                digest: STANDARD.encode(Sha256::digest(message)),
                host: host.unwrap_or("Unbound local request").to_string(),
                remembers: grant.is_some(),
                generation,
                created: std::time::Instant::now(),
                reply,
            })
            .context("Approval queue is full")?;
        ensure!(
            timeout(Duration::from_secs(APPROVAL_SECONDS), answer).await??,
            "Signing was declined"
        );
    }
    let mut state = shared.lock().expect("Agent state poisoned");
    ensure!(
        state.enabled && state.generation == generation,
        "Vault changed while awaiting approval"
    );
    if let Some(grant) = grant {
        state.remembered.insert(grant);
    }
    let item = state
        .data
        .as_ref()
        .context("Vault is locked")?
        .items
        .iter()
        .find(|i| i.id == id && !i.trash && !i.archived)
        .context("Key removed")?;
    let sig = ssh_keys::sign(&ssh_keys::parse(&item.secret)?, message, flags)?;
    let mut response = vec![14];
    put_string(&mut response, &sig);
    Ok(response)
}

#[cfg(unix)]
fn current_uid() -> u32 {
    // SAFETY: geteuid has no pointer or lifetime preconditions.
    unsafe { libc::geteuid() }
}
#[cfg(unix)]
struct SocketCleanup(std::path::PathBuf);
#[cfg(unix)]
impl Drop for SocketCleanup {
    fn drop(&mut self) {
        if let Err(error) = std::fs::remove_file(&self.0) {
            eprintln!("Cannot remove owned agent socket: {error}");
        }
    }
}
