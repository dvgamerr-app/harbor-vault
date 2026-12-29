//! Reads exports of other password managers and rewrites them as a Bitwarden JSON export.
//! The mapping follows Bitwarden's own importers; errors never include file contents.
mod csv;
mod json;
mod kdbx;
mod onepassword;
pub mod online;
mod xml;

use crate::{search::whitespace, vault_transfer::Json};
use anyhow::{Context, Result, ensure};
use regex::Regex;
use serde_json::{Value, json};
use std::sync::LazyLock;
use zeroize::{Zeroize, ZeroizeOnDrop, Zeroizing};

/// An export file with what opens it.
pub struct Source<'a> {
    pub bytes: &'a [u8],
    pub password: &'a str,
    pub key_file: Option<&'a [u8]>,
}
impl Source<'_> {
    fn text(&self) -> Result<&str> {
        let text = std::str::from_utf8(self.bytes)
            .map_err(|_| anyhow::anyhow!("The import file is not UTF-8 text"))?;
        Ok(text.trim_start_matches('\u{feff}'))
    }

    fn json(&self) -> Result<Json> {
        parse_json(self.text()?)
    }

    /// The text of a named entry when the file is a ZIP archive, otherwise the file itself.
    fn entry(&self, name: &str) -> Result<Zeroizing<Vec<u8>>> {
        use std::io::Read;
        if !self.bytes.starts_with(b"PK") {
            return Ok(Zeroizing::new(self.bytes.to_vec()));
        }
        let mut archive = zip::ZipArchive::new(std::io::Cursor::new(self.bytes))
            .context("Cannot open the import archive")?;
        let entry = archive
            .by_name(name)
            .with_context(|| format!("The archive has no {name}"))?;
        let limit = crate::vault_transfer::MAX_BYTES as u64;
        let mut bytes = Zeroizing::new(Vec::new());
        entry.take(limit + 1).read_to_end(&mut bytes)?;
        ensure!(bytes.len() as u64 <= limit, "Import exceeds 32 MiB");
        Ok(bytes)
    }
}

fn parse_json(text: &str) -> Result<Json> {
    Ok(Json(serde_json::from_str(text).map_err(|_| {
        anyhow::anyhow!("Data is not formatted correctly. Check the import file and try again")
    })?))
}

pub struct Program {
    pub name: &'static str,
    pub extensions: &'static str,
    /// The file is encrypted with a password and possibly a key file.
    pub encrypted: bool,
    read: fn(&Source) -> Result<Import>,
}

const fn program(
    name: &'static str,
    extensions: &'static str,
    read: fn(&Source) -> Result<Import>,
) -> Program {
    Program {
        name,
        extensions,
        encrypted: false,
        read,
    }
}

