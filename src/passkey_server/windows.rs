#![allow(non_snake_case, reason = "names from the Windows headers")]
use anyhow::{Context, Result, bail, ensure};
use base64::{Engine, engine::general_purpose::STANDARD};
use ciborium::value::Value;
use harbor_vault::{
    passkey::{AAGUID, Operation, Passkey, Question},
    passkey_provider::{Connection, Reply, Request},
};
use sha2::{Digest, Sha256};
use std::{
    fs::File,
    io::Write,
    os::raw::c_void,
    path::PathBuf,
    ptr,
    sync::{
        Arc, LazyLock, Mutex, OnceLock,
        atomic::{AtomicUsize, Ordering},
    },
    time::{Duration, Instant},
};
use tokio::{runtime::Runtime, sync::Notify};
use windows::{
    Win32::{
        Foundation::{
            CLASS_E_NOAGGREGATION, E_FAIL, E_INVALIDARG, E_POINTER, HWND, NTE_EXISTS,
            NTE_NOT_FOUND, NTE_NOT_SUPPORTED, NTE_USER_CANCELLED, S_OK,
        },
        Security::Cryptography::{
            BCRYPT_PSS_PADDING_INFO, BCRYPT_PUBLIC_KEY_BLOB, BCRYPT_RSAPUBLIC_MAGIC,
            BCRYPT_SHA256_ALGORITHM, NCRYPT_FLAGS, NCRYPT_HANDLE, NCRYPT_KEY_HANDLE,
            NCRYPT_PAD_PSS_FLAG, NCRYPT_PROV_HANDLE, NCryptFreeObject, NCryptImportKey,
            NCryptOpenStorageProvider, NCryptVerifySignature,
        },
        System::Com::{
            CLSCTX_LOCAL_SERVER, COINIT_MULTITHREADED, CoInitializeEx, CoInitializeSecurity,
            CoRegisterClassObject, CoSuspendClassObjects, CoTaskMemAlloc, EOAC_NONE, IClassFactory,
            IClassFactory_Impl, REGCLS_MULTIPLEUSE, RPC_C_AUTHN_LEVEL_DEFAULT,
            RPC_C_IMP_LEVEL_IDENTIFY,
        },
    },
    core::{BOOL, GUID, HRESULT, IUnknown, Interface, PCWSTR, Ref, implement, interface},
};

/// Also in installer/passkey-dev.xml.
const CLSID: GUID = GUID::from_u128(0xdb98b120_a4d9_4283_bfb9_5c32327d6234);
/// The domain this provider would use for its own passkeys; Windows requires one.
const RP_ID: &str = "dvgamerr.app";
const LOGO: &str = include_str!("../../assets/app/icon.svg");
const IDLE: Duration = Duration::from_secs(30);

