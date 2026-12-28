//! 1Password single sign-on: an enrolled device hands its credentials over after a code check.
use super::{
    onepassword::{Api, COMPLETE, INVALID, Key, Refused, START, exchange, text},
    *,
};
use curve25519_dalek::{
    ristretto::{CompressedRistretto, RistrettoPoint},
    scalar::Scalar,
    traits::IsIdentity,
};
use reqwest::Method;
use serde_json::json;
use std::time::Instant;

const TRANSPORT: &str = "1P_SSO_ENROLLMENT_TRANSPORT_KEY";
const DENIED: &str = "The request was denied on the other device";

/// The session key and the key that opens the keysets of the account.
pub(super) fn sign_in(
    api: &mut Api,
    email: &str,
    login: &Value,
    dialog: &Dialog,
) -> Result<(Key, Bytes)> {
    let (user, address) = (text(login, "userUuid"), text(login, "signInAddress"));
    let https = |address: &str| {
        reqwest::Url::parse(address)
            .is_ok_and(|url| url.scheme() == "https" && url.host_str().is_some())
    };
    ensure!(
        !user.is_empty() && https(address) && !address.contains(['?', '#']),
        INVALID
    );
    api.base = format!("{}/api", address.trim_end_matches('/'));
    let page = api.post("v3/auth/sso/oidc/start", &json!({"userUuid":user}))?;
    let page = text(&page.0, "authRedirect");
    let target = parameter(page, "redirect_uri").context(INVALID)?;
    ensure!(
        https(page) && (https(&target) || target.starts_with("onepassword://")),
        INVALID
    );
    let answer = browser::window(page, &target, dialog)?;
    let part = |name| parameter(&answer, name).context("The identity provider refused the sign-in");
    let (code, state) = (part("code")?, part("state")?);
    let mut device = api.device_body();
    device["model"] = env!("CARGO_PKG_VERSION").into();
    device["osVersion"] = "".into();
    let full_device = device.clone();
    device
        .as_object_mut()
        .expect("Object above")
        .remove("userAgent");
    let session = api.post(
        "v3/auth/sso/oidc/verify",
        &json!({"code":code.as_str(),"state":state.as_str(),"device":device}),
    )?;
    let session = &session.0;
    // This device is new, so nothing else can be true.
    ensure!(session["type"] == "device_not_enrolled", INVALID);
    api.session = text(&session["user"], "sessionUuid").into();
    let token = text(&session["ssoAuth"]["signInTokenDetails"], "token");
    ensure!(!api.session.is_empty() && !token.is_empty(), INVALID);

    let bundle = enroll(api, email, address, token, dialog)?;
    let x = decode64(text(&bundle.0, "srpx"))?;
    let start = x.iter().take_while(|byte| **byte == 0).count();
    ensure!(x.len() - start <= 32, INVALID);
    let master = decode64(text(&bundle.0["auk"], "k"))?;
    let started = api.post(
        START,
        &json!({"signInToken":token,"deviceUuid":api.device,"userUuid":user}),
    )?;
    let started = &started.0;
    let (key_id, salt) = (
        text(started, "accountKeyUuid"),
        text(&started["userAuth"], "salt"),
    );
    ensure!(!key_id.is_empty() && !salt.is_empty(), INVALID);
    let key = exchange(api, &x[start..], email, key_id, &decode64(salt)?)?;
    api.sign_with(&key, 1);
    let client = format!(
        "{}/{}",
        text(&full_device, "clientName"),
        text(&full_device, "clientVersion")
    );
    let done = api.post_sealed(
        COMPLETE,
        &json!({"client":client,"signInToken":token,"device":full_device}),
        &key,
    )?;
    ensure!(
        done.0["mfa"].is_null(),
        "Two-step login after single sign-on is not supported"
    );
    Ok((key, master))
}

struct Enrollment<'a> {
    api: &'a Api,
    email: &'a str,
    address: &'a str,
    token: &'a str,
    id: String,
    dialog: &'a Dialog,
}

fn enroll(
    api: &Api,
    email: &str,
    address: &str,
    token: &str,
    dialog: &Dialog,
) -> Result<crate::vault_transfer::Json> {
    let answer = api.post("v3/device/enrollments", &json!({"signInToken":token}))?;
    let id = text(&answer.0, "enrollmentUuid").to_owned();
    ensure!(!id.is_empty(), INVALID);
    let enrollment = Enrollment {
        api,
        email,
        address,
        token,
        id,
        dialog,
    };
    let result = enrollment.run();
    if let Err(error) = &result
        && error.to_string() != DENIED
    {
        // The other device stops waiting; the first error is the one to report.
        let _ = api.request(
            Method::DELETE,
            "v2/device/enrollments",
            Some(&json!({"enrollmentUuid":enrollment.id,"signInToken":token})),
        );
    }
    result
}

