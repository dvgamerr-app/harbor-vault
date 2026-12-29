//! 1Password: signs in with the password and Secret Key, or single sign-on, and downloads vaults.
use super::{
    super::{CARD, Draft, HIDDEN, IDENTITY, Import, LOGIN, SECURE_NOTE, SSH, TEXT, blank, list},
    *,
};
use crate::vault_transfer::Json;
use reqwest::Method;
use rsa::BigUint;
use serde_json::json;
use std::{
    cell::Cell,
    collections::{HashMap, HashSet},
    fmt,
};

// The server lets in only known versions of its own clients.
const VERSION: &str = "81210036";
#[cfg(target_os = "macos")]
const SYSTEM: (&str, &str, &str, &str) = ("Mac", "M", "MacOSX|26.3.1|aarch64", "macOS");
#[cfg(target_os = "linux")]
const SYSTEM: (&str, &str, &str, &str) = ("Linux", "L", "Linux|Ubuntu 24.04|x86_64", "Linux");
#[cfg(not(any(target_os = "macos", target_os = "linux")))]
const SYSTEM: (&str, &str, &str, &str) =
    ("Windows", "W", "Windows|25H2 11.0.26200|x86_64", "Windows");

pub(super) const START: &str = "v3/auth/start";
pub(super) const COMPLETE: &str = "v2/auth/complete";
pub(super) const INVALID: &str = "1Password sent an unknown answer";
const MASTER_KEY: &str = "mp";

/// Why the server refused a request.
#[derive(Debug)]
pub(super) enum Refused {
    Credentials,
    NotFound,
    Status(u16),
    Message(String),
}
impl fmt::Display for Refused {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Credentials => {
                f.write_str("The email, master password or Secret Key is incorrect")
            }
            Self::NotFound => f.write_str("1Password did not find what was asked for"),
            Self::Status(status) => write!(f, "1Password refused the request ({status})"),
            Self::Message(text) => write!(f, "1Password refused the request: {text}"),
        }
    }
}
impl std::error::Error for Refused {}
impl Refused {
    fn read(answer: &Value) -> Option<Self> {
        if let Some(code) = answer["errorCode"].as_i64() {
            let message = answer["errorMessage"].as_str().unwrap_or("");
            return Some(match code {
                102 => Self::Credentials,
                117 => Self::NotFound,
                code => Self::Message(format!("{message} ({code})")),
            });
        }
        let reason = answer["reason"].as_str().filter(|text| !text.is_empty())?;
        Some(Self::Message(reason.into()))
    }

    pub(super) fn is(&self, status: u16) -> bool {
        matches!(self, Self::Status(found) if *found == status)
    }
}

fn is_wrong(error: &anyhow::Error) -> bool {
    matches!(error.downcast_ref(), Some(Refused::Credentials))
}

/// An AES key with its name.
pub(super) struct Key {
    pub(super) id: String,
    pub(super) key: Bytes,
}
impl Key {
    fn seal(&self, value: &Value) -> Result<Value> {
        let nonce = *random::<12>();
        let text = Zeroizing::new(serde_json::to_vec(value)?);
        let data = seal(&self.key, nonce, &text)?;
        Ok(
            json!({"kid":self.id,"enc":"A256GCM","cty":"b5+jwk+json","iv":encode64(&nonce),"data":encode64(&data)}),
        )
    }

    pub(super) fn open(&self, envelope: &Value, aad: &[u8]) -> Result<Json> {
        ensure!(
            envelope["kid"] == self.id.as_str() && envelope["enc"] == "A256GCM",
            INVALID
        );
        let iv = decode64(text(envelope, "iv"))?;
        let data = open(&self.key, &iv, &decode64(text(envelope, "data"))?, aad)?;
        parse(&data)
    }
}

fn parse(data: &[u8]) -> Result<Json> {
    // The error of the parser could show a part of the data.
    serde_json::from_slice(data).map(Json).ok().context(INVALID)
}

pub(super) fn text<'a>(value: &'a Value, name: &str) -> &'a str {
    value[name].as_str().unwrap_or("")
}

/// Signs requests with the session key.
struct Signer {
    session: String,
    salt: [u8; 32],
    next: Cell<u32>,
}

pub(super) struct Api {
    http: Client,
    /// The address with `/api`.
    pub(super) base: String,
    pub(super) device: String,
    pub(super) session: String,
    signer: Option<Signer>,
}
impl Api {
    fn new(http: Client, base: String) -> Self {
        let device = random::<26>()
            .iter()
            .map(|byte| char::from(b"abcdefghijklmnopqrstuvwxyz234567"[usize::from(byte % 32)]))
            .collect();
        Self {
            http,
            base,
            device,
            session: String::new(),
            signer: None,
        }
    }