// Layouts and functions from Microsoft's webauthnplugin.h and pluginauthenticator.h.
#[repr(C)]
struct AddOptions {
    name: *const u16,
    clsid: *const GUID,
    rp_id: *const u16,
    light_logo: *const u16,
    dark_logo: *const u16,
    info_length: u32,
    info: *const u8,
    rp_count: u32,
    rps: *const *const u16,
}
#[repr(C)]
struct UpdateDetails {
    name: *const u16,
    clsid: *const GUID,
    new_clsid: *const GUID,
    light_logo: *const u16,
    dark_logo: *const u16,
    info_length: u32,
    info: *const u8,
    rp_count: u32,
    rps: *const *const u16,
}
#[repr(C)]
pub struct OperationRequest {
    window: HWND,
    transaction: GUID,
    signature_length: u32,
    signature: *const u8,
    kind: u32,
    encoded_length: u32,
    encoded: *const u8,
}
#[repr(C)]
pub struct OperationResponse {
    encoded_length: u32,
    encoded: *mut u8,
}
#[repr(C)]
pub struct CancelRequest {
    transaction: GUID,
    signature_length: u32,
    signature: *const u8,
}
#[repr(C)]
struct VerificationRequest {
    window: HWND,
    transaction: *const GUID,
    account: *const u16,
    hint: *const u16,
}
#[repr(C)]
struct CredentialDetails {
    id_length: u32,
    id: *const u8,
    site: *const u16,
    site_name: *const u16,
    user_length: u32,
    user: *const u8,
    account: *const u16,
    display_name: *const u16,
}
#[link(name = "webauthn", kind = "raw-dylib")]
unsafe extern "system" {
    fn WebAuthNPluginAddAuthenticator(
        options: *const AddOptions,
        response: *mut *mut c_void,
    ) -> HRESULT;
    fn WebAuthNPluginFreeAddAuthenticatorResponse(response: *mut c_void);
    fn WebAuthNPluginUpdateAuthenticatorDetails(details: *const UpdateDetails) -> HRESULT;
    fn WebAuthNPluginRemoveAuthenticator(clsid: *const GUID) -> HRESULT;
    fn WebAuthNPluginGetAuthenticatorState(clsid: *const GUID, state: *mut i32) -> HRESULT;
    fn WebAuthNPluginGetOperationSigningPublicKey(
        clsid: *const GUID,
        length: *mut u32,
        key: *mut *mut u8,
    ) -> HRESULT;
    fn WebAuthNPluginGetUserVerificationPublicKey(
        clsid: *const GUID,
        length: *mut u32,
        key: *mut *mut u8,
    ) -> HRESULT;
    fn WebAuthNPluginFreePublicKeyResponse(key: *mut u8);
    fn WebAuthNPluginPerformUserVerification(
        request: *const VerificationRequest,
        length: *mut u32,
        signature: *mut *mut u8,
    ) -> HRESULT;
    fn WebAuthNPluginFreeUserVerificationResponse(signature: *mut u8);
    fn WebAuthNPluginAuthenticatorAddCredentials(
        clsid: *const GUID,
        count: u32,
        credentials: *const CredentialDetails,
    ) -> HRESULT;
    fn WebAuthNPluginAuthenticatorRemoveAllCredentials(clsid: *const GUID) -> HRESULT;
}

#[interface("d26bcf6f-b54c-43ff-9f06-d5bf148625f7")]
unsafe trait IPluginAuthenticator: windows::core::IUnknown {
    fn MakeCredential(
        &self,
        request: *const OperationRequest,
        response: *mut OperationResponse,
    ) -> HRESULT;
    fn GetAssertion(
        &self,
        request: *const OperationRequest,
        response: *mut OperationResponse,
    ) -> HRESULT;
    fn CancelOperation(&self, request: *const CancelRequest) -> HRESULT;
    fn GetLockStatus(&self, status: *mut i32) -> HRESULT;
}

pub fn main() -> Result<()> {
    let result = match std::env::args().nth(1).as_deref() {
        Some("serve") => serve(),
        Some("register") => register(),
        // SAFETY: the class ID outlives the call.
        Some("unregister") => unsafe { WebAuthNPluginRemoveAuthenticator(&CLSID) }
            .ok()
            .context("Windows did not remove the passkey provider"),
        Some("sync") => sync(),
        Some("state") => state(),
        _ => Err(anyhow::anyhow!(
            "Use serve, sync, register, unregister or state"
        )),
    };
    if let Err(error) = &result {
        log(&format!("{error:#}"));
    }
    result
}

/// This process has no console, so results go to a file. It never names a site or an account.
fn log(line: &str) {
    static FILE: LazyLock<Option<Mutex<File>>> = LazyLock::new(|| {
        let folder = PathBuf::from(std::env::var_os("LOCALAPPDATA")?).join("Harbor Vault");
        std::fs::create_dir_all(&folder).ok()?;
        let path = folder.join("passkey-provider.log");
        // Earlier runs stay readable until the file reaches this size.
        let keep = std::fs::metadata(&path).is_ok_and(|file| file.len() < 64 * 1024);
        File::options()
            .create(true)
            .write(true)
            .append(keep)
            .truncate(!keep)
            .open(path)
            .ok()
            .map(Mutex::new)
    });
    if let Some(file) = &*FILE {
        let _ = writeln!(
            file.lock().expect("Log poisoned"),
            "{} {line}",
            chrono::Local::now().format("%F %T%.3f")
        );
    }
}

fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain([0]).collect()
}

