//! LastPass: the protocol of its command line client, as in Bitwarden's importer.
use super::*;
use aes::cipher::{BlockDecrypt, BlockDecryptMut, KeyInit, KeyIvInit, block_padding::Pkcs7};
use rsa::pkcs8::DecodePrivateKey;
use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
};

const HOST: &str = "https://lastpass.com";
/// The address Bitwarden registered with LastPass for its desktop app.
const CALLBACK: &str = "bitwarden://import-callback-lp";
const WRONG_PASSWORD: &str = "The email or master password is incorrect";
const DAMAGED: &str = "The LastPass vault is truncated or damaged";

pub(super) fn download(
    account: &Account,
    email: &str,
    dialog: &Dialog,
) -> Result<(Import, Vec<String>)> {
    let http = client()?;
    let kind = login_type(&http, email)?;
    let mut login = Login {
        http,
        base: HOST.into(),
        username: email.to_lowercase(),
        password: Zeroizing::new(String::new()),
        fragment: None,
        iterations: 0,
        device: hex(&sha256(&[
            b"lastpass",
            account.device.as_bytes(),
            email.as_bytes(),
        ])),
    };
    let federated = kind["type"] == 3
        && [
            "IdentityProviderURL",
            "OpenIDConnectAuthority",
            "OpenIDConnectClientId",
        ]
        .iter()
        .all(|name| !text(&kind, name).trim().is_empty());
    let mut code_rejected = false;
    let mut password_rejected = false;
    if federated {
        let (password, fragment) = single_sign_on(&login.http, &kind, dialog)?;
        login.password = password;
        login.fragment = Some(fragment);
    }
    let session = loop {
        if login.password.is_empty() {
            login.password = dialog.text(
                Prompt::new(
                    "LastPass master password",
                    "Enter the master password of your LastPass account. It is used only to sign in and to decrypt the vault on this computer.",
                    Kind::Password,
                )
                .rejected(password_rejected),
            )?;
        }
        match login.sign_in(code_rejected, dialog)? {
            Attempt::Done(session) => break session,
            Attempt::WrongPassword if federated => bail!(WRONG_PASSWORD),
            Attempt::WrongPassword => {
                login.password = Zeroizing::new(String::new());
                password_rejected = true;
            }
            // A wrong code ends the login, so another code starts it again.
            Attempt::WrongCode => code_rejected = true,
        }
    };
    let result = login
        .post(
            "getaccts.php",
            &[
                ("mobile", "1"),
                ("requestsrc", "cli"),
                ("hasplugin", "1.6.2"),
            ],
            Some(&session),
        )
        .and_then(|response| Ok(Zeroizing::new(response.bytes()?.to_vec())))
        .and_then(|blob| login.accounts(&blob, &session, account.shared));
    let logout = login.post(
        "logout.php",
        &[
            ("method", "cli"),
            ("noredirect", "1"),
            ("token", &session.token),
        ],
        Some(&session),
    );
    let import = result?;
    if let Err(error) = logout {
        // The items are here; LastPass ends the session on its own later.
        crate::diagnostics::record(
            crate::diagnostics::Level::Error,
            "import",
            &format!("LastPass sign-out: {error:#}"),
        );
    }
    Ok(import)
}

fn text<'a>(value: &'a Value, name: &str) -> &'a str {
    value[name].as_str().unwrap_or("")
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

/// Hex digits, where an odd count has lost its leading zero.
fn unhex(text: &[u8]) -> Result<Bytes> {
    let padded = Zeroizing::new([&b"0"[..text.len() % 2], text].concat());
    padded
        .chunks(2)
        .map(|pair| {
            std::str::from_utf8(pair)
                .ok()
                .and_then(|pair| u8::from_str_radix(pair, 16).ok())
                .context(DAMAGED)
        })
        .collect::<Result<Vec<_>>>()
        .map(Zeroizing::new)
}

fn login_type(http: &Client, email: &str) -> Result<Value> {
    let response = http
        .get(format!("{HOST}/lmiapi/login/type"))
        .query(&[("username", email.to_lowercase())])
        .send()
        .context("Cannot connect to LastPass")?;
    ensure!(
        response.status().is_success(),
        "LastPass did not say how this account signs in ({})",
        response.status()
    );
    Ok(response.json()?)
}