    pub(super) fn sign_with(&mut self, key: &Key, first: u32) {
        self.signer = Some(Signer {
            session: key.id.clone(),
            salt: hmac256(
                &key.key,
                b"He never wears a Mac, in the pouring rain. Very strange.",
            ),
            next: Cell::new(first),
        });
    }

    fn agent() -> String {
        format!("1Password for {}/{VERSION}", SYSTEM.0)
    }

    pub(super) fn device_body(&self) -> Value {
        json!({
            "uuid":self.device,
            "clientName":format!("1Password for {}", SYSTEM.0),
            "clientVersion":VERSION,
            "name":"Bitwarden",
            "osName":SYSTEM.3,
            "userAgent":Self::agent(),
        })
    }

    /// The answer of the server, or nothing when it is empty.
    pub(super) fn request(
        &self,
        method: Method,
        endpoint: &str,
        body: Option<&Value>,
    ) -> Result<Option<Json>> {
        let url = reqwest::Url::parse(&format!("{}/{endpoint}", self.base))?;
        let mut request = self
            .http
            .request(method.clone(), url.clone())
            .header("x-agilebits-client", Self::agent())
            .header("user-agent", Self::agent())
            .header(
                "op-user-agent",
                format!(
                    "1|{}|{VERSION}|{}|||reqwest|0.12.24|{}",
                    SYSTEM.1, self.device, SYSTEM.2
                ),
            );
        if !self.session.is_empty() {
            request = request.header("x-agilebits-session-id", &self.session);
        }
        if let Some(body) = body {
            request = request.json(body);
        }
        if let Some(signer) = &self.signer {
            let id = signer.next.get();
            signer.next.set(id.wrapping_add(1));
            let message = format!(
                "{}|{method}|{}{}?{}|v1|{id}",
                signer.session,
                url.host_str().unwrap_or(""),
                url.path(),
                url.query().unwrap_or("")
            );
            let mac = hmac256(&signer.salt, message.as_bytes());
            request = request.header(
                "x-agilebits-mac",
                format!("v1|{id}|{}", encode64(&mac[..12])),
            );
        }
        let response = request.send().context("Cannot connect to 1Password")?;
        let status = response.status();
        let data = Zeroizing::new(response.bytes()?.to_vec());
        if !status.is_success() {
            return Err(parse(&data)
                .ok()
                .and_then(|answer| Refused::read(&answer.0))
                .unwrap_or(Refused::Status(status.as_u16()))
                .into());
        }
        if data.trim_ascii().is_empty() {
            return Ok(None);
        }
        parse(&data).map(Some)
    }

    pub(super) fn post(&self, endpoint: &str, body: &Value) -> Result<Json> {
        self.request(Method::POST, endpoint, Some(body))?
            .context(INVALID)
    }

    fn opened(answer: Option<Json>, key: &Key) -> Result<Json> {
        let answer = key.open(&answer.context(INVALID)?.0, &[])?;
        // Some errors come back encrypted, as a success.
        match Refused::read(&answer.0) {
            Some(error) => Err(error.into()),
            None => Ok(answer),
        }
    }

    fn get_sealed(&self, endpoint: &str, key: &Key) -> Result<Json> {
        Self::opened(self.request(Method::GET, endpoint, None)?, key)
    }

    pub(super) fn post_sealed(&self, endpoint: &str, body: &Value, key: &Key) -> Result<Json> {
        let body = key.seal(body)?;
        Self::opened(self.request(Method::POST, endpoint, Some(&body))?, key)
    }
}

pub(super) fn download(
    account: &Account,
    email: &str,
    dialog: &Dialog,
) -> Result<(Import, Vec<String>)> {
    let subdomain = account.subdomain.trim().to_lowercase();
    ensure!(
        (1..=63).contains(&subdomain.len())
            && subdomain
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-')
            && !subdomain.starts_with('-')
            && !subdomain.ends_with('-'),
        "Enter the first part of your 1Password sign-in address, such as my"
    );
    let base = format!("https://{subdomain}.{}/api", account.place);
    let mut api = Api::new(client()?, base);
    let login = api
        .post("v2/auth/methods", &json!({"email":email}))
        .map_err(|error| match error.downcast_ref::<Refused>() {
            Some(refused) if refused.is(400) => {
                anyhow::anyhow!("1Password does not accept this email address")
            }
            _ => error,
        })?;
    let offers = |kind: &str| {
        list(&login.0["authMethods"])
            .iter()
            .any(|method| method["type"] == kind)
    };
    if offers("PASSWORD+SK") {
        let (key, secrets) = sign_in(&mut api, email, dialog)?;
        return vaults(&api, &key, dialog, |keysets| {
            master_key(keysets, email, &secrets)
        });
    }
    ensure!(
        offers("OIDC"),
        "This 1Password account signs in in a way that is not supported"
    );
    let (key, master) = onepassword_sso::sign_in(&mut api, email, &login.0, dialog)?;
    vaults(&api, &key, dialog, |_| Ok(master))
}