/// The CTAP authenticatorGetInfo answer that Windows keeps for this provider.
fn authenticator_info() -> Result<Vec<u8>> {
    let text = |value: &str| Value::Text(value.into());
    let number = |value: i64| Value::Integer(value.into());
    let info = Value::Map(vec![
        (
            number(1),
            Value::Array(vec![text("FIDO_2_0"), text("FIDO_2_1")]),
        ),
        (number(2), Value::Array(vec![])),
        (number(3), Value::Bytes(AAGUID.to_be_bytes().into())),
        (
            number(4),
            Value::Map(
                ["rk", "up", "uv"]
                    .map(|option| (text(option), Value::Bool(true)))
                    .into(),
            ),
        ),
        (
            number(9),
            Value::Array(vec![text("hybrid"), text("internal")]),
        ),
        (
            number(10),
            Value::Array(vec![Value::Map(vec![
                (text("alg"), number(-7)),
                (text("type"), text("public-key")),
            ])]),
        ),
    ]);
    let mut bytes = vec![];
    ciborium::into_writer(&info, &mut bytes)?;
    Ok(bytes)
}

fn register() -> Result<()> {
    let name = wide("Harbor Vault");
    let rp_id = wide(RP_ID);
    let logo = wide(&STANDARD.encode(LOGO));
    let info = authenticator_info()?;
    let info_length = u32::try_from(info.len())?;
    let options = AddOptions {
        name: name.as_ptr(),
        clsid: &CLSID,
        rp_id: rp_id.as_ptr(),
        light_logo: logo.as_ptr(),
        dark_logo: logo.as_ptr(),
        info_length,
        info: info.as_ptr(),
        rp_count: 0,
        rps: ptr::null(),
    };
    let mut response = ptr::null_mut();
    // SAFETY: every pointer in `options` stays valid for the call; the response is freed once.
    let result = unsafe { WebAuthNPluginAddAuthenticator(&options, &mut response) };
    if result == NTE_EXISTS {
        let details = UpdateDetails {
            name: name.as_ptr(),
            clsid: &CLSID,
            new_clsid: &CLSID,
            light_logo: logo.as_ptr(),
            dark_logo: logo.as_ptr(),
            info_length,
            info: info.as_ptr(),
            rp_count: 0,
            rps: ptr::null(),
        };
        // SAFETY: as above.
        unsafe { WebAuthNPluginUpdateAuthenticatorDetails(&details) }
            .ok()
            .context("Windows did not update the passkey provider")?;
    } else {
        result
            .ok()
            .context("Windows did not add the passkey provider")?;
        // SAFETY: a successful call returned this response.
        unsafe { WebAuthNPluginFreeAddAuthenticatorResponse(response) };
    }
    state()
}

fn state() -> Result<()> {
    let mut state = 0;
    // SAFETY: both pointers are valid for the call.
    unsafe { WebAuthNPluginGetAuthenticatorState(&CLSID, &mut state) }
        .ok()
        .context("Harbor Vault is not a passkey provider in Windows")?;
    log(if state == 1 {
        "Registered and turned on"
    } else {
        "Registered; turn it on in Settings > Accounts > Passkeys > Advanced options"
    });
    Ok(())
}

/// Replaces the passkeys that Windows offers with the list on standard input.
fn sync() -> Result<()> {
    let passkeys: Vec<Passkey> =
        serde_json::from_reader(std::io::stdin()).context("Unreadable passkey list")?;
    // SAFETY: the class ID outlives the call.
    let removed = unsafe { WebAuthNPluginAuthenticatorRemoveAllCredentials(&CLSID) };
    if passkeys.is_empty() {
        return if removed == NTE_NOT_FOUND {
            Ok(())
        } else {
            removed.ok().context("Windows kept the old passkey list")
        };
    }
    // Windows requires a name in every text field.
    let named = |text: &str, fallback: &str| wide(if text.is_empty() { fallback } else { text });
    let texts: Vec<_> = passkeys
        .iter()
        .map(|passkey| {
            let account = if passkey.account.is_empty() {
                &passkey.item_name
            } else {
                &passkey.account
            };
            [
                wide(&passkey.site),
                named(&passkey.site_name, &passkey.site),
                wide(account),
                named(&passkey.display_name, account),
            ]
        })
        .collect();
    let details = passkeys
        .iter()
        .zip(&texts)
        .map(|(passkey, [site, site_name, account, display_name])| {
            Ok(CredentialDetails {
                id_length: u32::try_from(passkey.credential.len())?,
                id: passkey.credential.as_ptr(),
                site: site.as_ptr(),
                site_name: site_name.as_ptr(),
                user_length: u32::try_from(passkey.user.len())?,
                user: passkey.user.as_ptr(),
                account: account.as_ptr(),
                display_name: display_name.as_ptr(),
            })
        })
        .collect::<Result<Vec<_>>>()?;
    // SAFETY: `passkeys` and `texts` own everything the details point to.
    unsafe {
        WebAuthNPluginAuthenticatorAddCredentials(
            &CLSID,
            u32::try_from(details.len())?,
            details.as_ptr(),
        )
    }
    .ok()
    .context("Windows did not accept the passkey list")?;
    log(&format!("Windows now offers {} passkeys", details.len()));
    Ok(())
}