struct Session {
    id: Zeroizing<String>,
    token: Zeroizing<String>,
    private_key: Zeroizing<String>,
}

enum Attempt {
    Done(Session),
    WrongPassword,
    WrongCode,
}

#[derive(Clone)]
struct Login {
    http: Client,
    base: String,
    username: String,
    password: Zeroizing<String>,
    fragment: Option<String>,
    iterations: u32,
    device: String,
}

/// The answer to one login request.
enum Answer {
    Session(Session),
    /// The attributes of the error.
    Error(Vec<(String, String)>),
}

fn attribute<'a>(error: &'a [(String, String)], name: &str) -> Option<&'a str> {
    error
        .iter()
        .find(|(key, _)| key == name)
        .map(|(_, value)| value.as_str())
}

/// What a refused login means.
fn refusal(error: &[(String, String)]) -> Result<Attempt> {
    match attribute(error, "cause") {
        Some("unknownemail" | "password_invalid" | "unknownpassword") => Ok(Attempt::WrongPassword),
        Some(
            "googleauthfailed" | "microsoftauthfailed" | "otpfailed" | "multifactorresponsefailed",
        ) => Ok(Attempt::WrongCode),
        Some("unifiedloginresult") => {
            bail!("LastPass sent you an email to approve this device. Approve it, then try again")
        }
        cause => bail!(
            "LastPass refused the sign-in: {}",
            attribute(error, "message")
                .or(cause)
                .unwrap_or("Unknown error")
        ),
    }
}

impl Login {
    fn post(
        &self,
        page: &str,
        form: &[(&str, &str)],
        session: Option<&Session>,
    ) -> Result<reqwest::blocking::Response> {
        let mut request = self.http.post(format!("{}/{page}", self.base)).form(form);
        if let Some(session) = session {
            let mut id = reqwest::Url::parse("https://x").expect("Valid address");
            id.query_pairs_mut().append_pair("PHPSESSID", &session.id);
            request = request.header(reqwest::header::COOKIE, id.query().unwrap_or(""));
        }
        let response = request.send().context("Cannot connect to LastPass")?;
        ensure!(
            response.status().is_success(),
            "LastPass answered with an error ({})",
            response.status()
        );
        Ok(response)
    }

    fn key(&self) -> Result<Zeroizing<[u8; 32]>> {
        if self.iterations == 1 {
            let key = sha256(&[self.username.as_bytes(), self.password.as_bytes()]);
            return Ok(Zeroizing::new(key));
        }
        stretch(
            self.password.as_bytes(),
            self.username.as_bytes(),
            self.iterations,
        )
    }

    fn request(&self, extra: &[(&str, &str)]) -> Result<Answer> {
        let key = self.key()?;
        let hash = if self.iterations == 1 {
            let key = Zeroizing::new(hex(key.as_ref()));
            sha256(&[key.as_bytes(), self.password.as_bytes()])
        } else {
            *stretch(key.as_ref(), self.password.as_bytes(), 1)?
        };
        let hash = Zeroizing::new(hex(&hash));
        let iterations = self.iterations.to_string();
        let mut form = vec![
            ("method", "cli"),
            ("xml", "2"),
            ("username", &self.username),
            ("hash", &hash),
            ("iterations", &iterations),
            ("includeprivatekeyenc", "1"),
            ("outofbandsupported", "1"),
            ("uuid", &self.device),
            // With a code this trusts the device, so later imports need no second step.
            ("trustlabel", "Importer"),
        ];
        if let Some(fragment) = &self.fragment {
            form.push(("alpfragmentid", fragment));
            form.push(("calculatedfragmentid", fragment));
        }
        form.extend_from_slice(extra);
        let body = Zeroizing::new(self.post("login.php", &form, None)?.text()?);
        let unknown = "LastPass sent an unknown answer";
        let document = roxmltree::Document::parse(&body).ok().context(unknown)?;
        let root = document.root_element();
        let child = |name: &str| {
            root.children()
                .find(|node| node.has_tag_name(name))
                .filter(|_| root.has_tag_name("response"))
        };
        if let Some(ok) = child("ok")
            && let (Some(id), Some(token)) = (ok.attribute("sessionid"), ok.attribute("token"))
        {
            return Ok(Answer::Session(Session {
                id: Zeroizing::new(id.into()),
                token: Zeroizing::new(token.into()),
                private_key: Zeroizing::new(ok.attribute("privatekeyenc").unwrap_or("").into()),
            }));
        }
        let error = child("error").context(unknown)?;
        Ok(Answer::Error(
            error
                .attributes()
                .map(|attribute| (attribute.name().into(), attribute.value().into()))
                .collect(),
        ))
    }