struct Secrets {
    password: Zeroizing<String>,
    secret_key: SecretKey,
}

/// `A3-ABCDEF-…`: the format, the identifier and the secret.
struct SecretKey(Zeroizing<String>);
impl SecretKey {
    fn parse(text: &str) -> Option<Self> {
        let text: Zeroizing<String> = Zeroizing::new(
            text.to_uppercase()
                .chars()
                .filter(|ch| "23456789ABCDEFGHJKLMNPQRSTVWXYZ".contains(*ch))
                .collect(),
        );
        matches!(
            (text.get(..2), text.len()),
            (Some("A2"), 33) | (Some("A3"), 34)
        )
        .then_some(Self(text))
    }
    fn format(&self) -> &str {
        &self.0[..2]
    }
    fn id(&self) -> &str {
        &self.0[2..8]
    }

    fn combine(&self, other: &[u8; 32]) -> Zeroizing<[u8; 32]> {
        let mut key = expand(self.format(), &self.0.as_bytes()[8..], self.id().as_bytes());
        key.iter_mut().zip(other).for_each(|(a, b)| *a ^= b);
        key
    }
}

/// HKDF with SHA-256, for one block.
fn expand(info: &str, secret: &[u8], salt: &[u8]) -> Zeroizing<[u8; 32]> {
    let key = Zeroizing::new(hmac256(salt, secret));
    Zeroizing::new(hmac256(key.as_ref(), &[info.as_bytes(), &[1]].concat()))
}

fn decomposed(text: &str) -> Zeroizing<String> {
    let normalizer = icu_normalizer::DecomposingNormalizer::new_nfkd();
    Zeroizing::new(normalizer.normalize(text.trim()).into_owned())
}

/// The part of a key that comes from the password.
fn password_key(
    method: &str,
    email: &str,
    password: &str,
    salt: &[u8],
    iterations: u32,
) -> Result<Zeroizing<[u8; 32]>> {
    ensure!(
        iterations >= 10_000,
        "1Password asked for an unsafe iteration count"
    );
    let email = email.trim().to_lowercase();
    if method.starts_with("PBES2-") {
        // Only old accounts could still have this.
        let hash = if password.is_empty() {
            String::new()
        } else {
            encode64(&sha256(&[password.as_bytes()]))
        };
        let password = Zeroizing::new(format!("{email}:{hash}"));
        return stretch(password.as_bytes(), salt, iterations);
    }
    let salt = expand(method, salt, email.as_bytes());
    stretch(decomposed(password).as_bytes(), salt.as_ref(), iterations)
}

fn known_method(method: &str) -> Result<()> {
    ensure!(
        matches!(method, "PBES2-HS256" | "PBES2g-HS256"),
        "This 1Password account uses an encryption that is not supported"
    );
    Ok(())
}

fn count(value: &Value) -> u32 {
    value
        .as_u64()
        .and_then(|count| count.try_into().ok())
        .unwrap_or(0)
}

fn master_key(keysets: &Value, email: &str, secrets: &Secrets) -> Result<Bytes> {
    let key = &list(keysets)
        .iter()
        .filter(|keyset| keyset["encryptedBy"] == MASTER_KEY)
        .max_by_key(|keyset| keyset["sn"].as_i64())
        .context(INVALID)?["encSymKey"];
    known_method(text(key, "alg"))?;
    let stretched = password_key(
        text(key, "alg"),
        email,
        &secrets.password,
        &decode64(text(key, "p2s"))?,
        count(&key["p2c"]),
    )?;
    let key = secrets.secret_key.combine(&stretched);
    Ok(Zeroizing::new(key.to_vec()))
}

fn sign_in(api: &mut Api, email: &str, dialog: &Dialog) -> Result<(Key, Secrets)> {
    let mut rejected = false;
    let mut code_rejected = false;
    let mut codes = 0;
    let mut secrets: Option<Secrets> = None;
    loop {
        let known = match secrets.take() {
            Some(secrets) => secrets,
            None => {
                let mut wrong = rejected;
                let secret_key = loop {
                    let text = dialog.text(
                        Prompt::new(
                            "1Password Secret Key",
                            "Enter the Secret Key of your 1Password account. It starts with A3 and is in your Emergency Kit.",
                            Kind::SecretKey,
                        )
                        .rejected(wrong),
                    )?;
                    if let Some(key) = SecretKey::parse(&text) {
                        break key;
                    }
                    wrong = true;
                };
                let password = dialog.text(
                    Prompt::new(
                        "1Password account password",
                        "Enter the password of your 1Password account. It is used only to sign in and to decrypt the vaults on this computer.",
                        Kind::Password,
                    )
                    .rejected(rejected),
                )?;
                Secrets {
                    password,
                    secret_key,
                }
            }
        };
        let session = match open_session(api, email, &known) {
            Err(error) if is_wrong(&error) => {
                rejected = true;
                continue;
            }
            result => result?,
        };
        // It says who this is, and may ask for a second step.
        let body = json!({"client":Api::agent(),"device":api.device_body()});
        let answer = api.post_sealed(COMPLETE, &body, &session)?;
        let steps = &answer.0["mfa"];
        if steps.is_null() {
            return Ok((session, known));
        }
        ensure!(
            steps["totp"]["enabled"] == true,
            "This 1Password account needs a two-step login method that is not supported. Only authenticator codes are"
        );
        let code = dialog.text(
            Prompt::new(
                "1Password two-step login",
                "Enter the code from your authenticator app for 1Password.",
                Kind::Code,
            )
            .rejected(code_rejected),
        )?;
        let body =
            json!({"sessionID":session.id,"client":Api::agent(),"totp":{"code":code.trim()}});
        match api.post_sealed("v1/auth/mfa", &body, &session) {
            Ok(_) => return Ok((session, known)),
            Err(error) if is_wrong(&error) => {
                codes += 1;
                ensure!(codes < 3, "The code is incorrect. Start the import again");
                // A wrong code ends the session.
                code_rejected = true;
                secrets = Some(known);
            }
            Err(error) => return Err(error),
        }
    }
}