/// Every program whose exports can be read, in the order they are offered.
pub static PROGRAMS: &[Program] = &[
    program("Chrome (csv)", "csv", csv::chrome),
    program("Dashlane (csv)", "csv", csv::dashlane),
    program("Firefox (csv)", "csv", csv::firefox),
    program("KeePass 2 (xml)", "xml", xml::keepass2),
    program("Keeper (csv)", "csv", csv::keeper),
    program("Keeper (json)", "json", json::keeper),
    program("LastPass (csv/html)", "csv or html", csv::lastpass),
    program("Safari and macOS (csv)", "csv", csv::safari),
    program("1Password (1pux/json)", "1pux or json", onepassword::pux),
    Program {
        name: "KeePass (kdbx)",
        extensions: "kdbx",
        encrypted: true,
        read: kdbx::read,
    },
    program("KeePassX (csv)", "csv", csv::keepassx),
    program("1Password (1pif)", "1pif", onepassword::pif),
    program(
        "1Password 6 and 7 Windows (csv)",
        "csv",
        onepassword::windows_csv,
    ),
    program("1Password 6 and 7 Mac (csv)", "csv", onepassword::mac_csv),
    program("Dashlane (json)", "json", json::dashlane),
    program("RoboForm (csv)", "csv", csv::roboform),
    program("Enpass (csv)", "csv", csv::enpass),
    program("Enpass (json)", "json", json::enpass),
    program("ProtonPass (zip/json)", "zip or json", json::protonpass),
    program("SafeInCloud (xml)", "xml", xml::safeincloud),
    program("Password Safe - pwsafe.org (xml)", "xml", xml::pwsafe),
    program("Sticky Password (xml)", "xml", xml::stickypassword),
    program("mSecure (csv)", "csv", csv::msecure),
    program("True Key (csv)", "csv", csv::truekey),
    program("Password Boss (json)", "json", json::passwordboss),
    program("Zoho Vault (csv)", "csv", csv::zohovault),
    program("SplashID (csv)", "csv", csv::splashid),
    program("Password Dragon (xml)", "xml", xml::passworddragon),
    program("Padlock (csv)", "csv", csv::padlock),
    program("Passbolt (csv)", "csv", csv::lastpass),
    program("Clipperz (html)", "html", json::clipperz),
    program("Avira (csv)", "csv", csv::avira),
    program("SaferPass (csv)", "csv", csv::saferpass),
    program("Universal Password Manager (csv)", "csv", csv::upm),
    program("Ascendo DataVault (csv)", "csv", csv::ascendo),
    program("Meldium (csv)", "csv", csv::meldium),
    program("PassKeep (csv)", "csv", csv::passkeep),
    program("Arc (csv)", "csv", csv::arc),
    program("Edge (csv)", "csv", csv::chrome),
    program("Opera (csv)", "csv", csv::chrome),
    program("Vivaldi (csv)", "csv", csv::chrome),
    program("Brave (csv)", "csv", csv::chrome),
    program("GNOME/Seahorse (json)", "json", json::gnome),
    program("Blur (csv)", "csv", csv::blur),
    program("Password Agent (csv)", "csv", csv::passwordagent),
    program("Passpack (csv)", "csv", csv::passpack),
    program("Passman (json)", "json", json::passman),
    program("Avast Passwords (csv)", "csv", csv::avast),
    program("Avast Passwords (json)", "json", json::avast),
    program("F-Secure KEY (fsk)", "fsk", json::fsecure),
    program("Kaspersky Password Manager (txt)", "txt", csv::kaspersky),
    program("RememBear (csv)", "csv", csv::remembear),
    program("PasswordWallet (txt)", "txt", csv::passwordwallet),
    program("Myki (csv)", "csv", csv::myki),
    program("SecureSafe (csv)", "csv", csv::securesafe),
    program("LogMeOnce (csv)", "csv", csv::logmeonce),
    program("BlackBerry Password Keeper (csv)", "csv", csv::blackberry),
    program("Buttercup (csv)", "csv", csv::buttercup),
    program("Codebook (csv)", "csv", csv::codebook),
    program("Encryptr (csv)", "csv", csv::encryptr),
    program("Yoti (csv)", "csv", csv::yoti),
    program("Nordpass (csv)", "csv", csv::nordpass),
    program("Psono (json)", "json", json::psono),
    program("Passky (json)", "json", json::passky),
    program("Password XP (csv)", "csv", csv::passwordxp),
    program("Netwrix Password Secure (csv)", "csv", csv::netwrix),
    program("Password Depot 17 (xml)", "xml", xml::passworddepot),
    program("Delinea (xml)", "xml", xml::delinea),
    program("Delinea (csv)", "csv", csv::delinea),
];

impl Program {
    /// Rewrites the file as an unencrypted Bitwarden JSON export. A local vault has no
    /// master password reprompt, so `reprompt` tells whether to keep that setting.
    ///
    /// # Errors
    /// Reports files of another format, wrong passwords and files without items.
    pub fn convert(&self, source: &Source, reprompt: bool) -> Result<Zeroizing<Vec<u8>>> {
        ensure!(
            source.bytes.len() <= crate::vault_transfer::MAX_BYTES,
            "Import exceeds the supported size"
        );
        let mut import = (self.read)(source)?;
        if !reprompt {
            for item in import.items.0.as_array_mut().expect("Initialized items") {
                item["reprompt"] = 0.into();
            }
        }
        let items = import.items.0.as_array().expect("Initialized items");
        ensure!(
            !items.is_empty() || !import.folders.is_empty(),
            "Nothing was imported: the file has no items"
        );
        // A file of another format still gives rows, but none of them has any content.
        let bad = |row: &Value| {
            row["type"] == 1
                && row["name"] == "--"
                && row["notes"].is_null()
                && row["login"]["password"].is_null()
        };
        ensure!(
            items.is_empty()
                || ![0, items.len() / 2, items.len() - 1]
                    .iter()
                    .all(|index| bad(&items[*index])),
            "Data is not formatted correctly. Check the import file and its format"
        );
        finish(import)
    }
}