    fn sign_in(&mut self, code_rejected: bool, dialog: &Dialog) -> Result<Attempt> {
        let count = self
            .post("iterations.php", &[("email", &self.username)], None)?
            .text()?;
        self.iterations = count
            .trim()
            .parse()
            .context("LastPass sent an invalid iteration count")?;
        let mut error = Vec::new();
        for _ in 0..3 {
            dialog.check()?;
            error = match self.request(&[])? {
                Answer::Session(session) => return Ok(Attempt::Done(session)),
                Answer::Error(error) => error,
            };
            // The account is in another region, or has another iteration count.
            if let Some(server) = attribute(&error, "server").filter(|name| !name.trim().is_empty())
            {
                let base = format!("https://{server}");
                ensure!(
                    reqwest::Url::parse(&base).is_ok_and(|url| {
                        url.host_str() == Some(&server.to_lowercase()) && url.path() == "/"
                    }),
                    "LastPass sent an invalid server address"
                );
                self.base = base;
            } else if let Some(count) = attribute(&error, "iterations") {
                self.iterations = count
                    .parse()
                    .context("LastPass sent an invalid iteration count")?;
            } else {
                break;
            }
        }
        let text = match attribute(&error, "cause") {
            Some("googleauthrequired") => {
                "Enter the code from your authenticator app for LastPass."
            }
            Some("microsoftauthrequired") => {
                "Enter the code from Microsoft Authenticator for LastPass."
            }
            Some("otprequired") => "Touch your YubiKey to enter its code.",
            Some("outofbandrequired") => return self.approve(&error, code_rejected, dialog),
            _ => return refusal(&error),
        };
        let prompt = Prompt::new("LastPass two-step login", text, Kind::Code);
        let code = dialog.text(prompt.rejected(code_rejected))?;
        match self.request(&[("otp", code.trim())])? {
            Answer::Session(session) => Ok(Attempt::Done(session)),
            Answer::Error(error) => refusal(&error),
        }
    }

    /// Waits for an approval on another device; a code from there works too.
    fn approve(
        &self,
        error: &[(String, String)],
        rejected: bool,
        dialog: &Dialog,
    ) -> Result<Attempt> {
        let text = match attribute(error, "outofbandtype") {
            Some("lastpassauth") => {
                "Approve the sign-in in LastPass Authenticator, or enter a code from it."
            }
            Some("duo") => "Approve the sign-in in Duo Mobile, or enter a code from it.",
            Some("salesforcehash") => {
                "Approve the sign-in in Salesforce Authenticator, or enter a code from it."
            }
            _ => bail!("This two-step login method of LastPass is not supported"),
        };
        dialog.show(Prompt::new("LastPass two-step login", text, Kind::Code).rejected(rejected));
        let stop = Arc::new(AtomicBool::new(false));
        let (sender, results) = channel();
        let attempt = |first: (&'static str, Zeroizing<String>)| {
            let (login, stop, sender) = (self.clone(), stop.clone(), sender.clone());
            std::thread::spawn(move || {
                // Nobody listens once the other way in was faster.
                let _ = sender.send(login.wait_for_approval(first, &stop));
            });
        };
        attempt(("outofbandrequest", Zeroizing::new("1".into())));
        let result = loop {
            if let Ok(result) = results.try_recv() {
                break result;
            }
            match dialog.poll(Duration::from_millis(200)) {
                Ok(Some(Reply::Text(code))) => {
                    attempt(("otp", Zeroizing::new(code.trim().to_owned())));
                }
                Ok(_) => {}
                Err(error) => break Err(error),
            }
        };
        stop.store(true, Ordering::Release);
        let _ = dialog.events.send(Event::Busy);
        result
    }

