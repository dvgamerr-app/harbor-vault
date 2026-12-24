//! Creates and signs with website passkeys, and answers in the CTAP form that Windows expects.
use crate::vault::{Item, Kind};
use anyhow::{Context, Result, ensure};
use base64::{
    Engine,
    engine::general_purpose::{STANDARD, URL_SAFE_NO_PAD},
};
use ciborium::value::Value;
use p256::{
    ecdsa::{
        Signature, SigningKey,
        signature::{Signer, Verifier},
    },
    pkcs8::{DecodePrivateKey, EncodePrivateKey},
};
use rand::{RngCore, rngs::OsRng};
use serde::{Deserialize, Serialize};
use serde_json::json;
use sha2::{Digest, Sha256};
use zeroize::Zeroizing;

/// Names the authenticator model in new passkeys.
pub const AAGUID: u128 = 0x0669bfdf_ba44_4737_af33_e7d184b6a308;

const PRESENT: u8 = 0x01;
const VERIFIED: u8 = 0x04;
/// The key can be copied to other devices. A website expects this to stay the same for a passkey.
const BACKUP_ELIGIBLE: u8 = 0x08;
const BACKED_UP: u8 = 0x10;
const ATTESTED: u8 = 0x40;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Operation {
    Create,
    SignIn,
}

/// One request by a website. The account fields are filled only for a new passkey.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Question {
    pub operation: Operation,
    /// The website, as its relying party ID.
    pub site: String,
    pub site_name: String,
    pub user: Vec<u8>,
    pub account: String,
    pub display_name: String,
    pub client_hash: [u8; 32],
    /// The passkeys to choose from when signing in, or the ones that block a new passkey.
    pub credentials: Vec<Vec<u8>>,
}

/// A stored passkey without its private key.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Passkey {
    /// The vault item that holds it.
    pub item: String,
    pub item_name: String,
    pub credential: Vec<u8>,
    pub site: String,
    pub site_name: String,
    pub user: Vec<u8>,
    pub account: String,
    pub display_name: String,
    /// The website may ask for it without naming it first.
    pub discoverable: bool,
}
impl Passkey {
    pub fn answers(&self, question: &Question) -> bool {
        self.site == question.site
            && if question.credentials.is_empty() {
                self.discoverable
            } else {
                question.credentials.contains(&self.credential)
            }
    }

    /// Reads the metadata of a Bitwarden login passkey; `text` returns one decrypted field.
    pub(crate) fn from_login(item: &Item, text: impl Fn(&str) -> Result<String>) -> Result<Self> {
        Ok(Self {
            item: item.id.clone(),
            item_name: item.name.clone(),
            credential: credential_bytes(&text("credentialId")?)?,
            site: text("rpId")?,
            site_name: text("rpName")?,
            user: decode(&text("userHandle")?)?.to_vec(),
            account: text("userName")?,
            display_name: text("userDisplayName")?,
            discoverable: text("discoverable")?.eq_ignore_ascii_case("true"),
        })
    }

    pub(crate) fn from_local(item: &Item) -> Result<Self> {
        Ok(Self {
            item: item.id.clone(),
            item_name: item.name.clone(),
            credential: STANDARD.decode(&item.credential_id)?,
            site: item.uri.clone(),
            site_name: item.uri.clone(),
            user: STANDARD.decode(&item.user_handle)?,
            account: item.username.clone(),
            display_name: item.username.clone(),
            discoverable: true,
        })
    }
}

/// Bitwarden stores binary passkey fields as URL-safe Base64; older clients used the standard one.
fn decode(text: &str) -> Result<Zeroizing<Vec<u8>>> {
    let text = Zeroizing::new(
        text.trim_end_matches('=')
            .replace('+', "-")
            .replace('/', "_"),
    );
    Ok(Zeroizing::new(
        URL_SAFE_NO_PAD
            .decode(text.as_bytes())
            .context("Invalid passkey field")?,
    ))
}

/// A credential ID is a UUID, or Base64 after `b64.`.
fn credential_bytes(text: &str) -> Result<Vec<u8>> {
    if let Some(text) = text.strip_prefix("b64.") {
        return Ok(decode(text)?.to_vec());
    }
    let digits = text.replace('-', "");
    ensure!(digits.len() == 32, "Invalid passkey identifier");
    Ok(u128::from_str_radix(&digits, 16)
        .context("Invalid passkey identifier")?
        .to_be_bytes()
        .to_vec())
}

fn validate(question: &Question) -> Result<()> {
    let site = &question.site;
    ensure!(
        !site.is_empty()
            && site.len() <= 253
            && !site.contains(['/', ':', ' ', '\\'])
            && site.is_ascii(),
        "A relying party must be a domain name"
    );
    ensure!(
        (1..=64).contains(&question.user.len()),
        "User handle must contain 1 to 64 bytes"
    );
    Ok(())
}