/// COM objects and server locks held by Windows.
static HELD: AtomicUsize = AtomicUsize::new(0);
static LAST_USE: Mutex<Option<Instant>> = Mutex::new(None);
static RUNTIME: OnceLock<Runtime> = OnceLock::new();
struct Pending {
    transaction: GUID,
    hash: [u8; 32],
    cancel: Arc<Notify>,
}
/// Windows sends one operation at a time.
static PENDING: Mutex<Option<Pending>> = Mutex::new(None);

fn hold() {
    HELD.fetch_add(1, Ordering::SeqCst);
}
fn release() {
    *LAST_USE.lock().expect("Provider state poisoned") = Some(Instant::now());
    HELD.fetch_sub(1, Ordering::SeqCst);
}

fn serve() -> Result<()> {
    log("Started by Windows");
    RUNTIME
        .set(
            tokio::runtime::Builder::new_multi_thread()
                .worker_threads(1)
                .enable_all()
                .build()?,
        )
        .ok()
        .context("The provider already started")?;
    let factory: IClassFactory = Factory.into();
    // SAFETY: COM stays initialized until the process exits. Calls arrive on COM's own threads, so
    // a cancellation gets through while a request waits for the user.
    unsafe {
        CoInitializeEx(None, COINIT_MULTITHREADED)
            .ok()
            .context("Cannot start COM")?;
        // The caller is a Windows service, which the default access check may refuse. Operations
        // are accepted by their signature instead.
        CoInitializeSecurity(
            None,
            -1,
            None,
            None,
            RPC_C_AUTHN_LEVEL_DEFAULT,
            RPC_C_IMP_LEVEL_IDENTIFY,
            None,
            EOAC_NONE,
            None,
        )
        .context("Cannot set COM security")?;
        CoRegisterClassObject(&CLSID, &factory, CLSCTX_LOCAL_SERVER, REGCLS_MULTIPLEUSE)
            .context("Cannot register the COM class")?;
    }
    *LAST_USE.lock().expect("Provider state poisoned") = Some(Instant::now());
    loop {
        std::thread::sleep(Duration::from_secs(5));
        let idle = || {
            HELD.load(Ordering::SeqCst) == 0
                && LAST_USE
                    .lock()
                    .expect("Provider state poisoned")
                    .is_none_or(|last| last.elapsed() > IDLE)
        };
        if idle() {
            // SAFETY: COM is initialized. New activations now start another process.
            unsafe { CoSuspendClassObjects() }?;
            if HELD.load(Ordering::SeqCst) == 0 {
                log("Idle, exiting");
                return Ok(());
            }
            bail!("Windows connected while the provider was exiting");
        }
    }
}

#[implement(IClassFactory)]
struct Factory;
impl IClassFactory_Impl for Factory_Impl {
    fn CreateInstance(
        &self,
        outer: Ref<IUnknown>,
        iid: *const GUID,
        object: *mut *mut c_void,
    ) -> windows::core::Result<()> {
        if outer.is_some() {
            return Err(CLASS_E_NOAGGREGATION.into());
        }
        hold();
        let provider: IPluginAuthenticator = Provider.into();
        // SAFETY: COM supplies both pointers.
        unsafe { provider.query(iid, object).ok() }
    }
    fn LockServer(&self, lock: BOOL) -> windows::core::Result<()> {
        if lock.as_bool() {
            hold()
        } else {
            release()
        }
        Ok(())
    }
}