    /// LastPass answers after about ten seconds without an approval, and is then asked again.
    fn wait_for_approval(
        &self,
        first: (&'static str, Zeroizing<String>),
        stop: &AtomicBool,
    ) -> Result<Attempt> {
        let mut retry = String::new();
        while !stop.load(Ordering::Acquire) {
            let mut extra = vec![(first.0, first.1.as_str())];
            if !retry.is_empty() {
                extra.push(("outofbandretry", "1"));
                extra.push(("outofbandretryid", &retry));
            }
            match self.request(&extra)? {
                Answer::Session(session) => return Ok(Attempt::Done(session)),
                Answer::Error(error) if attribute(&error, "cause") == Some("outofbandrequired") => {
                    retry = attribute(&error, "retryid")
                        .context("LastPass sent an unknown answer")?
                        .into();
                }
                Answer::Error(error) => return refusal(&error),
            }
        }
        bail!("The import was canceled")
    }

    /// Items and the names of those that could not be read.
    fn accounts(
        &self,
        blob: &[u8],
        session: &Session,
        shared: bool,
    ) -> Result<(Import, Vec<String>)> {
        let key = self.key()?;
        let private_key = private_key(&session.private_key, key.as_ref())?;
        let open_folder = |chunk: &mut Reader| -> Result<(String, Bytes)> {
            let sealed = unhex(chunk.item()?)?;
            let private = private_key
                .as_ref()
                .context("The key for the shared folders of LastPass is missing")?;
            let opened = private
                .decrypt(rsa::Oaep::new::<sha1::Sha1>(), &sealed)
                .map(Zeroizing::new)
                .context("Cannot open a shared folder of LastPass")?;
            let key = unhex(&opened)?;
            let name = decrypt64(chunk.item()?, &key)?;
            Ok((name.to_string(), key))
        };
        let mut rows = Zeroizing::new(String::from(
            "url,username,password,totp,extra,name,grouping,fav\n",
        ));
        let mut skipped = Vec::new();
        // The shared folder of the items that follow; nothing inside when it cannot be opened.
        let mut folder: Option<Option<(String, Bytes)>> = None;
        let mut chunks = Reader(blob);
        let mut complete = false;
        let mut found = false;
        while !chunks.0.is_empty() {
            let kind = chunks.take(4)?;
            let mut chunk = Reader(chunks.item()?);
            complete = kind == b"ENDM" && chunk.0 == b"OK";
            match kind {
                b"SHAR" => {
                    let id = String::from_utf8_lossy(chunk.item()?).into_owned();
                    let opened = open_folder(&mut chunk).ok();
                    if opened.is_none() && shared {
                        skipped.push(id);
                    }
                    folder = Some(opened);
                }
                b"ACCT" => {
                    let place = match &folder {
                        None => None,
                        Some(Some(place)) if shared => Some(place),
                        Some(_) => continue,
                    };
                    let key = place.map_or(key.as_ref(), |(_, key)| key.as_slice());
                    match item(&mut chunk, key, place.map(|(name, _)| name.as_str()))? {
                        Entry::Folder => {}
                        Entry::Item(row) => {
                            found = true;
                            rows.push_str(&row);
                        }
                        Entry::Damaged(name) => skipped.push(name),
                    }
                }
                _ => {}
            }
        }
        ensure!(complete, DAMAGED);
        ensure!(
            found || !skipped.is_empty(),
            "Nothing was imported: the LastPass vault has no items"
        );
        let import = super::super::csv::lastpass(&super::super::Source {
            bytes: rows.as_bytes(),
            password: "",
            key_file: None,
        })?;
        Ok((import, skipped))
    }
}

struct Reader<'a>(&'a [u8]);
impl<'a> Reader<'a> {
    fn take(&mut self, length: usize) -> Result<&'a [u8]> {
        let (taken, rest) = self.0.split_at_checked(length).context(DAMAGED)?;
        self.0 = rest;
        Ok(taken)
    }

    /// Bytes after their length.
    fn item(&mut self) -> Result<&'a [u8]> {
        let length = u32::from_be_bytes(self.take(4)?.try_into().expect("Taken length"));
        self.take(length as usize)
    }
}

