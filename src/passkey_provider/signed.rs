//! Checks that Windows signed a passkey request, and reads it.
use crate::passkey::{Operation, Question};
use anyhow::{Context, Result, ensure};
use ciborium::value::Value;
use std::{os::raw::c_void, ptr};
use windows::Win32::Security::Cryptography::{
    BCRYPT_PSS_PADDING_INFO, BCRYPT_PUBLIC_KEY_BLOB, BCRYPT_RSAPUBLIC_MAGIC,
    BCRYPT_SHA256_ALGORITHM, NCRYPT_FLAGS, NCRYPT_HANDLE, NCRYPT_KEY_HANDLE, NCRYPT_PAD_PSS_FLAG,
    NCRYPT_PROV_HANDLE, NCryptFreeObject, NCryptImportKey, NCryptOpenStorageProvider,
    NCryptVerifySignature,
};
use windows::core::{GUID, HRESULT, PCWSTR};

/// Also in installer/passkey-dev.xml.
pub const CLSID: GUID = GUID::from_u128(0xdb98b120_a4d9_4283_bfb9_5c32327d6234);

// From Microsoft's webauthnplugin.h. Windows also answers a program outside the package.
#[link(name = "webauthn", kind = "raw-dylib")]
unsafe extern "system" {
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
}

/// Accepts only a request that Windows signed; `hash` is the SHA-256 of its encoded form.
///
/// # Errors
/// Fails for any other signature and when Windows has no key for this provider.
pub fn verify_request(hash: &[u8; 32], signature: &[u8]) -> Result<()> {
    verify(WebAuthNPluginGetOperationSigningPublicKey, hash, signature)
}

/// Accepts only proof that Windows Hello confirmed the user for the request with this hash.
///
/// # Errors
/// As for [`verify_request`].
pub fn verify_user(hash: &[u8; 32], signature: &[u8]) -> Result<()> {
    verify(WebAuthNPluginGetUserVerificationPublicKey, hash, signature)
}

/// Reads a CTAP request; `None` when the website does not accept ES256 keys.
///
/// # Errors
/// Rejects an unreadable or incomplete request.
pub fn question(operation: Operation, encoded: &[u8]) -> Result<Option<Question>> {
    // A request may keep its CTAP command byte; a CBOR map never starts with one.
    // Only that byte is signed, so it must agree with the operation the caller names.
    let encoded = match encoded {
        [command @ (1 | 2), rest @ ..] => {
            ensure!(
                (*command == 1) == (operation == Operation::Create),
                "The request is for another operation"
            );
            rest
        }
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
        ensure!(!key.0.is_null(), "Invalid signing key");
        let blob = std::slice::from_raw_parts(key.0, length as usize);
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
            .context("Not signed by Windows")
    }
}
