//! Subject/account/device-bound Windows protection of the source TDE device key and choice.
use crate::{
    device_seal,
    password_prelogin::property,
    server::{self, Endpoints, SavedAccount},
    vault_transfer::Json,
};
use anyhow::{Context, Result, ensure};
use base64::{Engine, engine::general_purpose::STANDARD};
use bitwarden_crypto::{
    BitwardenLegacyKeyBytes, DeviceKey, EncString, SymmetricCryptoKey, TrustDeviceResponse,
    UnsignedSharedKey,
};
use reqwest::blocking::Client;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{
    fs,
    io::Read,
    path::{Path, PathBuf},
};
use zeroize::Zeroizing;

const MAX_FILE: usize = 96 * 1024;
/// The source decryption-options choice, distinct from remembered two-step verification.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Choice {
    #[default]
    ThisDevice,
    NotThisDevice,
}
#[derive(Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
struct Binding {
    account: SavedAccount,
    subject: String,
    device: String,
}
#[derive(Serialize, Deserialize, Default)]
#[serde(deny_unknown_fields)]
struct Secret {
    choice: Option<Choice>,
    key: Option<Zeroizing<String>>,
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Envelope {
    version: u32,
    binding: Binding,
    sealed: String,
}
pub(crate) struct Store {
    binding: Binding,
    path: PathBuf,
    secret: Secret,
}
impl Store {
    pub(crate) fn load(
        base: &Path,
        endpoints: &Endpoints,
        email: &str,
        subject: &str,
        device: &str,
    ) -> Result<Self> {
        server::validate_identifier(subject)?;
        server::validate_identifier(device)?;
        let account = SavedAccount::from_endpoints(endpoints, email)?;
        let binding = Binding {
            account,
            subject: subject.into(),
            device: device.into(),
        };
        let scope = serde_json::to_vec(&binding)?;
        let name = Sha256::digest(scope)
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect::<String>();
        let path = base
            .with_extension("trusted-devices")
            .join(format!("{name}.json"));
        let mut store = Self {
            binding,
            path,
            secret: Secret::default(),
        };
        let file = match fs::File::open(&store.path) {
            Ok(file) => file,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(store),
            Err(error) => return Err(error).context("Cannot read trusted-device proof"),
        };
        let mut bytes = Vec::new();
        file.take(MAX_FILE as u64 + 1).read_to_end(&mut bytes)?;
        // A damaged proof can never open again; without it the account asks for approval.
        match store.read_secret(&bytes) {
            Ok(secret) => store.secret = secret,
            Err(error) => eprintln!("Ignoring an unusable trusted-device proof: {error:#}"),
        }
        Ok(store)
    }
    fn read_secret(&self, bytes: &[u8]) -> Result<Secret> {
        ensure!(
            bytes.len() <= MAX_FILE,
            "Trusted-device proof exceeds its size limit"
        );
        let envelope: Envelope =
            serde_json::from_slice(bytes).context("Invalid trusted-device proof")?;
        ensure!(
            envelope.version == 1 && envelope.binding == self.binding,
            "Trusted-device identity does not match"
        );
        let sealed = STANDARD
            .decode(envelope.sealed)
            .context("Invalid trusted-device encoding")?;
        let plaintext = device_seal::open(&sealed, &self.entropy()?)?;
        ensure!(
            plaintext.len() <= 16 * 1024,
            "Trusted-device secret exceeds its size limit"
        );
        let secret: Secret = serde_json::from_slice(&plaintext)
            .context("Invalid protected trusted-device secret")?;
        if let Some(key) = &secret.key {
            validate_key(key)?;
        }
        Ok(secret)
    }
    fn entropy(&self) -> Result<Vec<u8>> {
        let mut value = b"harbor-vault-trusted-device-v1\0".to_vec();
        value.extend(serde_json::to_vec(&self.binding)?);
        Ok(value)
    }
    fn save(&self) -> Result<()> {
        let plaintext = Zeroizing::new(serde_json::to_vec(&self.secret)?);
        let sealed = device_seal::seal(&plaintext, &self.entropy()?)?;
        let bytes = serde_json::to_vec(&Envelope {
            version: 1,
            binding: Binding {
                account: self.binding.account.clone(),
                subject: self.binding.subject.clone(),
                device: self.binding.device.clone(),
            },
            sealed: STANDARD.encode(sealed.as_slice()),
        })?;
        ensure!(
            bytes.len() <= MAX_FILE,
            "Trusted-device proof exceeds its size limit"
        );
        fs::create_dir_all(
            self.path
                .parent()
                .context("Invalid trusted-device directory")?,
        )?;
        let pending = self.path.with_extension("pending");
        crate::atomic_file::replace(&pending, &self.path, &bytes)
            .context("Cannot replace trusted-device proof; previous data retained")
    }
    pub(crate) fn choice(&self) -> Choice {
        self.secret.choice.unwrap_or_default()
    }
    pub(crate) fn set_choice(&mut self, choice: Choice) -> Result<()> {
        let previous = self.secret.choice;
        self.secret.choice = Some(choice);
        if let Err(error) = self.save() {
            self.secret.choice = previous;
            return Err(error);
        }
        Ok(())
    }
    pub(crate) fn has_key(&self) -> bool {
        self.secret.key.is_some()
    }
    pub(crate) fn decrypt(&self, option: &Value) -> Result<Option<Zeroizing<Vec<u8>>>> {
        let Some(key) = &self.secret.key else {
            return Ok(None);
        };
        decrypt_option(key, option).map(Some)
    }
    pub(crate) fn forget_key(&mut self) -> Result<()> {
        let previous = self.secret.key.take();
        if let Err(error) = self.save() {
            self.secret.key = previous;
            return Err(error);
        }
        Ok(())
    }
    pub(crate) fn accept(&mut self, key: &str) -> Result<()> {
        validate_key(key)?;
        let previous = std::mem::replace(
            &mut self.secret,
            Secret {
                choice: None,
                key: Some(Zeroizing::new(key.into())),
            },
        );
        if let Err(error) = self.save() {
            self.secret = previous;
            return Err(error);
        }
        Ok(())
    }
}
/// Unwraps the account key with a device or passkey key, through the private key it protects.
pub(crate) fn decrypt_option(key: &str, option: &Value) -> Result<Zeroizing<Vec<u8>>> {
    let wrapped_private = property(option, "EncryptedPrivateKey")
        .as_str()
        .context("Missing trusted device private key")?;
    let wrapped_user = property(option, "EncryptedUserKey")
        .as_str()
        .context("Missing trusted device user key")?;
    ensure!(
        wrapped_private.len() <= 32 * 1024 && wrapped_user.len() <= 8192,
        "Trusted-device wrapping exceeds its size limit"
    );
    let private =
        EncString::parse_strict(wrapped_private).context("Invalid trusted-device private key")?;
    let user: UnsignedSharedKey = wrapped_user
        .parse()
        .context("Invalid trusted-device user key")?;
    let device = DeviceKey::try_from(key.to_string())
        .map_err(|_| anyhow::anyhow!("Invalid protected device key"))?;
    let key = device
        .decrypt_user_key(private, user)
        .map_err(|_| anyhow::anyhow!("Trusted-device proof no longer decrypts this account"))?;
    Ok(Zeroizing::new(key.to_encoded().as_ref().to_vec()))
}
fn validate_key(key: &str) -> Result<()> {
    ensure!(key.len() <= 128, "Invalid protected device key");
    let bytes = Zeroizing::new(
        STANDARD
            .decode(key)
            .context("Invalid device-key encoding")?,
    );
    ensure!(bytes.len() == 64, "Invalid device-key length");
    DeviceKey::try_from(key.to_owned())
        .map_err(|_| anyhow::anyhow!("Invalid protected device key"))?;
    Ok(())
}
pub(crate) struct Enrollment {
    key: Zeroizing<String>,
    body: Json,
    posted: bool,
}
impl Enrollment {
    pub(crate) fn new(key: &[u8]) -> Result<Self> {
        let key = SymmetricCryptoKey::try_from(&BitwardenLegacyKeyBytes::from(key))?;
        let TrustDeviceResponse {
            device_key,
            protected_user_key,
            protected_device_private_key,
            protected_device_public_key,
        } = DeviceKey::trust_device(&key)?;
        let device_key = Zeroizing::new(device_key.into_bytes());
        Ok(Self {
            key: Zeroizing::new(STANDARD.encode(device_key.as_slice())),
            body: Json(
                json!({"encryptedUserKey":protected_user_key.to_string(),"encryptedPublicKey":protected_device_public_key.to_string(),"encryptedPrivateKey":protected_device_private_key.to_string()}),
            ),
            posted: false,
        })
    }
    pub(crate) fn finish(
        &mut self,
        store: &mut Store,
        client: &Client,
        endpoints: &Endpoints,
        bearer: &str,
        control: &crate::login_challenge::LoginControl,
        commit: &crate::vault_transfer::TransferControl,
    ) -> Result<()> {
        control.check()?;
        if !commit.is_committed() {
            commit.begin_commit()?;
        }
        if !self.posted {
            let response = client
                .put(format!(
                    "{}/devices/{}/keys",
                    endpoints.api, store.binding.device
                ))
                .bearer_auth(bearer)
                .json(&self.body.0)
                .send()
                .context("Cannot establish device trust")?;
            if matches!(
                response.status(),
                reqwest::StatusCode::UNAUTHORIZED | reqwest::StatusCode::FORBIDDEN
            ) {
                return Err(crate::sso::SessionExpired.into());
            }
            let reply = Json(server::response(response)?);
            for (name, expected) in [
                ("Identifier", store.binding.device.as_str()),
                ("UserId", store.binding.subject.as_str()),
            ] {
                if !property(&reply.0, name).is_null() {
                    ensure!(
                        property(&reply.0, name).as_str() == Some(expected),
                        "Trusted-device response belongs to another identity"
                    );
                }
            }
            let trusted = property(&reply.0, "IsTrusted");
            ensure!(
                trusted.is_null() || trusted.as_bool() == Some(true),
                "Server did not confirm device trust"
            );
            for (field, body_field) in [
                ("EncryptedUserKey", "encryptedUserKey"),
                ("EncryptedPublicKey", "encryptedPublicKey"),
            ] {
                let echoed = property(&reply.0, field);
                ensure!(
                    echoed.is_null() || echoed == &self.body.0[body_field],
                    "Server changed the trusted-device wrapping"
                );
            }
            self.posted = true;
        }
        store.accept(&self.key).context(
            "Server accepted device trust, but this computer could not protect its device key",
        )?;
        Ok(())
    }
}