fn open_session(api: &mut Api, email: &str, secrets: &Secrets) -> Result<Key> {
    let key = &secrets.secret_key;
    let mut attempts = 0;
    let auth = loop {
        api.signer = None;
        api.session.clear();
        let body =
            json!({"email":email,"skformat":key.format(),"skid":key.id(),"deviceUuid":api.device});
        let mut answer = api.post(START, &body)?;
        api.session = text(&answer.0, "sessionID").into();
        let status = text(&answer.0, "status");
        if status == "ok" {
            if answer.0["accountKeyFormat"] != key.format()
                || answer.0["accountKeyUuid"] != key.id()
            {
                return Err(Refused::Credentials.into());
            }
            break Json(answer.0["userAuth"].take());
        }
        attempts += 1;
        ensure!(attempts <= 2, "1Password did not accept this device");
        let done = match status {
            "device-not-registered" => api.post("v1/device", &api.device_body())?,
            "device-deleted" => api
                .request(
                    Method::PUT,
                    &format!("v1/device/{}/reauthorize", api.device),
                    None,
                )?
                .context(INVALID)?,
            _ => bail!(INVALID),
        };
        ensure!(
            done.0["success"] == 1,
            "1Password did not accept this device"
        );
    };
    let auth = &auth.0;
    ensure!(
        auth["method"] == "SRPg-4096",
        "This 1Password account uses an encryption that is not supported"
    );
    known_method(text(auth, "alg"))?;
    let salt = decode64(text(auth, "salt"))?;
    let stretched = password_key(
        "SRPg-4096",
        email,
        &secrets.password,
        &salt,
        count(&auth["iterations"]),
    )?;
    let session = exchange(
        api,
        key.combine(&stretched).as_ref(),
        email,
        key.id(),
        &salt,
    )?;
    api.sign_with(&session, u32::from_be_bytes(*random()));
    Ok(session)
}

/// The numbers of the key exchange: the 4096-bit group of RFC 3526 and what follows from it.
struct Srp {
    n: BigUint,
    g: BigUint,
}
impl Srp {
    const N: &str = concat!(
        "FFFFFFFFFFFFFFFFC90FDAA22168C234C4C6628B80DC1CD129024E088A67CC74020BBEA63B139B22",
        "514A08798E3404DDEF9519B3CD3A431B302B0A6DF25F14374FE1356D6D51C245E485B576625E7EC6",
        "F44C42E9A637ED6B0BFF5CB6F406B7EDEE386BFB5A899FA5AE9F24117C4B1FE649286651ECE45B3D",
        "C2007CB8A163BF0598DA48361C55D39A69163FA8FD24CF5F83655D23DCA3AD961C62F356208552BB",
        "9ED529077096966D670C354E4ABC9804F1746C08CA18217C32905E462E36CE3BE39E772C180E8603",
        "9B2783A2EC07A28FB5C55DF06F4C52C9DE2BCBF6955817183995497CEA956AE515D2261898FA0510",
        "15728E5A8AAAC42DAD33170D04507A33A85521ABDF1CBA64ECFB850458DBEF0A8AEA71575D060C7D",
        "B3970F85A6E1E4C7ABF5AE8CDB0933D71E8C94E04A25619DCEE3D2261AD2EE6BF12FFA06D98A0864",
        "D87602733EC86A64521F2B18177B200CBBE117577A615D6C770988C0BAD946E208E24FA074E5AB31",
        "43DB5BFCE0FD108E4B82D120A92108011A723C12A787E6D788719A10BDBA5B2699C327186AF4E23C",
        "1A946834B6150BDA2583E9CA2AD44CE8DBBBC2DB04DE8EF92E8EFC141FBECAA6287C59474E6BC05D",
        "99B2964FA090C3A2233BA186515BE7ED1F612970CEE2D7AFB81BDD762170481CD0069127D5B05AA9",
        "93B4EA988D8FDDC186FFB7DC90A6C08F4DF435C934063199FFFFFFFFFFFFFFFF",
    );