fn authenticator_data(site: &str, flags: u8, counter: u32, backed_up: bool) -> Vec<u8> {
    let mut data = Sha256::digest(site.as_bytes()).to_vec();
    let backup = if backed_up { BACKED_UP } else { 0 };
    data.push(PRESENT | VERIFIED | BACKUP_ELIGIBLE | backup | flags);
    data.extend_from_slice(&counter.to_be_bytes());
    data
}

fn number(value: i64) -> Value {
    Value::Integer(value.into())
}
fn text(value: &str) -> Value {
    Value::Text(value.into())
}
fn encode(value: &Value) -> Result<Vec<u8>> {
    let mut bytes = vec![];
    ciborium::into_writer(value, &mut bytes)?;
    Ok(bytes)
}

/// The authenticatorMakeCredential answer for a new key.
fn registration(site: &str, id: &[u8], key: &SigningKey, backed_up: bool) -> Result<Vec<u8>> {
    let point = key.verifying_key().to_encoded_point(false);
    let public = Value::Map(vec![
        (number(1), number(2)),
        (number(3), number(-7)),
        (number(-1), number(1)),
        (
            number(-2),
            Value::Bytes(point.x().context("Missing P-256 x coordinate")?.to_vec()),
        ),
        (
            number(-3),
            Value::Bytes(point.y().context("Missing P-256 y coordinate")?.to_vec()),
        ),
    ]);
    let mut data = authenticator_data(site, ATTESTED, 0, backed_up);
    data.extend_from_slice(&AAGUID.to_be_bytes());
    data.extend_from_slice(&u16::try_from(id.len())?.to_be_bytes());
    data.extend_from_slice(id);
    ciborium::into_writer(&public, &mut data)?;
    encode(&Value::Map(vec![
        (number(1), text("none")),
        (number(2), Value::Bytes(data)),
        (number(3), Value::Map(vec![])),
    ]))
}

/// The authenticatorGetAssertion answer.
fn assertion(
    question: &Question,
    passkey: &Passkey,
    key: &SigningKey,
    counter: u32,
    backed_up: bool,
) -> Result<Vec<u8>> {
    ensure!(
        passkey.answers(question),
        "Credential is not available for this relying party"
    );
    let data = authenticator_data(&question.site, 0, counter, backed_up);
    let mut message = data.clone();
    message.extend_from_slice(&question.client_hash);
    let signature: Signature = key.sign(&message);
    key.verifying_key().verify(&message, &signature)?;
    let mut answer = vec![
        (
            number(1),
            Value::Map(vec![
                (text("id"), Value::Bytes(passkey.credential.clone())),
                (text("type"), text("public-key")),
            ]),
        ),
        (number(2), Value::Bytes(data)),
        (
            number(3),
            Value::Bytes(signature.to_der().as_bytes().to_vec()),
        ),
    ];
    if !passkey.user.is_empty() {
        answer.push((
            number(4),
            Value::Map(vec![(text("id"), Value::Bytes(passkey.user.clone()))]),
        ));
    }
    encode(&Value::Map(answer))
}

/// The parts of a [`create`] or [`sign`] answer, for a system that takes them apart.
#[derive(Debug)]
pub struct WebAnswer {
    pub credential: Vec<u8>,
    /// The WebAuthn attestation object of a new passkey.
    pub attestation: Option<Vec<u8>>,
    pub data: Vec<u8>,
    pub signature: Option<Vec<u8>>,
    pub user: Vec<u8>,
}

/// Takes the CTAP form apart that Windows expects.
///
/// # Errors
/// Rejects anything but an answer of this module.
pub fn web_answer(ctap: &[u8]) -> Result<WebAnswer> {
    const ID_LENGTH: usize = 32 + 1 + 4 + 16;
    let Value::Map(rows) = ciborium::from_reader(ctap)? else {
        anyhow::bail!("Invalid passkey answer");
    };
    let part = |key: i64| {
        rows.iter()
            .find(|(name, _)| *name == number(key))
            .map(|(_, value)| value)
    };
    let id = |value: Option<&Value>| {
        value?
            .as_map()?
            .iter()
            .find(|(name, _)| *name == text("id"))?
            .1
            .as_bytes()
            .cloned()
    };
    let bytes = |key| part(key).and_then(Value::as_bytes).cloned();
    let data = bytes(2).context("The passkey answer has no authenticator data")?;
    if part(1).is_some_and(Value::is_map) {
        return Ok(WebAnswer {
            credential: id(part(1)).context("The passkey answer names no passkey")?,
            attestation: None,
            data,
            signature: bytes(3),
            user: id(part(4)).unwrap_or_default(),
        });
    }
    let credential = data
        .get(ID_LENGTH..ID_LENGTH + 2)
        .map(|length| usize::from(u16::from_be_bytes([length[0], length[1]])))
        .and_then(|length| data.get(ID_LENGTH + 2..ID_LENGTH + 2 + length))
        .context("The passkey answer names no passkey")?
        .to_vec();
    Ok(WebAnswer {
        credential,
        attestation: Some(encode(&Value::Map(vec![
            (text("fmt"), text("none")),
            (text("attStmt"), Value::Map(vec![])),
            (text("authData"), Value::Bytes(data.clone())),
        ]))?),
        data,
        signature: None,
        user: vec![],
    })
}