#[implement(IPluginAuthenticator)]
struct Provider;
impl Drop for Provider {
    fn drop(&mut self) {
        release();
    }
}
impl IPluginAuthenticator_Impl for Provider_Impl {
    unsafe fn MakeCredential(
        &self,
        request: *const OperationRequest,
        response: *mut OperationResponse,
    ) -> HRESULT {
        // SAFETY: forwarded from COM.
        unsafe { operate(Operation::Create, request, response) }
    }
    unsafe fn GetAssertion(
        &self,
        request: *const OperationRequest,
        response: *mut OperationResponse,
    ) -> HRESULT {
        // SAFETY: forwarded from COM.
        unsafe { operate(Operation::SignIn, request, response) }
    }
    unsafe fn CancelOperation(&self, request: *const CancelRequest) -> HRESULT {
        // SAFETY: COM supplies a request that is valid for this call.
        let Some(request) = (unsafe { request.as_ref() }) else {
            return E_POINTER;
        };
        let pending = PENDING.lock().expect("Provider state poisoned");
        let Some(pending) = pending
            .as_ref()
            .filter(|pending| pending.transaction == request.transaction)
        else {
            return E_FAIL;
        };
        // SAFETY: as above.
        let signature = unsafe { bytes(request.signature, request.signature_length) };
        if let Err(error) = verify(
            WebAuthNPluginGetOperationSigningPublicKey,
            &pending.hash,
            signature,
        ) {
            log(&format!("Cancellation refused: {error:#}"));
            return E_INVALIDARG;
        }
        log("Cancelled by Windows");
        pending.cancel.notify_one();
        S_OK
    }
    unsafe fn GetLockStatus(&self, status: *mut i32) -> HRESULT {
        if status.is_null() {
            return E_POINTER;
        }
        let unlocked = runtime().block_on(async {
            let ask = async {
                match Connection::open().await? {
                    Some(mut application) => application.ask(&Request::Unlocked).await,
                    None => Ok(Reply::Unlocked(false)),
                }
            };
            tokio::time::timeout(Duration::from_secs(3), ask).await
        });
        // An application that is not running, or does not answer, counts as locked.
        let unlocked = matches!(unlocked, Ok(Ok(Reply::Unlocked(true))));
        // SAFETY: COM supplies writable storage.
        unsafe { status.write(unlocked.into()) };
        S_OK
    }
}

fn runtime() -> &'static Runtime {
    RUNTIME.get().expect("The provider sets this at startup")
}

/// # Safety
/// `data` must be null or point to `length` readable bytes.
unsafe fn bytes<'a>(data: *const u8, length: u32) -> &'a [u8] {
    if data.is_null() {
        &[]
    } else {
        // SAFETY: guaranteed by the caller.
        unsafe { std::slice::from_raw_parts(data, length as usize) }
    }
}

/// # Safety
/// The pointers must be null or come from a COM call that is still running.
unsafe fn operate(
    operation: Operation,
    request: *const OperationRequest,
    response: *mut OperationResponse,
) -> HRESULT {
    // SAFETY: guaranteed by the caller.
    let (Some(request), Some(response)) = (unsafe { (request.as_ref(), response.as_mut()) }) else {
        return E_POINTER;
    };
    response.encoded_length = 0;
    response.encoded = ptr::null_mut();
    // SAFETY: guaranteed by the caller.
    let (encoded, signature) = unsafe {
        (
            bytes(request.encoded, request.encoded_length),
            bytes(request.signature, request.signature_length),
        )
    };
    let hash: [u8; 32] = Sha256::digest(encoded).into();
    let question = match verify(WebAuthNPluginGetOperationSigningPublicKey, &hash, signature)
        .and_then(|()| question(operation, encoded))
    {
        Ok(Some(question)) => question,
        Ok(None) => {
            log("The website accepts no key type that Harbor Vault can create");
            return NTE_NOT_SUPPORTED;
        }
        Err(error) => {
            log(&format!("{operation:?} refused: {error:#}"));
            return E_INVALIDARG;
        }
    };
    let cancel = Arc::new(Notify::new());
    {
        let mut pending = PENDING.lock().expect("Provider state poisoned");
        if pending.is_some() {
            log("Refused a second request");
            return E_FAIL;
        }
        *pending = Some(Pending {
            transaction: request.transaction,
            hash,
            cancel: cancel.clone(),
        });
    }
    log(&format!("{operation:?} asked by Windows"));
    let answer = answer(question, &request.transaction, &hash, &cancel);
    *PENDING.lock().expect("Provider state poisoned") = None;
    let (line, code) = match answer {
        Ok(Reply::Done(answer)) => {
            // SAFETY: the buffer has room for the answer, and COM frees it after sending it on.
            unsafe {
                let buffer = CoTaskMemAlloc(answer.len()).cast::<u8>();
                if buffer.is_null() {
                    return E_FAIL;
                }
                ptr::copy_nonoverlapping(answer.as_ptr(), buffer, answer.len());
                response.encoded = buffer;
                response.encoded_length = answer.len() as u32;
            }
            ("Answered", S_OK)
        }
        Ok(Reply::NotFound) => ("No matching passkey", NTE_NOT_FOUND),
        Ok(Reply::Excluded) => (
            "The vault already holds a passkey for this account",
            NTE_EXISTS,
        ),
        Ok(Reply::Failed) => ("Harbor Vault could not complete the request", E_FAIL),
        Ok(_) => ("Not approved", NTE_USER_CANCELLED),
        Err(error) => {
            log(&format!("{error:#}"));
            return E_FAIL;
        }
    };
    log(line);
    code
}