/// The Bitwarden JSON export with the items.
fn finish(mut import: Import) -> Result<Zeroizing<Vec<u8>>> {
    let folders: Vec<_> = import
        .folders
        .iter()
        .map(|name| json!({"id":name,"name":name}))
        .collect();
    let mut document = Json(json!({"encrypted":false,"folders":folders}));
    document.0["items"] = import.items.0.take();
    Ok(Zeroizing::new(serde_json::to_vec(&document.0)?))
}

/// Folder levels that are kept; every level is stored with its whole path.
const MAX_DEPTH: usize = 64;

const TEXT: u8 = 0;
const HIDDEN: u8 = 1;
const BOOLEAN: u8 = 2;

const LOGIN: u8 = 1;
const SECURE_NOTE: u8 = 2;
const CARD: u8 = 3;
const IDENTITY: u8 = 4;
const SSH: u8 = 5;

struct Import {
    folders: Vec<String>,
    items: Json,
}
impl Import {
    fn new() -> Self {
        Self {
            folders: Vec::new(),
            items: Json(json!([])),
        }
    }

    /// Adds a folder with its parents and returns its name; a blank name is no folder.
    fn folder(&mut self, name: &str) -> String {
        let name = name
            .replace('\\', "/")
            .chars()
            .filter(|ch| !ch.is_control())
            .collect::<String>()
            .split('/')
            .map(|part| part.trim_matches(whitespace))
            .filter(|part| !part.is_empty())
            .take(MAX_DEPTH)
            .collect::<Vec<_>>()
            .join("/");
        if name.is_empty() {
            return name;
        }
        let mut path = name.as_str();
        loop {
            if !self.folders.iter().any(|folder| folder == path) {
                self.folders.push(path.to_owned());
            }
            let Some((parent, _)) = path.rsplit_once('/') else {
                break;
            };
            path = parent;
        }
        name
    }

    fn add(&mut self, mut draft: Draft) {
        let row = draft.take();
        self.items
            .0
            .as_array_mut()
            .expect("Initialized items")
            .push(row);
    }
}

/// One item while its fields are collected.
#[derive(Default, Zeroize, ZeroizeOnDrop)]
struct Draft {
    kind: u8,
    name: String,
    notes: String,
    folder: String,
    favorite: bool,
    reprompt: bool,
    archived: bool,
    username: String,
    password: String,
    totp: String,
    uris: Vec<String>,
    /// Card or identity values, by their Bitwarden names.
    details: Vec<(String, String)>,
    /// Name, value and type.
    fields: Vec<(String, String, u8)>,
    ssh_key: String,
    /// Password and the time it was last used, in milliseconds.
    history: Vec<(String, i64)>,
}
impl Draft {
    fn new(name: &str) -> Self {
        Self::of(LOGIN, name)
    }

    fn of(kind: u8, name: &str) -> Self {
        let mut draft = Self::default();
        draft.kind = kind;
        draft.name = name.into();
        draft
    }

    fn login(name: &str, uri: &str, username: &str, password: &str) -> Self {
        let mut draft = Self::new(name);
        draft.uri(uri);
        draft.username = or_empty(username);
        draft.password = or_empty(password);
        draft
    }

    fn uri(&mut self, uri: &str) {
        let uri = uri.trim_matches(whitespace);
        if uri.is_empty() {
            return;
        }
        let mut uri = if !uri.contains("://") && uri.contains('.') {
            format!("http://{uri}")
        } else {
            uri.to_owned()
        };
        if let Some((end, _)) = uri.char_indices().nth(1000) {
            uri.truncate(end);
        }
        self.uris.push(uri);
    }

    fn detail(&self, key: &str) -> &str {
        self.details
            .iter()
            .find(|(name, _)| name == key)
            .map_or("", |(_, value)| value)
    }

    fn set(&mut self, key: &str, value: &str) {
        self.details.retain(|(name, _)| name != key);
        if !blank(value) {
            self.details.push((key.into(), value.into()));
        }
    }