    fn new() -> Self {
        Self {
            n: BigUint::parse_bytes(Self::N.as_bytes(), 16).expect("Constant number"),
            g: 5u8.into(),
        }
    }

    /// Four thousand bits, whatever the value.
    fn padded(&self, value: &BigUint) -> Vec<u8> {
        let bytes = (value % &self.n).to_bytes_be();
        [vec![0; 512 - bytes.len()], bytes].concat()
    }

    fn key(&self, secret: &BigUint, a: &BigUint, b: &BigUint, x: &[u8]) -> Zeroizing<[u8; 32]> {
        let x = BigUint::from_bytes_be(x);
        let u = BigUint::from_bytes_be(&sha256(&[&self.padded(a), &self.padded(b)]));
        let k = sha256(&[&self.n.to_bytes_be(), &self.padded(&self.g)]);
        let known = self.g.modpow(&x, &self.n) * BigUint::from_bytes_be(&k) % &self.n;
        let base = (b % &self.n + &self.n - known) % &self.n;
        let shared = base.modpow(&(secret + u * x), &self.n);
        Zeroizing::new(sha256(
            &[Zeroizing::new(shared.to_str_radix(16)).as_bytes()],
        ))
    }

    /// Proves the key to the server.
    fn proof(
        &self,
        key: &[u8],
        email: &str,
        key_id: &str,
        salt: &[u8],
        a: &BigUint,
        b: &BigUint,
    ) -> [u8; 32] {
        let email = decomposed(email).to_lowercase();
        let identity = encode64(&sha256(&[
            &sha256(&[key_id.as_bytes()]),
            &sha256(&[email.as_bytes()]),
        ]));
        let mut group = sha256(&[&self.n.to_bytes_be()]);
        let g = sha256(&[&self.g.to_bytes_be()]);
        group.iter_mut().zip(g).for_each(|(a, b)| *a ^= b);
        sha256(&[
            &group,
            &sha256(&[identity.as_bytes()]),
            salt,
            &a.to_bytes_be(),
            &b.to_bytes_be(),
            key,
        ])
    }
}

/// Agrees on a session key without sending the secret `x`.
pub(super) fn exchange(api: &Api, x: &[u8], email: &str, key_id: &str, salt: &[u8]) -> Result<Key> {
    let srp = Srp::new();
    let secret = BigUint::from_bytes_be(random::<32>().as_ref());
    let a = srp.g.modpow(&secret, &srp.n);
    let answer = api.post("v2/auth", &json!({"userA":a.to_str_radix(16)}))?;
    let b = text(&answer.0, "userB");
    let b = Some(b)
        .filter(|b| b.len() <= Srp::N.len() && b.bytes().all(|byte| byte.is_ascii_hexdigit()))
        .and_then(|b| BigUint::parse_bytes(b.as_bytes(), 16))
        // These would let the server choose the key.
        .filter(|b| b % &srp.n > BigUint::from(1u8))
        .context(INVALID)?;
    let key = srp.key(&secret, &a, &b, x);
    let proof = srp.proof(key.as_ref(), email, key_id, salt, &a, &b);
    let answer = api
        .post(
            "v2/auth/confirm-key",
            &json!({"clientVerifyHash":encode64(&proof)}),
        )
        .map_err(|error| match error.downcast_ref::<Refused>() {
            // This is where a wrong password shows.
            Some(refused) if refused.is(401) => Refused::Credentials.into(),
            _ => error,
        })?;
    let expected = sha256(&[&a.to_bytes_be(), &proof, key.as_ref()]);
    ensure!(
        answer.0["serverVerifyHash"] == encode64(&expected).as_str(),
        "The 1Password server could not prove its identity"
    );
    Ok(Key {
        id: api.session.clone(),
        key: Zeroizing::new(key.to_vec()),
    })
}

/// The keys that open the vaults. A symmetric and a private key can share a name.
#[derive(Default)]
struct Keys {
    aes: HashMap<String, Key>,
    rsa: HashMap<String, rsa::RsaPrivateKey>,
}
impl Keys {
    /// Whether the key for this is known.
    fn opens(&self, envelope: &Value) -> bool {
        let id = text(envelope, "kid");
        match text(envelope, "enc") {
            "A256GCM" => self.aes.contains_key(id),
            "RSA-OAEP" | "RSA-OAEP-256" => self.rsa.contains_key(id),
            _ => false,
        }
    }