enum Entry {
    Folder,
    /// A row of a LastPass export.
    Item(Zeroizing<String>),
    /// A value cannot be decrypted. Holds the name of the item, or else its identifier.
    Damaged(String),
}

fn item(chunk: &mut Reader, key: &[u8], folder: Option<&str>) -> Result<Entry> {
    let mut parts = Vec::with_capacity(40);
    for _ in 0..40 {
        parts.push(chunk.item()?);
    }
    let damaged = std::cell::Cell::new(false);
    let plain = |index: usize| {
        decrypt(parts[index], key).unwrap_or_else(|_| {
            damaged.set(true);
            Zeroizing::default()
        })
    };
    let url = if parts[3].first() == Some(&b'!') {
        plain(3)
    } else {
        Zeroizing::new(String::from_utf8_lossy(&unhex(parts[3])?).into_owned())
    };
    if *url == "http://group" {
        return Ok(Entry::Folder);
    }
    let group = plain(2);
    let path = match (folder, group.trim().is_empty()) {
        (None, true) => String::new(),
        (None, false) => group.to_string(),
        (Some(folder), true) => folder.into(),
        (Some(folder), false) => format!("{folder}\\{}", group.as_str()),
    };
    let favorite = if parts[5] == b"1" { "1" } else { "0" };
    let mut row = Zeroizing::new(String::new());
    for value in [
        &url,
        &plain(7),
        &plain(8),
        &plain(39),
        &plain(4),
        &plain(1),
        &Zeroizing::new(path),
        &Zeroizing::new(favorite.into()),
    ] {
        if !row.is_empty() {
            row.push(',');
        }
        row.push('"');
        row.push_str(&value.replace('"', "\"\""));
        row.push('"');
    }
    row.push('\n');
    if damaged.get() {
        let name = plain(1);
        return Ok(Entry::Damaged(if name.trim().is_empty() {
            String::from_utf8_lossy(parts[0]).into_owned()
        } else {
            name.to_string()
        }));
    }
    Ok(Entry::Item(row))
}

fn cbc(data: &[u8], key: &[u8], iv: &[u8]) -> Result<Bytes> {
    cbc::Decryptor::<aes::Aes256>::new_from_slices(key, iv)
        .ok()
        .and_then(|cipher| cipher.decrypt_padded_vec_mut::<Pkcs7>(data).ok())
        .map(Zeroizing::new)
        .context("A value of the LastPass vault cannot be decrypted")
}

fn ecb(data: &[u8], key: &[u8]) -> Result<Bytes> {
    let failed = "A value of the LastPass vault cannot be decrypted";
    let cipher = aes::Aes256::new_from_slice(key).ok().context(failed)?;
    ensure!(data.len().is_multiple_of(16), failed);
    let mut data = Zeroizing::new(data.to_vec());
    for block in data.chunks_mut(16) {
        cipher.decrypt_block(aes::Block::from_mut_slice(block));
    }
    let padding = usize::from(*data.last().context(failed)?);
    let length = data.len().checked_sub(padding).context(failed)?;
    ensure!(
        (1..=16).contains(&padding)
            && data[length..]
                .iter()
                .all(|byte| usize::from(*byte) == padding),
        failed
    );
    data.truncate(length);
    Ok(data)
}

fn lossy(bytes: Bytes) -> Zeroizing<String> {
    Zeroizing::new(String::from_utf8_lossy(&bytes).into_owned())
}

fn decrypt(data: &[u8], key: &[u8]) -> Result<Zeroizing<String>> {
    match data {
        [] => Ok(Zeroizing::default()),
        [b'!', rest @ ..] if rest.len() % 16 == 0 && rest.len() >= 32 => {
            cbc(&rest[16..], key, &rest[..16]).map(lossy)
        }
        _ => ecb(data, key).map(lossy),
    }
}