/// Has the user approve in Harbor Vault, then confirms them with Windows Hello.
fn answer(
    question: Question,
    transaction: &GUID,
    hash: &[u8; 32],
    cancel: &Notify,
) -> Result<Reply> {
    let request = Request::Ask(question);
    let asked = runtime().block_on(async {
        tokio::select! {
            biased;
            () = cancel.notified() => None,
            asked = ask_application(&request) => Some(asked),
        }
    });
    let Some(asked) = asked else {
        return Ok(Reply::Declined);
    };
    let (mut application, reply) = asked?;
    let Reply::Verify { window, account } = reply else {
        return Ok(reply);
    };
    log("Approved; asking Windows Hello");
    if !confirm_user(window, &account, transaction, hash)? {
        return Ok(Reply::Declined);
    }
    runtime().block_on(async {
        tokio::select! {
            biased;
            () = cancel.notified() => Ok(Reply::Declined),
            reply = application.ask(&Request::Verified) => reply,
        }
    })
}

/// Shows Windows Hello; false when the user dismissed it.
fn confirm_user(window: usize, account: &str, transaction: &GUID, hash: &[u8; 32]) -> Result<bool> {
    let account = wide(account);
    let hint = wide("Confirm that you want to use a passkey in Harbor Vault");
    let request = VerificationRequest {
        window: HWND(window as *mut c_void),
        transaction,
        account: account.as_ptr(),
        hint: hint.as_ptr(),
    };
    let mut length = 0;
    let mut data = ptr::null_mut();
    // SAFETY: everything in `request` outlives the call.
    let result = unsafe { WebAuthNPluginPerformUserVerification(&request, &mut length, &mut data) };
    if result == NTE_USER_CANCELLED {
        return Ok(false);
    }
    result.ok().context("Windows Hello is unavailable")?;
    // SAFETY: a successful call returned `length` bytes, which are freed once after copying.
    let signature = unsafe {
        let signature = bytes(data, length).to_vec();
        WebAuthNPluginFreeUserVerificationResponse(data);
        signature
    };
    verify(WebAuthNPluginGetUserVerificationPublicKey, hash, &signature)
        .context("Cannot confirm the Windows Hello result")?;
    Ok(true)
}

/// Opens Harbor Vault when it is not running, then waits for the user's answer.
async fn ask_application(question: &Request) -> Result<(Connection, Reply)> {
    harbor_vault::tray::allow_foreground();
    let mut application = Connection::open().await?;
    if application.is_none() {
        log("Opening Harbor Vault");
        let program = std::env::current_exe()?.with_file_name("harbor-vault.exe");
        std::process::Command::new(program)
            .spawn()
            .context("Cannot open Harbor Vault")?;
        for _ in 0..100 {
            tokio::time::sleep(Duration::from_millis(200)).await;
            application = Connection::open().await?;
            if application.is_some() {
                break;
            }
        }
    }
    let mut application = application.context("Harbor Vault did not start in time")?;
    let reply = application.ask(question).await?;
    Ok((application, reply))
}