    fn open(&self, envelope: &Value) -> Result<Json> {
        let id = text(envelope, "kid");
        let missing = "A key of the 1Password account is missing";
        let scheme = text(envelope, "enc");
        if scheme == "A256GCM" {
            return self.aes.get(id).context(missing)?.open(envelope, &[]);
        }
        let key = self.rsa.get(id).context(missing)?;
        let data = decode64(text(envelope, "data"))?;
        let opened = match scheme {
            "RSA-OAEP" => key.decrypt(rsa::Oaep::new::<sha1::Sha1>(), &data),
            "RSA-OAEP-256" => key.decrypt(rsa::Oaep::new::<sha2::Sha256>(), &data),
            _ => bail!(INVALID),
        };
        let opened = opened.map(Zeroizing::new);
        parse(&opened.context("A key of the 1Password account cannot be opened")?)
    }

    fn add_aes(&mut self, envelope: &Value) -> Result<()> {
        let key = self.open(envelope)?;
        let id = text(&key.0, "kid").to_owned();
        let key = decode64(text(&key.0, "k"))?;
        self.aes.insert(id.clone(), Key { id, key });
        Ok(())
    }

    fn add_rsa(&mut self, envelope: &Value) -> Result<()> {
        let key = self.open(envelope)?;
        let part =
            |name| Ok::<_, anyhow::Error>(BigUint::from_bytes_be(&decode64(text(&key.0, name))?));
        let private = rsa::RsaPrivateKey::from_components(
            part("n")?,
            part("e")?,
            part("d")?,
            vec![part("p")?, part("q")?],
        )
        .ok()
        .context(INVALID)?;
        self.rsa.insert(text(&key.0, "kid").into(), private);
        Ok(())
    }

    /// Opens every keyset that the master key leads to.
    fn unlock(&mut self, keysets: &Value, master: Bytes) -> Result<()> {
        let master = Key {
            id: MASTER_KEY.into(),
            key: master,
        };
        self.aes.insert(MASTER_KEY.into(), master);
        let mut waiting: Vec<_> = list(keysets).iter().collect();
        let mut open = HashSet::from([MASTER_KEY]);
        loop {
            let before = waiting.len();
            let mut result = Ok(());
            waiting.retain(|keyset| {
                let by = match text(keyset, "encryptedBy") {
                    "" => text(&keyset["encSymKey"], "kid"),
                    by => by,
                };
                if result.is_err() || !open.contains(by) {
                    return true;
                }
                result = self
                    .add_aes(&keyset["encSymKey"])
                    .and_then(|()| self.add_rsa(&keyset["encPriKey"]));
                open.insert(text(keyset, "uuid"));
                false
            });
            result?;
            if waiting.len() == before {
                break;
            }
        }
        ensure!(open.len() > 1, INVALID);
        Ok(())
    }
}

fn vaults(
    api: &Api,
    session: &Key,
    dialog: &Dialog,
    master: impl FnOnce(&Value) -> Result<Bytes>,
) -> Result<(Import, Vec<String>)> {
    let account = api.get_sealed(
        "v1/account?attrs=billing,counts,groups,invite,me,settings,tier,user-flags,users,vaults",
        session,
    )?;
    let keysets = api.get_sealed("v1/account/keysets", session)?;
    let keysets = &keysets.0["keysets"];
    let mut keys = Keys::default();
    keys.unlock(keysets, master(keysets)?)?;
    let mut import = Import::new();
    let mut skipped = Vec::new();
    for vault in list(&account.0["vaults"]) {
        let id = text(vault, "uuid");
        // 32 is the right to read.
        let key = list(&vault["access"])
            .iter()
            .filter(|access| access["acl"].as_i64().unwrap_or(0) & 32 != 0)
            .map(|access| &access["encVaultKey"])
            .find(|key| keys.opens(key));
        if let Some(key) = key {
            keys.add_aes(key)?;
        }
        if key.is_none() || !keys.opens(&vault["encAttrs"]) {
            skipped.push(id.into());
            continue;
        }
        let name = keys.open(&vault["encAttrs"])?;
        let name = match text(&name.0, "name") {
            name if blank(name) => "-",
            name => name,
        };
        let mut batch = 0;
        loop {
            dialog.check()?;
            let answer = match api.get_sealed(&format!("v1/vault/{id}/{batch}/items"), session) {
                Err(error) if matches!(error.downcast_ref(), Some(Refused::NotFound)) => {
                    skipped.push(name.into());
                    break;
                }
                result => result?,
            };
            let folder = import.folder(name);
            for row in list(&answer.0["items"]) {
                if row["trashed"] == "Y" {
                    continue;
                }
                if !keys.opens(&row["encOverview"]) {
                    skipped.push(text(row, "uuid").into());
                    continue;
                }
                let overview = keys.open(&row["encOverview"])?;
                if !keys.opens(&row["encDetails"]) {
                    skipped.push(text(&overview.0, "title").into());
                    continue;
                }
                let details = keys.open(&row["encDetails"])?;
                let mut item = item(text(row, "templateUuid"), &overview.0, &details.0);
                item.folder = folder.clone();
                import.add(item);
            }
            if answer.0["batchComplete"] == true {
                break;
            }
            let next = answer.0["contentVersion"].as_i64().unwrap_or(0);
            // Anything else would load the same page again.
            ensure!(next > batch, INVALID);
            batch = next;
        }
    }
    Ok((import, skipped))
}