/// The same in Base64: `!` + IV + `|` + data, or the data alone.
fn decrypt64(data: &[u8], key: &[u8]) -> Result<Zeroizing<String>> {
    let text = std::str::from_utf8(data).ok().context(DAMAGED)?;
    if text.is_empty() {
        return Ok(Zeroizing::default());
    }
    match text.strip_prefix('!') {
        Some(text) => {
            let (iv, data) = text.split_once('|').context(DAMAGED)?;
            cbc(&decode64(data)?, key, &decode64(iv)?).map(lossy)
        }
        None => ecb(&decode64(text)?, key).map(lossy),
    }
}

fn private_key(sealed: &str, key: &[u8]) -> Result<Option<rsa::RsaPrivateKey>> {
    if sealed.trim().is_empty() {
        return Ok(None);
    }
    let invalid = "LastPass sent an invalid private key";
    let opened = match sealed.strip_prefix('!') {
        Some(text) => {
            let (iv, data) = text.split_once('|').context(invalid)?;
            cbc(&decode64(data)?, key, &decode64(iv)?)?
        }
        // The older format uses the start of the key.
        None => cbc(&unhex(sealed.as_bytes())?, key, &key[..16])?,
    };
    let digits = opened
        .strip_prefix(b"LastPassPrivateKey<")
        .and_then(|text| text.strip_suffix(b">LastPassPrivateKey"))
        .context(invalid)?;
    rsa::RsaPrivateKey::from_pkcs8_der(&unhex(digits)?)
        .map(Some)
        .ok()
        .context(invalid)
}

