//! The socket between the application and its AutoFill extension (installer/macos), and the list
//! of passkeys that macOS offers.
use super::{Approval, Reply};
use crate::{
    native_messaging::{read_frame, write_frame},
    passkey::{Operation, Passkey, Question, web_answer},
};
use anyhow::{Context, Result, ensure};
use base64::{Engine, engine::general_purpose::STANDARD};
use core_foundation::{base::TCFType, data::CFData};
use objc2::{AnyThread, rc::Retained, runtime::ProtocolObject};
use objc2_authentication_services::{
    ASCredentialIdentity, ASCredentialIdentityStore, ASCredentialIdentityStoreState,
    ASPasskeyCredentialIdentity,
};
use objc2_foundation::{NSArray, NSData, NSError, NSFileManager, NSString};
use security_framework::os::macos::code_signing::{
    Flags, GuestAttributes, SecCode, SecRequirement,
};
use serde::{Deserialize, Serialize};
use std::{
    os::{
        fd::AsRawFd,
        unix::{fs::PermissionsExt, net::UnixStream as StdStream},
    },
    path::PathBuf,
    ptr::NonNull,
    sync::{atomic::AtomicBool, mpsc as std_mpsc},
    time::Duration,
};
use tokio::{
    net::{UnixListener, UnixStream},
    sync::{mpsc, oneshot},
};

/// The Apple developer team that signs the application. Without one, macOS loads no extension.
const TEAM: Option<&str> = option_env!("HARBOR_VAULT_TEAM_ID");
/// Same as in installer/macos/build.sh.
const BUNDLE: &str = "app.dvgamerr.harbor-vault";

/// The question of the extension. A second message, of any content, confirms the user.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Ask {
    create: bool,
    site: String,
    user: String,
    account: String,
    client_hash: String,
    credentials: Vec<String>,
}
impl TryFrom<Ask> for Question {
    type Error = anyhow::Error;
    fn try_from(ask: Ask) -> Result<Self> {
        Ok(Self {
            operation: if ask.create {
                Operation::Create
            } else {
                Operation::SignIn
            },
            // macOS names neither the website nor the person.
            site_name: ask.site.clone(),
            site: ask.site,
            user: STANDARD.decode(ask.user)?,
            display_name: ask.account.clone(),
            account: ask.account,
            client_hash: STANDARD
                .decode(ask.client_hash)?
                .try_into()
                .ok()
                .context("Invalid client data hash")?,
            credentials: ask
                .credentials
                .iter()
                .map(|id| STANDARD.decode(id))
                .collect::<Result<_, _>>()?,
        })
    }
}

/// One answer to the extension. Binary fields are Base64.
#[derive(Default, Serialize)]
struct Answer {
    status: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    account: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    credential: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    attestation: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    data: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    signature: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    user: Option<String>,
}
impl From<Reply> for Answer {
    fn from(reply: Reply) -> Self {
        let status = |status| Self {
            status,
            ..Self::default()
        };
        match reply {
            Reply::Verify { account, .. } => Self {
                account: Some(account),
                ..status("verify")
            },
            Reply::Done(ctap) => match web_answer(&ctap) {
                Ok(answer) => Self {
                    credential: Some(STANDARD.encode(answer.credential)),
                    attestation: answer.attestation.map(|bytes| STANDARD.encode(bytes)),
                    data: Some(STANDARD.encode(answer.data)),
                    signature: answer.signature.map(|bytes| STANDARD.encode(bytes)),
                    user: Some(STANDARD.encode(answer.user)),
                    ..status("done")
                },
                Err(error) => {
                    eprintln!("Cannot encode the passkey answer: {error:#}");
                    status("failed")
                }
            },
            Reply::Declined => status("declined"),
            Reply::NotFound => status("notFound"),
            Reply::Excluded => status("excluded"),
            Reply::Unlocked(_) | Reply::Failed => status("failed"),
        }
    }
}

fn socket(team: &str) -> Result<PathBuf> {
    let group = NSString::from_str(&format!("{team}.{BUNDLE}"));
    let folder = NSFileManager::defaultManager()
        .containerURLForSecurityApplicationGroupIdentifier(&group)
        .and_then(|url| url.path())
        .context("macOS gives no access to the shared folder of the extension")?;
    Ok(PathBuf::from(folder.to_string()).join("passkey"))
}

pub(super) async fn listen(_: &AtomicBool, approvals: &mpsc::Sender<Approval>) -> Result<()> {
    let Some(team) = TEAM else {
        return Ok(());
    };
    let path = socket(team)?;
    // The socket of an application that ended stays behind and refuses connections.
    if path.exists() {
        ensure!(
            StdStream::connect(&path).is_err(),
            "Another Harbor Vault already answers passkey requests"
        );
        std::fs::remove_file(&path).context("Cannot replace the passkey socket")?;
    }
    let listener = UnixListener::bind(&path).context("Cannot open the passkey socket")?;
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o600))?;
    loop {
        let (stream, _) = listener
            .accept()
            .await
            .context("Cannot accept a passkey request")?;
        let approvals = approvals.clone();
        tokio::spawn(async move {
            if let Err(error) = answer(stream, team, &approvals).await {
                eprintln!("Cannot answer a passkey request: {error:#}");
            }
        });
    }
}