fn hidden(yes: bool) -> u8 {
    if yes { HIDDEN } else { TEXT }
}

/// An address with its scheme; those of a local network seldom have a certificate.
fn web_address(text: &str) -> String {
    let host = |text: &str| {
        reqwest::Url::parse(text)
            .ok()?
            .host_str()
            .map(str::to_owned)
    };
    let plain = format!("http://{text}");
    if blank(text) || host(text).is_some() {
        text.into()
    } else if host(&plain).is_some_and(|host| host.parse::<std::net::Ipv4Addr>().is_ok()) {
        plain
    } else {
        format!("https://{text}")
    }
}

/// The text of a value by its kind.
fn render(kind: &str, value: &Value) -> Option<String> {
    match (kind, value) {
        (_, Value::Null) => None,
        (_, Value::String(text)) => Some(text.clone()).filter(|text| !blank(text)),
        ("date", Value::Number(_)) => value
            .as_i64()
            .and_then(|time| time.checked_add(12 * 60 * 60))
            // Dates are midnight somewhere, so noon is the same day everywhere.
            .and_then(|time| chrono::DateTime::from_timestamp(time, 0))
            .map(|date| date.format("%Y-%m-%d").to_string())
            .or_else(|| Some(value.to_string())),
        ("monthYear", Value::Number(_)) => Some(month_year(value).map_or_else(
            || value.to_string(),
            |(year, month)| format!("{year:04}-{month:02}"),
        )),
        _ => Some(value.to_string()),
    }
}

fn month_year(value: &Value) -> Option<(i64, i64)> {
    let value = value.as_i64()?;
    Some((value / 100, value % 100)).filter(|(_, month)| (1..=12).contains(month))
}

/// The fields of an item, without those that found a place of their own.
struct Rest<'a>(Vec<&'a Value>);
impl Rest<'_> {
    /// The first field with this identifier, when it has a usable value.
    fn take<T>(&mut self, id: &str, read: impl FnOnce(&Value) -> Option<T>) -> Option<T> {
        let index = self.0.iter().position(|field| field["n"] == id)?;
        let value = read(self.0[index])?;
        self.0.remove(index);
        Some(value)
    }

    fn text(&mut self, id: &str) -> String {
        self.take(id, |field| render(text(field, "k"), &field["v"]))
            .unwrap_or_default()
    }
}

fn item(category: &str, overview: &Value, details: &Value) -> Draft {
    let mut item = Draft::of(SECURE_NOTE, text(overview, "title"));
    item.notes = text(details, "notesPlain").into();
    if blank(&item.notes) {
        item.notes.clear();
    }
    item.password_history(&details["passwordHistory"], "value", "time");
    let mut top: Vec<_> = list(&details["fields"]).iter().collect();
    let mut rest = Rest(
        list(&details["sections"])
            .iter()
            .flat_map(|section| list(&section["fields"]))
            .collect(),
    );
    // Where these kinds keep the username, the password and the address.
    let login = match category {
        "001" | "005" => Some(["", "", ""]),
        "102" => Some(["username", "password", "hostname"]),
        "109" => Some(["", "password", "server"]),
        "110" => Some(["username", "password", "url"]),
        "111" => Some(["pop_username", "pop_password", "provider_website"]),
        "112" => Some(["username", "credential", "hostname"]),
        _ => None,
    };
    if let Some([username, password, address]) = login {
        item.kind = LOGIN;
        if category == "001" {
            let mut take = |name: &str| {
                let index = top.iter().position(|field| field["designation"] == name);
                let field = index.map(|index| top.remove(index));
                field
                    .and_then(|field| render("", &field["value"]))
                    .unwrap_or_default()
            };
            item.username = take("username");
            item.password = take("password");
        } else {
            item.username = rest.text(username);
            item.password = rest.text(password);
        }
        if category == "005" {
            item.password = render("", &details["password"]).unwrap_or_default();
        }
        let address = rest.text(address);
        let addresses = list(&overview["URLs"]).iter().map(|url| text(url, "u"));
        let mut seen = HashSet::new();
        for uri in [text(overview, "url")]
            .into_iter()
            .chain(addresses)
            .chain([address.as_str()])
        {
            if !seen.insert(uri) {
                continue;
            }
            item.uri(&web_address(uri));
        }
        let code = rest
            .0
            .iter()
            .position(|field| text(field, "n").starts_with("TOTP_") && !blank(text(field, "v")));
        if let Some(index) = code {
            item.totp = text(rest.0.remove(index), "v").into();
        }
    }
    match category {
        "002" => card(&mut item, &mut rest),
        "004" => identity(&mut item, &mut rest),
        "114" => ssh_key(&mut item, &mut rest),
        // The file itself needs another download.
        "006" => {
            if !item.notes.is_empty() {
                item.notes.push_str("\n\n");
            }
            item.notes
                .push_str("This was a 1Password document. The attached file was not imported.");
        }
        _ => {}
    }
    for field in top {
        let name = super::super::first(&[text(field, "name"), text(field, "designation")]);
        item.whole_field(name, text(field, "value"), hidden(field["type"] == "P"));
    }
    for field in rest.0 {
        leftover(&mut item, field);
    }
    let tags: Vec<_> = list(&overview["tags"])
        .iter()
        .filter_map(Value::as_str)
        .filter(|tag| !blank(tag))
        .collect();
    item.whole_field("tags", &tags.join(", "), TEXT);
    item
}