impl Enrollment<'_> {
    /// What the server says about the request; nothing when it was denied.
    fn status(&self) -> Result<Option<String>> {
        let body = json!({"signInToken":self.token,"enrollmentUuid":self.id});
        match self.api.post("v3/device/enrollments/status", &body) {
            Ok(answer) => Ok(Some(text(&answer.0, "status").into())),
            Err(error) => match error.downcast_ref::<Refused>() {
                Some(refused) if refused.is(404) || matches!(refused, Refused::NotFound) => {
                    Ok(None)
                }
                _ => Err(error),
            },
        }
    }

    /// Waits while the status is one of `waiting`, or for an answer of the person.
    fn wait(&self, waiting: &[&str]) -> Result<Option<Reply>> {
        let end = Instant::now() + Duration::from_secs(5 * 60);
        while Instant::now() < end {
            match self.status()?.as_deref() {
                None => bail!(DENIED),
                Some(status) if waiting.contains(&status) => {}
                Some("WAITING_FOR_CODE") => return Ok(None),
                Some(_) => bail!(INVALID),
            }
            if let Some(reply) = self.dialog.poll(Duration::from_secs(2))? {
                return Ok(Some(reply));
            }
        }
        bail!("The request was not approved in time")
    }

    /// Asks until the other device has sent its part.
    fn receive(&self, endpoint: &str, done: impl Fn(&Value) -> bool) -> Result<Value> {
        let body = json!({"signInToken":self.token});
        for _ in 0..20 {
            let mut answer =
                self.api
                    .request(Method::POST, &self.endpoint(endpoint), Some(&body))?;
            if let Some(answer) = answer.as_mut().filter(|answer| done(&answer.0)) {
                return Ok(answer.0.take());
            }
            self.dialog.poll(Duration::from_millis(500))?;
        }
        bail!("The other device did not answer in time")
    }

    fn send(&self, name: &str, data: &[u8]) -> Result<()> {
        let mut body = json!({"signInToken":self.token});
        body[name] = encode64(data).into();
        let endpoint = self.endpoint(&format!("cpace/{name}"));
        let answer = self.api.request(Method::PUT, &endpoint, Some(&body))?;
        ensure!(
            answer.is_some_and(|answer| answer.0["success"] == 1),
            INVALID
        );
        Ok(())
    }

    fn endpoint(&self, name: &str) -> String {
        format!("v3/device/enrollments/{}/{name}", self.id)
    }

    fn first_message(&self, replaced: &[u8]) -> Result<Bytes> {
        let decode = |answer: &Value| decode64(text(answer, "msga")).unwrap_or_default();
        let answer = self.receive("cpace/msga", |answer| {
            let message = decode(answer);
            !message.is_empty() && *message != replaced
        })?;
        Ok(decode(&answer))
    }

    fn run(&self) -> Result<crate::vault_transfer::Json> {
        self.dialog.show(Prompt::new(
            "Approve this device in 1Password",
            "Open 1Password on a device where you are signed in and approve the request there.",
            Kind::Wait,
        ));
        while self.wait(&["SELECTING_VERIFIER"])?.is_some() {}
        let mut message = Bytes::default();
        for attempt in 0..3 {
            if attempt > 0 {
                // The new message comes with the new code, so nobody types the old one.
                while self
                    .wait(&["SELECTING_VERIFIER", "PENDING_VALIDATION"])?
                    .is_some()
                {}
                message = self.first_message(&message)?;
            }
            self.dialog.show(
                Prompt::new(
                    "Approve this device in 1Password",
                    "Enter the code that 1Password shows on the other device.",
                    Kind::Code,
                )
                .rejected(attempt > 0),
            );
            let code = loop {
                let states = [
                    "SELECTING_VERIFIER",
                    "WAITING_FOR_CODE",
                    "PENDING_VALIDATION",
                ];
                if let Some(Reply::Text(code)) = self.wait(&states)? {
                    break code;
                }
            };
            if attempt == 0 {
                message = self.first_message(&[])?;
            }
            let exchange = Exchange::new(self, &code, &message, *random())?;
            self.send("msgb", &exchange.message)?;
            let tag = self.receive("cpace/taga", |answer| !text(answer, "taga").is_empty())?;
            // The other device learns only from this that the codes differ.
            self.send("tagb", &exchange.tag())?;
            if !exchange.verify(&decode64(text(&tag, "taga"))?, &message) {
                continue;
            }
            let bundle =
                self.receive("share/credentials", |answer| answer["encCreds"].is_object())?;
            return exchange.open(&bundle["encCreds"]);
        }
        bail!("The code was wrong too often. Start the import again")
    }
}