    /// Fills a detail that is still empty; tells whether it did.
    fn fill(&mut self, key: &str, value: &str) -> bool {
        let empty = self.detail(key).is_empty();
        if empty {
            self.set(key, value);
        }
        empty
    }

    fn card_number(&mut self, number: &str) {
        self.set("number", number);
        self.set("brand", brand(number));
    }

    /// Reads `MM/YY` or `MM/YYYY`; tells whether it was one.
    fn expiration(&mut self, text: &str) -> bool {
        static FORMAT: LazyLock<Regex> =
            LazyLock::new(|| Regex::new(r"^0?([1-9]|1[0-2])/([12][0-9])?([0-9]{2})$").unwrap());
        let text: String = text.chars().filter(|ch| !ch.is_whitespace()).collect();
        let Some(parts) = FORMAT.captures(&text) else {
            return false;
        };
        self.set("expMonth", &parts[1]);
        let century = parts.get(2).map_or("20", |century| century.as_str());
        self.set("expYear", &format!("{century}{}", &parts[3]));
        true
    }

    fn full_name(&mut self, name: &str) {
        let parts: Vec<_> = name.trim().split(' ').collect();
        self.set("firstName", parts[0]);
        match parts.as_slice() {
            [_] => {}
            [_, last] => self.set("lastName", last),
            [_, middle, last @ ..] => {
                self.set("middleName", middle);
                self.set("lastName", &last.join(" "));
            }
            [] => unreachable!("Splitting always gives a part"),
        }
    }

    /// Adds to the notes, which can already hold values that did not fit in a field.
    fn note(&mut self, text: &str) {
        if !self.notes.is_empty() && !self.notes.ends_with('\n') {
            self.notes.push('\n');
        }
        self.notes.push_str(text);
    }

    /// A custom field, or a line of the notes when the value does not fit in one.
    fn field(&mut self, name: &str, value: &str, kind: u8) {
        if blank(value) {
            return;
        }
        let name = if blank(name) { "" } else { name };
        if value.encode_utf16().count() > 200 || value.trim().contains(['\r', '\n']) {
            let value = Zeroizing::new(lines(value));
            self.note(name);
            self.notes.push_str(": ");
            self.notes.push_str(&value);
            self.notes.push('\n');
        } else {
            self.fields.push((name.into(), value.into(), kind));
        }
    }

    /// A custom field whatever its length.
    fn whole_field(&mut self, name: &str, value: &str, kind: u8) {
        if !blank(value) {
            self.fields.push((name.into(), value.into(), kind));
        }
    }

    fn text(&mut self, name: &str, value: &str) {
        self.field(name, value, TEXT);
    }

    fn note_if_empty(&mut self) {
        if self.kind == LOGIN
            && self.username.is_empty()
            && self.password.is_empty()
            && self.uris.is_empty()
        {
            // An authenticator key alone still needs a login to live in.
            if self.totp.is_empty() {
                self.kind = SECURE_NOTE;
            }
        }
    }

    /// Turns the item into an SSH key; an unusable key stays a note with the key text.
    fn ssh(&mut self, private: &str, passphrase: &str) {
        match crate::ssh_keys::import(private, Some(passphrase)) {
            Ok(key) => {
                self.kind = SSH;
                self.ssh_key = key.to_string();
            }
            Err(_) => {
                self.kind = SECURE_NOTE;
                self.whole_field("Private key", private, HIDDEN);
                self.whole_field("Passphrase", passphrase, HIDDEN);
            }
        }
    }

    /// Keeps the five newest passwords; times may be in seconds or milliseconds.
    /// A time that no date can show becomes the nearest one, so its password is kept.
    fn password_history(&mut self, rows: &Value, password: &str, time: &str) {
        for row in list(rows) {
            let Some(at) = row[time].as_i64() else {
                continue;
            };
            let value = Zeroizing::new(string(&row[password]));
            if !blank(&value) {
                let at = if at >= 1_000_000_000_000 {
                    at
                } else {
                    at.saturating_mul(1000)
                };
                let at = at.clamp(0, 253_402_300_799_999);
                self.history.push((value.to_string(), at));
            }
        }
        self.history.sort_by_key(|(_, at)| std::cmp::Reverse(*at));
        self.history.truncate(5);
    }