fn card(item: &mut Draft, rest: &mut Rest) {
    item.kind = CARD;
    item.set("cardholderName", &rest.text("cardholder"));
    item.set("number", &rest.text("ccnum"));
    item.set("code", &rest.text("cvv"));
    if let Some((year, month)) = rest.take("expiry", |field| month_year(&field["v"])) {
        item.set("expMonth", &month.to_string());
        item.set("expYear", &year.to_string());
    }
    let brand = rest.take("type", |field| {
        let name = text(field, "v").to_lowercase().replace(' ', "");
        Some(match name.as_str() {
            "visa" => "Visa",
            "mc" | "mastercard" => "Mastercard",
            "amex" | "americanexpress" => "Amex",
            "discover" => "Discover",
            "diners" | "dinersclub" => "Diners Club",
            "jcb" => "JCB",
            "maestro" => "Maestro",
            "unionpay" => "UnionPay",
            "rupay" => "RuPay",
            _ => return None,
        })
    });
    item.set("brand", brand.unwrap_or(""));
}

fn identity(item: &mut Draft, rest: &mut Rest) {
    const PARTS: [(&str, &str); 5] = [
        ("street", "address1"),
        ("city", "city"),
        ("state", "state"),
        ("zip", "postalCode"),
        ("country", "country"),
    ];
    item.kind = IDENTITY;
    for (id, key) in [
        ("firstname", "firstName"),
        ("initial", "middleName"),
        ("lastname", "lastName"),
        ("company", "company"),
        ("email", "email"),
        ("defphone", "phone"),
        ("username", "username"),
    ] {
        item.set(key, &rest.text(id));
    }
    // An address with a part that has no place here stays whole, among the other fields.
    let address = rest.take("address", |field| {
        let parts = field["v"].as_object()?;
        parts
            .iter()
            .all(|(name, value)| {
                PARTS.iter().any(|(part, _)| part == name) || render("", value).is_none()
            })
            .then(|| parts.clone())
    });
    for (part, key) in PARTS {
        let value = address
            .as_ref()
            .and_then(|parts| render("", parts.get(part)?));
        item.set(key, &value.unwrap_or_default());
    }
}

fn ssh_key(item: &mut Draft, rest: &mut Rest) {
    for index in 0..rest.0.len() {
        let field = rest.0[index];
        let private = text(&field["a"]["sshKeyAttributes"], "privateKey");
        // A value that is not the key would be lost.
        if blank(private) || render("", &field["v"]).is_some_and(|value| value != private) {
            continue;
        }
        if let Ok(key) = crate::ssh_keys::import(private, None) {
            item.kind = SSH;
            item.ssh_key = key.to_string();
            rest.0.remove(index);
            return;
        }
    }
}

fn leftover(item: &mut Draft, field: &Value) {
    let name = super::super::first(&[text(field, "t"), text(field, "n")]);
    let kind = text(field, "k");
    let secret = hidden(matches!(kind, "concealed" | "sshKey"));
    let key = &field["a"]["sshKeyAttributes"];
    let private = text(key, "privateKey");
    item.whole_field("private key", private, HIDDEN);
    item.whole_field("public key", text(key, "publicKey"), TEXT);
    item.whole_field("fingerprint", text(key, "fingerprint"), TEXT);
    let value = &field["v"];
    if !private.is_empty() && value == private {
        return;
    }
    match (kind, value) {
        // The value holds the keys of the file; only its name is of use.
        ("file", Value::Object(_)) => {
            let file = super::super::first(&[text(value, "fileName"), name, "unnamed"]);
            item.whole_field(name, &format!("<attachment: {file}>"), TEXT);
        }
        ("address", Value::Object(parts)) => {
            for (part, value) in parts {
                item.whole_field(part, &render("", value).unwrap_or_default(), secret);
            }
        }
        _ => item.whole_field(name, &render(kind, value).unwrap_or_default(), secret),
    }
}