/// A password-authenticated key exchange (CPace) with the code as the password.
struct Exchange {
    message: [u8; 32],
    secret: Zeroizing<Vec<u8>>,
}

/// Every field after its length, seven bits a byte.
fn prefixed(fields: &[&[u8]]) -> Bytes {
    let mut data = Bytes::default();
    for field in fields {
        let mut length = field.len();
        while length > 0x7f {
            data.push(length as u8 | 0x80);
            length >>= 7;
        }
        data.push(length as u8);
        data.extend_from_slice(field);
    }
    data
}

fn sha512(data: &[u8]) -> Zeroizing<[u8; 64]> {
    let hash = digest::digest(&digest::SHA512, data);
    Zeroizing::new(hash.as_ref().try_into().expect("SHA-512 size"))
}

impl Exchange {
    fn new(enrollment: &Enrollment, code: &str, message: &[u8], secret: [u8; 64]) -> Result<Self> {
        let first: Value = serde_json::from_slice(message).ok().context(INVALID)?;
        let point = CompressedRistretto::from_slice(&decode64(text(&first, "ya"))?)
            .ok()
            .and_then(|point| point.decompress())
            .filter(|point| !point.is_identity())
            .context(INVALID)?;
        let salt = decode64(text(&first["ad"], "salt"))?;
        let session: Vec<u8> = serde_json::from_value(first["ad"]["session_id"].clone())
            .ok()
            .context(INVALID)?;
        let passcode = stretch(code.as_bytes(), &salt, 100_000)?;
        let context = sha512(&prefixed(&[
            b"1P-SSO-TRUSTED-DEVICE",
            b"1P-SSO-NEW-DEVICE",
            enrollment.email.as_bytes(),
            enrollment.address.as_bytes(),
            enrollment.id.as_bytes(),
            &salt,
            &[1],
        ]));
        let generator = RistrettoPoint::from_uniform_bytes(&sha512(&prefixed(&[
            b"CPaceRistretto255",
            passcode.as_ref(),
            &[0; 76],
            context.as_ref(),
            &session,
        ])));
        let scalar = Zeroizing::new(Scalar::from_bytes_mod_order_wide(&secret));
        let answer = (generator * *scalar).compress().to_bytes();
        let shared = Zeroizing::new((point * *scalar).compress().to_bytes());
        let mut transcript = prefixed(&[b"CPaceRistretto255_ISK", &session, shared.as_ref()]);
        transcript.extend_from_slice(message);
        transcript.extend_from_slice(&answer);
        Ok(Self {
            message: answer,
            secret: Zeroizing::new(sha512(&transcript).to_vec()),
        })
    }

    fn mac(&self) -> hmac::Key {
        let key = Zeroizing::new([b"CPaceMac", self.secret.as_slice()].concat());
        hmac::Key::new(hmac::HMAC_SHA512, sha512(&key).as_ref())
    }

    fn tag(&self) -> Vec<u8> {
        hmac::sign(&self.mac(), &self.message).as_ref().to_vec()
    }

    fn verify(&self, tag: &[u8], message: &[u8]) -> bool {
        hmac::verify(&self.mac(), message, tag).is_ok()
    }

    fn key(&self) -> Bytes {
        let hmac384 = |key: &[u8], data: &[u8]| {
            let tag = hmac::sign(&hmac::Key::new(hmac::HMAC_SHA384, key), data);
            Zeroizing::new(tag.as_ref().to_vec())
        };
        let transport = hmac384(TRANSPORT.as_bytes(), &self.secret);
        let key = hmac384(&transport, b"1P_SSO_CREDENTIAL_BUNDLE_KEY:ENROLL\x01");
        Zeroizing::new(key[..32].to_vec())
    }

    fn open(&self, envelope: &Value) -> Result<crate::vault_transfer::Json> {
        Key {
            id: TRANSPORT.into(),
            key: self.key(),
        }
        .open(envelope, b"1P_SSO_CREDENTIAL_BUNDLE:ENROLL")
    }
}