/// Reads a CTAP request; `None` when the website does not accept ES256 keys.
fn question(operation: Operation, encoded: &[u8]) -> Result<Option<Question>> {
    // A request may keep its CTAP command byte; a CBOR map never starts with one.
    let encoded = match encoded {
        [1 | 2, rest @ ..] => rest,
        _ => encoded,
    };
    let request: Value =
        ciborium::from_reader(encoded).map_err(|_| anyhow::anyhow!("Unreadable request"))?;
    fn entry<'a>(map: &'a Value, name: &Value) -> Option<&'a Value> {
        map.as_map()?
            .iter()
            .find(|(key, _)| key == name)
            .map(|(_, value)| value)
    }
    let field = |number: i64| entry(&request, &Value::Integer(number.into()));
    let named = |map: &Value, name: &str| entry(map, &Value::Text(name.into())).cloned();
    let text = |map: Option<&Value>, name: &str| {
        named(map?, name)?
            .into_text()
            .ok()
            .filter(|text| !text.is_empty())
    };
    let user = field(3);
    let (site, hash, credentials) = match operation {
        Operation::Create => {
            let accepted = field(4)
                .and_then(Value::as_array)
                .context("The request names no key types")?;
            let es256 = Some(Value::Integer((-7).into()));
            if !accepted.iter().any(|kind| named(kind, "alg") == es256) {
                return Ok(None);
            }
            (text(field(2), "id"), field(1), field(5))
        }
        Operation::SignIn => (
            field(1).and_then(Value::as_text).map(str::to_owned),
            field(2),
            field(3),
        ),
    };
    let site = site.context("The request names no website")?;
    ensure!(site.len() <= 253, "The website name is too long");
    let credentials = credentials
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .map(|credential| {
            named(credential, "id")
                .and_then(|id| id.into_bytes().ok())
                .context("The request names an unreadable passkey")
        })
        .collect::<Result<_>>()?;
    let mut question = Question {
        operation,
        site,
        site_name: String::new(),
        user: vec![],
        account: String::new(),
        display_name: String::new(),
        client_hash: hash
            .and_then(Value::as_bytes)
            .and_then(|hash| hash.as_slice().try_into().ok())
            .context("The request has no client data hash")?,
        credentials,
    };
    if operation == Operation::Create {
        question.site_name = text(field(2), "name").unwrap_or_default();
        question.display_name = text(user, "displayName").unwrap_or_default();
        question.account = text(user, "name").unwrap_or_else(|| question.display_name.clone());
        question.user = user
            .and_then(|user| named(user, "id"))
            .and_then(|id| id.into_bytes().ok())
            .context("The request names no user")?;
    }
    Ok(Some(question))
}

/// Finds a public key that Windows created for this provider.
type FindKey = unsafe extern "system" fn(*const GUID, *mut u32, *mut *mut u8) -> HRESULT;

/// Accepts only a signature by that key.
fn verify(find: FindKey, hash: &[u8; 32], signature: &[u8]) -> Result<()> {
    struct Key(*mut u8);
    impl Drop for Key {
        fn drop(&mut self) {
            // SAFETY: Windows allocated this key for us.
            unsafe { WebAuthNPluginFreePublicKeyResponse(self.0) }
        }
    }
    struct Handle(NCRYPT_HANDLE);
    impl Drop for Handle {
        fn drop(&mut self) {
            // SAFETY: the handle was opened below and is freed once.
            let _ = unsafe { NCryptFreeObject(self.0) };
        }
    }
    let mut length = 0;
    let mut key = ptr::null_mut();
    // SAFETY: the output pointers are writable; the results are used only after success.
    unsafe {
        find(&CLSID, &mut length, &mut key)
            .ok()
            .context("No signing key from Windows")?;
        let key = Key(key);
        let blob = bytes(key.0, length);
        let magic = blob.first_chunk().context("Invalid signing key")?;
        let rsa = u32::from_le_bytes(*magic) == BCRYPT_RSAPUBLIC_MAGIC.0;
        let mut provider = NCRYPT_PROV_HANDLE::default();
        NCryptOpenStorageProvider(&mut provider, PCWSTR::null(), 0)?;
        let _provider = Handle(NCRYPT_HANDLE(provider.0));
        let mut handle = NCRYPT_KEY_HANDLE::default();
        NCryptImportKey(
            provider,
            None,
            BCRYPT_PUBLIC_KEY_BLOB,
            None,
            &mut handle,
            blob,
            NCRYPT_FLAGS(0),
        )?;
        let _handle = Handle(NCRYPT_HANDLE(handle.0));
        let padding = BCRYPT_PSS_PADDING_INFO {
            pszAlgId: BCRYPT_SHA256_ALGORITHM,
            cbSalt: 32,
        };
        let (padding, flags) = if rsa {
            (
                Some(ptr::from_ref(&padding).cast::<c_void>()),
                NCRYPT_PAD_PSS_FLAG,
            )
        } else {
            (None, NCRYPT_FLAGS(0))
        };
        NCryptVerifySignature(handle, padding, hash, signature, flags)
            .context("The request is not signed by Windows")
    }
}