    fn take(&mut self) -> Value {
        let or_null = |text: &str| {
            if blank(text) {
                Value::Null
            } else {
                Value::String(text.into())
            }
        };
        let fields: Vec<_> = self
            .fields
            .iter()
            .map(|(name, value, kind)| json!({"name":name,"value":value,"type":kind}))
            .collect();
        let mut row = json!({
            "type": self.kind,
            "name": if blank(&self.name) {"--"} else {self.name.trim()},
            "notes": or_null(self.notes.trim_end()),
            "favorite": self.favorite,
            "reprompt": i32::from(self.reprompt),
            "folderId": or_null(&self.folder),
            "fields": fields,
        });
        if self.archived {
            row["archivedDate"] = iso(chrono::Utc::now()).into();
        }
        let history: Vec<_> = self
            .history
            .iter()
            .filter_map(|(password, at)| {
                let at = chrono::DateTime::from_timestamp_millis(*at)?;
                Some(json!({"password":password,"lastUsedDate":iso(at)}))
            })
            .collect();
        if !history.is_empty() {
            row["passwordHistory"] = history.into();
        }
        match self.kind {
            LOGIN => {
                let uris: Vec<_> = self
                    .uris
                    .iter()
                    .map(|uri| json!({"uri":uri,"match":null}))
                    .collect();
                row["login"] = json!({"username":or_null(&self.username),"password":or_null(&self.password),"totp":or_null(&self.totp),"uris":uris});
            }
            SECURE_NOTE => row["secureNote"] = json!({"type":0}),
            SSH => {
                let public = crate::agent::public_metadata(&self.ssh_key, &self.name)
                    .expect("Key checked when it was read");
                row["sshKey"] = json!({"privateKey":self.ssh_key,"publicKey":public.public_key,"keyFingerprint":public.fingerprint});
            }
            kind => {
                let details = self
                    .details
                    .iter()
                    .map(|(key, value)| (key.clone(), Value::String(value.clone())))
                    .collect::<serde_json::Map<_, _>>();
                row[if kind == CARD { "card" } else { "identity" }] = details.into();
            }
        }
        row
    }
}

fn iso(at: chrono::DateTime<chrono::Utc>) -> String {
    at.to_rfc3339_opts(chrono::SecondsFormat::Millis, true)
}

fn blank(text: &str) -> bool {
    text.trim_matches(whitespace).is_empty()
}

fn or_empty(text: &str) -> String {
    if blank(text) {
        String::new()
    } else {
        text.into()
    }
}

/// The first text that is not blank.
fn first<'a>(texts: &[&'a str]) -> &'a str {
    texts
        .iter()
        .find(|text| !blank(text))
        .copied()
        .unwrap_or("")
}

fn lines(text: &str) -> String {
    text.replace("\r\n", "\n").replace('\r', "\n")
}

/// A JSON value as text; missing values are empty.
fn string(value: &Value) -> String {
    match value {
        Value::Null => String::new(),
        Value::String(text) => text.clone(),
        value => value.to_string(),
    }
}

fn list(value: &Value) -> &[Value] {
    value.as_array().map_or(&[], Vec::as_slice)
}

/// The host of a web address without `www.`.
fn host(uri: &str) -> String {
    let uri = uri.trim();
    if uri.is_empty() {
        return String::new();
    }
    let address = if uri.contains("://") {
        uri.to_owned()
    } else {
        format!("http://{uri}")
    };
    let host = reqwest::Url::parse(&address)
        .ok()
        .and_then(|url| url.host_str().map(str::to_owned))
        .unwrap_or_default();
    host.strip_prefix("www.").unwrap_or(&host).to_owned()
}

fn brand(number: &str) -> &'static str {
    static BRANDS: LazyLock<Vec<(Regex, &str)>> = LazyLock::new(|| {
        [
            ("^4", "Visa"),
            (
                "^(5[1-5][0-9]{14}|2(22[1-9][0-9]{12}|2[3-9][0-9]{13}|[3-6][0-9]{14}|7[0-1][0-9]{13}|720[0-9]{12}))$",
                "Mastercard",
            ),
            ("^3[47]", "Amex"),
            (
                "^(6011|622(12[6-9]|1[3-9][0-9]|[2-8][0-9]{2}|9[0-1][0-9]|92[0-5]|64[4-9])|65)",
                "Discover",
            ),
            ("^(36|30[0-5])", "Diners Club"),
            ("^35(2[89]|[3-8][0-9])", "JCB"),
        ]
        .map(|(pattern, brand)| (Regex::new(pattern).unwrap(), brand))
        .into()
    });
    BRANDS
        .iter()
        .find(|(pattern, _)| pattern.is_match(number))
        .map_or("", |(_, brand)| brand)
}