/// A counter that was never used stays at zero, which tells the website to ignore it.
fn next_counter(counter: u32) -> Result<u32> {
    if counter == 0 {
        return Ok(0);
    }
    counter
        .checked_add(1)
        .context("Credential counter exhausted")
}

/// Creates a passkey item for the local vault. The caller has verified the user.
///
/// # Errors
/// Rejects an invalid website or user handle.
pub fn create(question: &Question) -> Result<(Item, Vec<u8>)> {
    validate(question)?;
    let key = SigningKey::random(&mut OsRng);
    let mut id = [0; 32];
    OsRng.fill_bytes(&mut id);
    let answer = registration(&question.site, &id, &key, false)?;
    let mut item = Item::new(Kind::Passkey);
    item.name = if question.account.is_empty() {
        question.site.clone()
    } else {
        format!("{} · {}", question.site, question.account)
    };
    item.uri = question.site.clone();
    item.username = question.account.clone();
    item.user_handle = STANDARD.encode(&question.user);
    item.credential_id = STANDARD.encode(id);
    item.secret = STANDARD.encode(Zeroizing::new(key.to_bytes()));
    Ok((item, answer))
}

/// Signs in with a local passkey item. The caller has verified the user.
///
/// # Errors
/// Rejects another website, an inactive item and a damaged key.
pub fn sign(item: &mut Item, question: &Question) -> Result<Vec<u8>> {
    ensure!(
        item.kind == Kind::Passkey && !item.trash && !item.archived,
        "Credential is not available for this relying party"
    );
    let secret = Zeroizing::new(STANDARD.decode(&item.secret)?);
    let key = SigningKey::from_slice(&secret)?;
    let counter = next_counter(item.counter)?;
    let answer = assertion(question, &Passkey::from_local(item)?, &key, counter, false)?;
    item.counter = counter;
    Ok(answer)
}

/// Creates the plain `fido2Credentials` row of a Bitwarden login. The caller has verified the user.
pub(crate) fn create_login(question: &Question) -> Result<(crate::vault_transfer::Json, Vec<u8>)> {
    validate(question)?;
    let key = SigningKey::random(&mut OsRng);
    let mut id = [0; 16];
    OsRng.fill_bytes(&mut id);
    // Bitwarden names a passkey with a version 4 UUID.
    id[6] = id[6] & 0x0f | 0x40;
    id[8] = id[8] & 0x3f | 0x80;
    let digits = format!("{:032x}", u128::from_be_bytes(id));
    let uuid = [
        &digits[..8],
        &digits[8..12],
        &digits[12..16],
        &digits[16..20],
        &digits[20..],
    ]
    .join("-");
    let secret = key
        .to_pkcs8_der()
        .map_err(|_| anyhow::anyhow!("Cannot encode the passkey"))?;
    let row = crate::vault_transfer::Json(json!({
        "credentialId": uuid,
        "keyType": "public-key",
        "keyAlgorithm": "ECDSA",
        "keyCurve": "P-256",
        "keyValue": URL_SAFE_NO_PAD.encode(secret.as_bytes()),
        "rpId": question.site,
        "userHandle": URL_SAFE_NO_PAD.encode(&question.user),
        "userName": question.account,
        "counter": "0",
        "rpName": question.site_name,
        "userDisplayName": question.display_name,
        "discoverable": "true",
        "creationDate": chrono::Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Millis, true),
    }));
    Ok((row, registration(&question.site, &id, &key, true)?))
}

/// Signs in with a Bitwarden login passkey and returns its next counter.
pub(crate) fn sign_login(
    question: &Question,
    passkey: &Passkey,
    text: impl Fn(&str) -> Result<String>,
    backed_up: bool,
) -> Result<(Vec<u8>, u32)> {
    let counter = next_counter(
        text("counter")?
            .parse()
            .context("Invalid passkey counter")?,
    )?;
    let secret = decode(&Zeroizing::new(text("keyValue")?))?;
    let key = SigningKey::from_pkcs8_der(&secret)
        .map_err(|_| anyhow::anyhow!("Unsupported passkey key"))?;
    let answer = assertion(question, passkey, &key, counter, backed_up)?;
    Ok((answer, counter))
}
