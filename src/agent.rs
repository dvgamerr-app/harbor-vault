use crate::session::verify as verify_binding;
use crate::vault::{Contents, Kind};
use anyhow::{Context, Result, bail, ensure};
use base64::{Engine, engine::general_purpose::STANDARD};
use ring::signature::{Ed25519KeyPair, KeyPair};
use sha2::{Digest, Sha256};
use std::sync::{Arc, Mutex};
use tokio::{
    io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt},
    sync::{mpsc, oneshot},
    time::{Duration, timeout},
};

const MAX_FRAME: usize = 256 * 1024;
pub const APPROVAL_SECONDS: u64 = 60;
pub struct Approval {
    pub name: String,
    pub fingerprint: String,
    pub digest: String,
    pub host: String,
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
}
pub type Shared = Arc<Mutex<State>>;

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
pub fn key(secret: &str) -> Result<Ed25519KeyPair> {
    if let Some(seed) = secret.strip_prefix("ed25519:") {
        let bytes = zeroize::Zeroizing::new(STANDARD.decode(seed.trim())?);
        return Ed25519KeyPair::from_seed_unchecked(&bytes)
            .map_err(|_| anyhow::anyhow!("Invalid Ed25519 seed"));
    }
    ensure!(
        secret.starts_with("-----BEGIN OPENSSH PRIVATE KEY-----"),
        "Use an Ed25519 OpenSSH private key, or generate a key here"
    );
    let text = secret
        .lines()
        .filter(|s| !s.starts_with("-----"))
        .collect::<String>();
    let bytes = zeroize::Zeroizing::new(STANDARD.decode(text)?);
    let mut rest = bytes
        .strip_prefix(b"openssh-key-v1\0")
        .context("Invalid OpenSSH header")?;
    ensure!(
        read_string(&mut rest) == Some(b"none".as_slice()),
        "Encrypted SSH key imports are not supported yet"
    );
    ensure!(
        read_string(&mut rest) == Some(b"none".as_slice()),
        "Unsupported SSH key KDF"
    );
    ensure!(
        read_string(&mut rest) == Some(b"".as_slice()),
        "Unexpected KDF options"
    );
    ensure!(
        rest.get(..4) == Some(1u32.to_be_bytes().as_slice()),
        "Expected one SSH key"
    );
    rest = &rest[4..];
    let outer_public = read_string(&mut rest).context("Missing public key")?;
    let mut private = read_string(&mut rest).context("Missing private key")?;
    ensure!(rest.is_empty(), "Trailing OpenSSH data");
    ensure!(
        private.len() >= 8 && private[..4] == private[4..8],
        "Invalid key check values"
    );
    private = &private[8..];
    ensure!(
        read_string(&mut private) == Some(b"ssh-ed25519".as_slice()),
        "Only Ed25519 SSH keys are supported in this build"
    );
    let public = read_string(&mut private).context("Missing Ed25519 public key")?;
    let pair = read_string(&mut private).context("Missing Ed25519 private key")?;
    ensure!(
        pair.len() == 64 && public.len() == 32 && pair[32..] == *public,
        "Inconsistent key material"
    );
    let key = Ed25519KeyPair::from_seed_and_public_key(&pair[..32], public)
        .map_err(|_| anyhow::anyhow!("Invalid Ed25519 key"))?;
    read_string(&mut private).context("Missing SSH comment")?;
    ensure!(
        private
            .iter()
            .enumerate()
            .all(|(i, b)| usize::from(*b) == i + 1),
        "Invalid OpenSSH padding"
    );
    ensure!(
        public_blob_from_key(&key) == outer_public,
        "Public key does not match private key"
    );
    Ok(key)
}
fn public_blob_from_key(key: &Ed25519KeyPair) -> Vec<u8> {
    let mut blob = vec![];
    put_string(&mut blob, b"ssh-ed25519");
    put_string(&mut blob, key.public_key().as_ref());
    blob
}
pub fn public_blob(secret: &str) -> Result<Vec<u8>> {
    Ok(public_blob_from_key(&key(secret)?))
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
    Ok(PublicMetadata {
        public_key: format!(
            "ssh-ed25519 {} {}",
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
                            while shared.lock().expect("Agent state poisoned").enabled {tokio::time::sleep(Duration::from_millis(200)).await;}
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
            let result = if binding.is_none() {
                verify_binding(&body[1..])
            } else {
                anyhow::bail!("Repeated session binding is not supported")
            };
            match result {
                Ok(value) => {
                    binding = Some(value);
                    stream.write_u32(1).await?;
                    stream.write_all(&[6]).await?;
                    continue;
                }
                Err(error) => {
                    stream.write_u32(1).await?;
                    stream.write_all(&[5]).await?;
                    return Err(error);
                }
            }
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
        let response = handle_with_host(
            &body,
            &shared,
            &approvals,
            binding.as_ref().map(|(_, host)| host.as_str()),
        )
        .await
        .unwrap_or_else(|error| {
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
        let items = state
            .data
            .as_ref()
            .filter(|_| state.enabled)
            .map(|d| {
                d.items
                    .iter()
                    .filter(|i| i.kind == Kind::Ssh && !i.trash && !i.archived)
                    .collect::<Vec<_>>()
            })
            .unwrap_or_default();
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
    ensure!(rest == [0, 0, 0, 0], "Unsupported signing flags");
    let (id, name, generation) = {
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
        (item.id.clone(), item.name.clone(), state.generation)
    };
    let (reply, answer) = oneshot::channel();
    approvals
        .try_send(Approval {
            name,
            fingerprint: fingerprint(blob),
            digest: STANDARD.encode(Sha256::digest(message)),
            host: host.unwrap_or("Unbound local request").to_string(),
            generation,
            created: std::time::Instant::now(),
            reply,
        })
        .context("Approval queue is full")?;
    ensure!(
        timeout(Duration::from_secs(APPROVAL_SECONDS), answer).await??,
        "Signing was declined"
    );
    let state = shared.lock().expect("Agent state poisoned");
    ensure!(
        state.enabled && state.generation == generation,
        "Vault changed while awaiting approval"
    );
    let item = state
        .data
        .as_ref()
        .context("Vault is locked")?
        .items
        .iter()
        .find(|i| i.id == id && !i.trash && !i.archived)
        .context("Key removed")?;
    let key = key(&item.secret)?;
    let signature = key.sign(message);
    let mut sig = vec![];
    put_string(&mut sig, b"ssh-ed25519");
    put_string(&mut sig, signature.as_ref());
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