/// Serves one request. Returning drops the reply channel, which tells the window that the
/// request is gone.
async fn answer(stream: UnixStream, team: &str, approvals: &mpsc::Sender<Approval>) -> Result<()> {
    check_peer(&stream, team).context("Refused a program that is not the extension")?;
    let (mut reader, mut writer) = stream.into_split();
    let frame = read_frame(&mut reader).await?.context("No request")?;
    let question = serde_json::from_slice::<Ask>(&frame)?.try_into()?;
    let (replies, mut answers) = mpsc::unbounded_channel();
    let (verified, confirmation) = oneshot::channel();
    let sent = approvals.try_send(Approval {
        question,
        replies,
        verified: confirmation,
    });
    if sent.is_err() {
        let busy = serde_json::to_vec(&Answer::from(Reply::Declined))?;
        return write_frame(&mut writer, &busy).await;
    }
    // Reading a frame cannot be interrupted, so it runs beside the answers.
    let connection = async move {
        let mut verified = Some(verified);
        while let Ok(Some(_)) = read_frame(&mut reader).await {
            if let Some(verified) = verified.take() {
                // A request that already ended has nobody left to tell.
                let _ = verified.send(());
            }
        }
    };
    let work = async {
        loop {
            let reply = answers.recv().await.unwrap_or(Reply::Declined);
            let more = matches!(reply, Reply::Verify { .. });
            write_frame(&mut writer, &serde_json::to_vec(&Answer::from(reply))?).await?;
            if !more {
                return Ok(());
            }
        }
    };
    tokio::select! {
        result = work => result,
        () = connection => Ok(()),
    }
}

/// Lets only the extension ask, signed by the same team. Any program can reach the socket.
fn check_peer(stream: &UnixStream, team: &str) -> Result<()> {
    let mut token = [0_u8; 32];
    let mut length = token.len() as libc::socklen_t;
    // SAFETY: the socket is open, and the output buffer has the given length.
    let result = unsafe {
        libc::getsockopt(
            stream.as_raw_fd(),
            libc::SOL_LOCAL,
            libc::LOCAL_PEERTOKEN,
            token.as_mut_ptr().cast(),
            &raw mut length,
        )
    };
    if result != 0 {
        return Err(std::io::Error::last_os_error()).context("Cannot identify the program");
    }
    ensure!(
        length as usize == token.len(),
        "Unexpected audit token length"
    );
    let token = CFData::from_buffer(&token);
    let mut attributes = GuestAttributes::new();
    attributes.set_audit_token(token.as_concrete_TypeRef());
    let requirement: SecRequirement = format!(
        "anchor apple generic and identifier \"{BUNDLE}.autofill\" and certificate leaf[subject.OU] = \"{team}\""
    )
    .parse()?;
    SecCode::copy_guest_with_attribues(None, &attributes, Flags::NONE)?
        .check_validity(Flags::NONE, &requirement)?;
    Ok(())
}

/// Gives macOS the websites and account names of the passkeys to offer. False while the
/// user has not turned the extension on, so nothing was sent.
///
/// # Errors
/// Fails when macOS refuses the list or does not answer.
pub fn publish(passkeys: &[Passkey]) -> Result<bool> {
    const TIMEOUT: Duration = Duration::from_secs(10);
    if TEAM.is_none() {
        return Ok(false);
    }
    // SAFETY: the shared store may be used from any thread, and the blocks own what they use.
    unsafe {
        let store = ASCredentialIdentityStore::sharedStore();
        let (sender, enabled) = std_mpsc::channel();
        store.getCredentialIdentityStoreStateWithCompletion(&block2::RcBlock::new(
            move |state: NonNull<ASCredentialIdentityStoreState>| {
                let _ = sender.send(state.as_ref().isEnabled());
            },
        ));
        if !enabled
            .recv_timeout(TIMEOUT)
            .context("macOS did not report the AutoFill state")?
        {
            return Ok(false);
        }
        let list: Vec<Retained<ProtocolObject<dyn ASCredentialIdentity>>> = passkeys
            .iter()
            // macOS rejects an empty account name.
            .filter(|passkey| passkey.discoverable && !passkey.account.is_empty())
            .map(|passkey| {
                ProtocolObject::from_retained(
                    ASPasskeyCredentialIdentity::initWithRelyingPartyIdentifier_userName_credentialID_userHandle_recordIdentifier(
                        ASPasskeyCredentialIdentity::alloc(),
                        &NSString::from_str(&passkey.site),
                        &NSString::from_str(&passkey.account),
                        &NSData::with_bytes(&passkey.credential),
                        &NSData::with_bytes(&passkey.user),
                        Some(&NSString::from_str(&passkey.item)),
                    ),
                )
            })
            .collect();
        let (sender, replaced) = std_mpsc::channel();
        store.replaceCredentialIdentityEntries_completion(
            &NSArray::from_retained_slice(&list),
            Some(&block2::RcBlock::new(
                move |success: objc2::runtime::Bool, error: *mut NSError| {
                    let message = error
                        .as_ref()
                        .map(|error| error.localizedDescription().to_string());
                    let _ = sender.send((success.as_bool(), message));
                },
            )),
        );
        let (success, message) = replaced
            .recv_timeout(TIMEOUT)
            .context("macOS did not confirm the passkey list")?;
        ensure!(
            success,
            "macOS did not accept the passkey list: {}",
            message.unwrap_or_default()
        );
    }
    Ok(true)
}
