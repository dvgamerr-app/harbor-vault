//! Bounded native-messaging framing and source client announcements.
use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize};
use tokio::io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt};

#[cfg(target_os = "windows")]
mod windows;
#[cfg(target_os = "windows")]
pub(crate) use windows::client_program;
#[cfg(target_os = "windows")]
pub use windows::{ClientId, Event, Server, default_scope, pipe_name, proxy};

/// The source native-messaging limit, applied before allocating a payload.
pub const MAX_FRAME_BYTES: usize = 1024 * 1024;
/// Bounded per-client and host message queues.
pub const CHANNEL_CAPACITY: usize = 32;

/// Client identity announced by the proxy before any relayed frame.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(
    tag = "clientType",
    rename_all = "lowercase",
    rename_all_fields = "camelCase"
)]
pub enum Announcement {
    Cli,
    Chrome { extension_id: String },
    Firefox { extension_id: String },
    Autofill,
    Unknown,
}
impl Announcement {
    /// Classifies the source proxy's CLI, Chromium, Firefox or unknown launch arguments.
    pub fn from_args(args: &[String]) -> Self {
        if args.iter().any(|argument| argument == "--client=cli") {
            Self::Cli
        } else if let Some(origin) = args
            .first()
            .and_then(|argument| argument.strip_prefix("chrome-extension://"))
        {
            Self::Chrome {
                extension_id: origin.trim_end_matches('/').into(),
            }
        } else if let [manifest, extension, ..] = args
            && manifest.ends_with(".json")
        {
            Self::Firefox {
                extension_id: extension.clone(),
            }
        } else {
            Self::Unknown
        }
    }
}

/// Reads a source native-endian frame; a clean EOF is distinct from truncation.
/// If this future is canceled, close the stream rather than starting a new read.
/// # Errors
/// Reports incomplete headers/payloads, oversized frames and stream errors.
pub async fn read_frame(reader: &mut (impl AsyncRead + Unpin)) -> Result<Option<Vec<u8>>> {
    let mut header = [0; 4];
    if reader
        .read(&mut header[..1])
        .await
        .context("Cannot read native frame")?
        == 0
    {
        return Ok(None);
    }
    reader
        .read_exact(&mut header[1..])
        .await
        .context("Incomplete native frame header")?;
    let length = u32::from_ne_bytes(header) as usize;
    ensure!(length <= MAX_FRAME_BYTES, "Native frame exceeds 1 MiB");
    let mut payload = vec![0; length];
    reader
        .read_exact(&mut payload)
        .await
        .context("Incomplete native frame payload")?;
    Ok(Some(payload))
}

/// Writes and flushes one bounded source native-endian frame.
/// # Errors
/// Rejects oversized payloads and reports stream failures.
pub async fn write_frame(writer: &mut (impl AsyncWrite + Unpin), payload: &[u8]) -> Result<()> {
    ensure!(
        payload.len() <= MAX_FRAME_BYTES,
        "Native frame exceeds 1 MiB"
    );
    writer
        .write_all(&u32::try_from(payload.len())?.to_ne_bytes())
        .await
        .context("Cannot write native frame header")?;
    writer
        .write_all(payload)
        .await
        .context("Cannot write native frame payload")?;
    writer.flush().await.context("Cannot flush native frame")
}