/// The month and year of a date in one of the formats that exports use.
fn month_year(text: &str) -> Option<(String, String)> {
    use chrono::{Datelike, NaiveDate};
    let text = text.trim();
    let day = text.get(..10).unwrap_or(text);
    let date = ["%Y-%m-%d", "%m/%d/%Y", "%Y/%m/%d"]
        .iter()
        .find_map(|format| NaiveDate::parse_from_str(day, format).ok())
        .or_else(|| NaiveDate::parse_from_str(text, "%m/%d/%Y").ok())?;
    let year = match date.year() {
        year @ 0..100 => 2000 + year,
        year => year,
    };
    Some((date.month().to_string(), year.to_string()))
}

/// A Unix time in seconds as text, like a browser prints it.
fn utc_date(seconds: i64) -> String {
    chrono::DateTime::from_timestamp(seconds, 0)
        .map(|at| at.format("%a, %d %b %Y %H:%M:%S GMT").to_string())
        .unwrap_or_default()
}

/// The text of the first HTML element of this name, with its character references decoded.
fn html_text(html: &str, element: &str) -> Result<Zeroizing<String>> {
    static REFERENCE: LazyLock<Regex> =
        LazyLock::new(|| Regex::new("&(#x[0-9a-fA-F]+|#[0-9]+|[a-z]+);").unwrap());
    let missing = || format!("The file has no {element} element");
    let start = Regex::new(&format!("(?i)<{element}(\\s[^>]*)?>"))?
        .find(html)
        .with_context(missing)?
        .end();
    let end = Regex::new(&format!("(?i)</{element}"))?
        .find_at(html, start)
        .with_context(missing)?
        .start();
    let decoded = REFERENCE.replace_all(&html[start..end], |found: &regex::Captures| {
        let code = |digits: &str, radix| {
            u32::from_str_radix(digits, radix)
                .ok()
                .and_then(char::from_u32)
                .map(String::from)
        };
        let decoded = match &found[1] {
            "amp" => Some("&".into()),
            "lt" => Some("<".into()),
            "gt" => Some(">".into()),
            "quot" => Some("\"".into()),
            "apos" => Some("'".into()),
            "nbsp" => Some("\u{a0}".into()),
            name => match name.strip_prefix("#x") {
                Some(digits) => code(digits, 16),
                None => name.strip_prefix('#').and_then(|digits| code(digits, 10)),
            },
        };
        decoded.unwrap_or_else(|| found[0].to_owned())
    });
    Ok(Zeroizing::new(decoded.into_owned()))
}

const PASSWORD_NAMES: &[&str] = &[
    "password",
    "pass word",
    "passphrase",
    "pass phrase",
    "pass",
    "code",
    "code word",
    "codeword",
    "secret",
    "secret word",
    "personpwd",
    "key",
    "keyword",
    "key word",
    "keyphrase",
    "key phrase",
    "form_pw",
    "wppassword",
    "pin",
    "pwd",
    "pw",
    "pword",
    "passwd",
    "p",
    "serial",
    "serial#",
    "license key",
    "reg #",
    "passwort",
];
const USERNAME_NAMES: &[&str] = &[
    "user",
    "name",
    "user name",
    "username",
    "login name",
    "email",
    "e-mail",
    "id",
    "userid",
    "user id",
    "login",
    "form_loginname",
    "wpname",
    "mail",
    "loginid",
    "login id",
    "log",
    "personlogin",
    "first name",
    "last name",
    "card#",
    "account #",
    "member",
    "member #",
    "nom",
    "benutzername",
];
const URI_NAMES: &[&str] = &[
    "url",
    "hyper link",
    "hyperlink",
    "link",
    "host",
    "hostname",
    "host name",
    "server",
    "address",
    "hyper ref",
    "href",
    "web",
    "website",
    "web site",
    "site",
    "web-site",
    "uri",
    "ort",
    "adresse",
];