/// Signs in with the identity provider of a company; its two key halves make the password.
fn single_sign_on(
    http: &Client,
    kind: &Value,
    dialog: &Dialog,
) -> Result<(Zeroizing<String>, String)> {
    const AZURE: i64 = 0;
    const GOOGLE: i64 = 3;
    const PING_ONE: i64 = 4;
    let provider = kind["Provider"].as_i64().unwrap_or(-1);
    let mut authority = text(kind, "OpenIDConnectAuthority");
    if provider == AZURE {
        // Some companies saved an address with a stray query.
        authority = authority.split("?app").next().unwrap_or(authority);
    }
    let authority = authority.replace("/.well-known/openid-configuration", "");
    let json = |request: reqwest::blocking::RequestBuilder| -> Result<Value> {
        let response = request
            .send()
            .context("Cannot connect to the identity provider")?;
        ensure!(
            response.status().is_success(),
            "The identity provider refused the sign-in ({})",
            response.status()
        );
        Ok(response.json()?)
    };
    let settings = json(http.get(format!(
        "{}/.well-known/openid-configuration",
        authority.trim_end_matches('/')
    )))?;
    let client_id = text(kind, "OpenIDConnectClientId");
    let (verifier, state, nonce) = (
        Zeroizing::new(encode64(random::<32>().as_ref())),
        encode64(random::<32>().as_ref()),
        encode64(random::<32>().as_ref()),
    );
    let scope = if provider == PING_ONE {
        "openid profile email lastpass"
    } else {
        "openid profile email"
    };
    let mut page = reqwest::Url::parse(text(&settings, "authorization_endpoint"))
        .context("The identity provider sent an invalid address")?;
    page.query_pairs_mut()
        .append_pair("client_id", client_id)
        .append_pair("redirect_uri", CALLBACK)
        .append_pair("response_type", "code")
        .append_pair("response_mode", "query")
        .append_pair("scope", scope)
        .append_pair("state", &state)
        .append_pair("nonce", &nonce)
        .append_pair("code_challenge", &encode64(&sha256(&[verifier.as_bytes()])))
        .append_pair("code_challenge_method", "S256");
    let answer = browser::sign_in("LastPass", page.as_str(), CALLBACK, dialog)?;
    ensure!(
        parameter(&answer, "state").is_some_and(|value| *value == state),
        "The answer belongs to another sign-in. Try again"
    );
    let code = parameter(&answer, "code").context("The identity provider refused the sign-in")?;
    let tokens = json(http.post(text(&settings, "token_endpoint")).form(&[
        ("grant_type", "authorization_code"),
        ("code", &code),
        ("redirect_uri", CALLBACK),
        ("client_id", client_id),
        ("code_verifier", &verifier),
    ]))?;
    let (id_token, access) = (text(&tokens, "id_token"), text(&tokens, "access_token"));
    let mut claims = claims(id_token)?;
    let audience = &claims["aud"];
    ensure!(
        claims["nonce"] == nonce.as_str()
            && (audience == client_id
                || audience
                    .as_array()
                    .is_some_and(|ids| ids.iter().any(|id| id == client_id))),
        "The answer belongs to another sign-in. Try again"
    );
    if let Some(address) = settings["userinfo_endpoint"].as_str() {
        let profile = json(http.get(address).bearer_auth(access))?;
        ensure!(
            profile["sub"] == claims["sub"],
            "The answer belongs to another sign-in. Try again"
        );
        if let (Some(claims), Value::Object(profile)) = (claims.as_object_mut(), profile) {
            claims.extend(profile);
        }
    }
    // Some providers keep the key as text whose characters are its bytes.
    let raw = |value: &Value| {
        value
            .as_str()
            .map(|key| Zeroizing::new(key.chars().map(|ch| ch as u8).collect::<Vec<_>>()))
    };
    let first = if let Some(key) = raw(&claims["LastPassK1"]) {
        Some(key)
    } else if provider == AZURE {
        let me = json(
            http.get("https://graph.microsoft.com/v1.0/me?$select=id,displayName,mail&$expand=extensions")
                .bearer_auth(access),
        )?;
        let key = me["extensions"][0]["LastPassK1"].as_str();
        key.map(decode64).transpose()?
    } else if provider == GOOGLE {
        google_key(http, access, &json)?
    } else {
        let claims = self::claims(access)?;
        if provider == PING_ONE {
            claims["LastPassK1"].as_str().map(decode64).transpose()?
        } else {
            raw(&claims["LastPassK1"])
        }
    }
    .context("The identity provider did not send the LastPass key")?;
    let answer = json(
        http.post(format!(
            "{}/federatedlogin/api/v1/getkey",
            text(kind, "IdentityProviderURL").trim_end_matches('/')
        ))
        .json(&serde_json::json!({"company_id":kind["CompanyId"],"id_token":id_token})),
    )?;
    let missing = "LastPass did not send the key of the company";
    let second = decode64(answer["k2"].as_str().context(missing)?)?;
    let fragment = answer["fragment_id"].as_str().context(missing)?;
    ensure!(first.len() == second.len(), missing);
    let joined: Bytes = Zeroizing::new(
        first
            .iter()
            .zip(second.iter())
            .map(|(a, b)| a ^ b)
            .collect(),
    );
    let password = base64::engine::general_purpose::STANDARD.encode(sha256(&[&joined]));
    Ok((Zeroizing::new(password), fragment.into()))
}

fn google_key(
    http: &Client,
    access: &str,
    json: &impl Fn(reqwest::blocking::RequestBuilder) -> Result<Value>,
) -> Result<Option<Bytes>> {
    let files = json(
        http.get("https://content.googleapis.com/drive/v3/files?pageSize=1&q=name%20%3D%20%27k1.lp%27&spaces=appDataFolder&fields=nextPageToken%2C%20files(id%2C%20name)")
            .bearer_auth(access),
    )?;
    let file = &files["files"][0];
    let Some(id) = file["id"].as_str().filter(|_| file["name"] == "k1.lp") else {
        return Ok(None);
    };
    let mut address = reqwest::Url::parse("https://www.googleapis.com/drive/v3/files")?;
    address.path_segments_mut().expect("Web address").push(id);
    let response = http
        .get(address)
        .query(&[("alt", "media")])
        .bearer_auth(access)
        .send()?
        .error_for_status()?;
    decode64(&Zeroizing::new(response.text()?)).map(Some)
}

/// The content of a token that came straight from its issuer.
fn claims(token: &str) -> Result<Value> {
    let part = token
        .split('.')
        .nth(1)
        .context("The identity provider sent an invalid token")?;
    Ok(serde_json::from_slice(&decode64(part)?)?)
}
