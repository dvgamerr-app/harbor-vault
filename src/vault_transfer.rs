//! Personal Bitwarden export conversion; plaintext is never persisted by this module.
use crate::{
    custom_fields::{Field, FieldType},
    structured::Details,
    vault::{self, Contents, Item, Kind, LoginUri},
};
use anyhow::{Context, Result, bail, ensure};
use serde_json::{Map, Value, json};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, HashSet};
use zeroize::{Zeroize, Zeroizing};

pub const MAX_BYTES: usize = 32 * 1024 * 1024;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TransferSummary {
    pub items: usize,
    pub folders: usize,
    pub excluded: usize,
    /// Files carried by a ZIP archive; zero for every other format.
    pub attachments: usize,
}

pub(crate) struct ExportData {
    pub bytes: Zeroizing<Vec<u8>>,
    pub summary: TransferSummary,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum TransferFormat {
    #[default]
    Json,
    Csv,
    PasswordProtectedJson,
}
// Keep the public export name while imports share the same two file formats.
pub use TransferFormat as ExportFormat;
impl TransferFormat {
    pub fn extension(self) -> &'static str {
        match self {
            Self::Json => "json",
            Self::Csv => "csv",
            Self::PasswordProtectedJson => "json",
        }
    }

    pub fn includes(self, item: &Item) -> bool {
        // Bitwarden files have no place for this app's own passkeys.
        !item.trash
            && item.kind != Kind::Passkey
            && (self != Self::Csv || matches!(item.kind, Kind::Login | Kind::Note))
    }
}

/// Bounds the whole archive, both on disk and after decompression.
pub(crate) const MAX_ZIP_BYTES: u64 = 1024 * 1024 * 1024;
const MAX_ZIP_ENTRIES: usize = 10_000;

/// Makes one attachment name a single portable path segment.
pub(crate) fn safe_entry_name(name: &str) -> String {
    let safe: String = name
        .chars()
        .map(|ch| {
            if ch.is_control() || r#"/\<>:"|?*"#.contains(ch) {
                '_'
            } else {
                ch
            }
        })
        .collect();
    if safe.trim_matches(['.', ' ']).is_empty() {
        "attachment".into()
    } else {
        safe
    }
}

/// A checked Bitwarden ZIP: `data.json` plus `attachments/<cipher id>/<file name>`.
pub(crate) struct Archive {
    zip: zip::ZipArchive<std::fs::File>,
    /// Entry index and file name, by the cipher ID used in `data.json`.
    pub files: BTreeMap<String, Vec<(usize, String)>>,
}

impl Archive {
    pub fn open(path: &std::path::Path) -> Result<(Self, Json)> {
        let file = std::fs::File::open(path).context("Cannot open the ZIP archive")?;
        ensure!(
            file.metadata()?.len() <= MAX_ZIP_BYTES,
            "ZIP archive exceeds 1 GiB"
        );
        let mut zip = zip::ZipArchive::new(file).context("Invalid ZIP archive")?;
        ensure!(
            zip.len() <= MAX_ZIP_ENTRIES,
            "ZIP archive has too many entries"
        );
        let mut data = None;
        let mut files: BTreeMap<String, Vec<(usize, String)>> = BTreeMap::new();
        let mut total = 0_u64;
        for index in 0..zip.len() {
            let entry = zip.by_index_raw(index).context("Invalid ZIP entry")?;
            if entry.is_dir() {
                continue;
            }
            total = total.saturating_add(entry.size());
            ensure!(total <= MAX_ZIP_BYTES, "ZIP contents exceed 1 GiB");
            let name = entry
                .name()
                .context("ZIP entry name is not UTF-8")?
                .into_owned();
            if name == "data.json" {
                data = Some(index);
                continue;
            }
            let (id, file) = name
                .strip_prefix("attachments/")
                .and_then(|rest| rest.split_once('/'))
                .filter(|(id, file)| safe_entry_name(id) == *id && !file.contains(['/', '\\']))
                .context("Unexpected or unsafe ZIP entry name; nothing was imported")?;
            files
                .entry(id.to_owned())
                .or_default()
                .push((index, safe_entry_name(file)));
        }
        let mut archive = Self { zip, files };
        let data = archive.read(data.context("ZIP archive has no data.json")?, MAX_BYTES)?;
        let document =
            Json(serde_json::from_slice(&data).map_err(|_| anyhow::anyhow!("Invalid data.json"))?);
        let ids: HashSet<_> = array(&document.0, "items")?
            .iter()
            .filter_map(|row| row["id"].as_str())
            .collect();
        ensure!(
            archive.files.keys().all(|id| ids.contains(id.as_str())),
            "ZIP attachments must be stored under the ID of an item in data.json; nothing was imported"
        );
        Ok((archive, document))
    }

    /// Decompresses one entry, never trusting the size declared by its header.
    pub fn read(&mut self, index: usize, limit: usize) -> Result<Zeroizing<Vec<u8>>> {
        use std::io::Read;
        let entry = self.zip.by_index(index).context("Cannot read ZIP entry")?;
        ensure!(entry.size() <= limit as u64, "ZIP entry is too large");
        let mut bytes = Zeroizing::new(Vec::with_capacity(entry.size() as usize));
        entry
            .take(limit as u64 + 1)
            .read_to_end(&mut bytes)
            .context("Corrupt ZIP entry")?;
        ensure!(bytes.len() <= limit, "ZIP entry is too large");
        Ok(bytes)
    }
}

/// A single-use gate makes cancellation and the start of storage mutation mutually exclusive.
#[derive(Default)]
pub struct TransferControl {
    phase: std::sync::atomic::AtomicU8,
    upload_progress: UploadProgress,
    session_locked: std::sync::atomic::AtomicBool,
}

#[derive(Clone, Default)]
pub(crate) struct UploadProgress(std::sync::Arc<std::sync::atomic::AtomicU8>);
impl UploadProgress {
    pub(crate) fn set(&self, percent: u8) {
        self.0
            .store(percent.min(100) + 1, std::sync::atomic::Ordering::Relaxed);
    }
}
#[derive(Debug)]
pub struct TransferCancelled;
impl std::fmt::Display for TransferCancelled {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("File operation cancelled")
    }
}
impl std::error::Error for TransferCancelled {}
impl TransferControl {
    /// Marks explicit session Lock independently of a refused post-commit cancellation.
    pub fn lock_session(&self) {
        self.session_locked
            .store(true, std::sync::atomic::Ordering::Release);
    }
    pub(crate) fn is_session_locked(&self) -> bool {
        self.session_locked
            .load(std::sync::atomic::Ordering::Acquire)
    }
    /// Ciphertext bytes consumed by the transport; success still requires server Sync.
    pub fn upload_progress(&self) -> Option<u8> {
        self.upload_progress
            .0
            .load(std::sync::atomic::Ordering::Relaxed)
            .checked_sub(1)
    }
    pub(crate) fn upload_progress_handle(&self) -> UploadProgress {
        self.upload_progress.clone()
    }
    pub fn cancel(&self) -> bool {
        use std::sync::atomic::Ordering;
        self.phase
            .compare_exchange(
                TRANSFER_PENDING,
                TRANSFER_CANCELLED,
                Ordering::AcqRel,
                Ordering::Acquire,
            )
            .is_ok()
            || self.phase.load(Ordering::Acquire) == TRANSFER_CANCELLED
    }
    pub fn is_committed(&self) -> bool {
        self.phase.load(std::sync::atomic::Ordering::Acquire) == TRANSFER_COMMITTED
    }
    pub fn check(&self) -> Result<()> {
        if self.phase.load(std::sync::atomic::Ordering::Acquire) == TRANSFER_CANCELLED {
            return Err(TransferCancelled.into());
        }
        Ok(())
    }
    pub(crate) fn begin_commit(&self) -> Result<()> {
        use std::sync::atomic::Ordering;
        self.phase
            .compare_exchange(
                TRANSFER_PENDING,
                TRANSFER_COMMITTED,
                Ordering::AcqRel,
                Ordering::Acquire,
            )
            .map(|_| ())
            .map_err(|_| TransferCancelled.into())
    }
}

const TRANSFER_PENDING: u8 = 0;
const TRANSFER_CANCELLED: u8 = 1;
const TRANSFER_COMMITTED: u8 = 2;

pub(crate) struct Json(pub(crate) Value);
impl Drop for Json {
    fn drop(&mut self) {
        wipe(&mut self.0);
    }
}
fn wipe(value: &mut Value) {
    match value {
        Value::String(s) => s.zeroize(),
        Value::Array(rows) => rows.iter_mut().for_each(wipe),
        Value::Object(map) => {
            for (mut key, mut value) in std::mem::take(map) {
                key.zeroize();
                wipe(&mut value);
            }
        }
        _ => {}
    }
}
fn put(map: &mut Map<String, Value>, key: &str, value: Value) {
    if let Some(mut previous) = map.insert(key.to_owned(), value) {
        wipe(&mut previous);
    }
}
fn remove(map: &mut Map<String, Value>, key: &str) {
    if let Some(mut previous) = map.remove(key) {
        wipe(&mut previous);
    }
}
fn put_text(map: &mut Map<String, Value>, key: &str, value: &str, preserve_empty: bool) {
    if preserve_empty && value.is_empty() && map.get(key).is_none_or(Value::is_null) {
        return;
    }
    put(map, key, Value::String(value.to_owned()));
}
fn put_optional(map: &mut Map<String, Value>, key: &str, value: Option<Value>) {
    if value.is_some() || map.contains_key(key) {
        put(map, key, value.unwrap_or(Value::Null));
    }
}
fn text(value: &Value, key: &str) -> Result<String> {
    match value.get(key) {
        None | Some(Value::Null) => Ok(String::new()),
        Some(Value::String(s)) => Ok(s.clone()),
        _ => bail!("Expected a text property in the imported record"),
    }
}
fn boolean(value: &Value, key: &str) -> Result<bool> {
    match value.get(key) {
        None | Some(Value::Null) => Ok(false),
        Some(Value::Bool(b)) => Ok(*b),
        _ => bail!("Expected a boolean property in the imported record"),
    }
}
fn optional_number(value: &Value, key: &str) -> Result<Option<i64>> {
    match value.get(key) {
        None | Some(Value::Null) => Ok(None),
        Some(v) => v
            .as_i64()
            .map(Some)
            .context("Expected an integer property in the imported record"),
    }
}
fn array<'a>(value: &'a Value, key: &str) -> Result<&'a [Value]> {
    match value.get(key) {
        None | Some(Value::Null) => Ok(&[]),
        Some(Value::Array(rows)) => Ok(rows),
        _ => bail!("Expected an array property in the imported record"),
    }
}
fn validate_dates(value: &Value) -> Result<()> {
    for key in [
        "creationDate",
        "revisionDate",
        "deletedDate",
        "archivedDate",
    ] {
        let date = Zeroizing::new(text(value, key)?);
        ensure!(
            date.is_empty() || chrono::DateTime::parse_from_rfc3339(&date).is_ok(),
            "Imported date must be an ISO timestamp"
        );
    }
    Ok(())
}
pub(crate) fn kind(value: i64) -> Result<Kind> {
    Ok(match value {
        1 => Kind::Login,
        2 => Kind::Note,
        3 => Kind::Card,
        4 => Kind::Identity,
        5 => Kind::Ssh,
        6 => Kind::BankAccount,
        7 => Kind::DriversLicense,
        8 => Kind::Passport,
        _ => bail!("Unsupported imported item type"),
    })
}
fn wire(kind: Kind) -> Result<(i64, &'static str)> {
    Ok(match kind {
        Kind::Login => (1, "login"),
        Kind::Note => (2, "secureNote"),
        Kind::Card => (3, "card"),
        Kind::Identity => (4, "identity"),
        Kind::Ssh => (5, "sshKey"),
        Kind::BankAccount => (6, "bankAccount"),
        Kind::DriversLicense => (7, "driversLicense"),
        Kind::Passport => (8, "passport"),
        Kind::Passkey => bail!("Local provider passkeys cannot be transferred as Bitwarden JSON"),
    })
}
fn metadata(item: &Item) -> Result<Json> {
    let value = match &item.transfer_metadata {
        Some(raw) => {
            ensure!(
                raw.len() <= MAX_BYTES,
                "Transfer metadata exceeds the supported size"
            );
            serde_json::from_str(raw).context("Invalid encrypted transfer metadata")?
        }
        None => Value::Object(Map::new()),
    };
    let value = Json(value);
    ensure!(value.0.is_object(), "Transfer metadata must be an object");
    Ok(value)
}

pub(crate) fn row_copy_ssh(item: &Item, field: &str) -> Result<Zeroizing<String>> {
    ensure!(item.kind == Kind::Ssh, "Item is not an SSH key");
    let raw = metadata(item)?;
    if raw.0["sshKey"]["privateKey"].as_str() == Some(&item.secret) {
        return Ok(Zeroizing::new(
            raw.0["sshKey"][field]
                .as_str()
                .unwrap_or_default()
                .to_owned(),
        ));
    }
    if item.secret.is_empty() {
        return Ok(Zeroizing::new(String::new()));
    }
    let public = crate::agent::public_metadata(&item.secret, &item.name)?;
    Ok(Zeroizing::new(match field {
        "publicKey" => public.public_key,
        "keyFingerprint" => public.fingerprint,
        _ => bail!("Unsupported SSH copy field"),
    }))
}

pub(crate) fn row_copy_address(item: &Item) -> Result<Zeroizing<String>> {
    ensure!(item.kind == Kind::Identity, "Item is not an Identity");
    let raw = metadata(item)?;
    let imported = raw.0.get("type").is_some();
    let names = [
        "address1",
        "address2",
        "address3",
        "city",
        "state",
        "postalCode",
        "country",
    ];
    Ok(crate::row_copy::identity_address(std::array::from_fn(
        |index| {
            let key = names[index];
            let value = item
                .details
                .as_ref()
                .and_then(|details| details.value(key))
                .unwrap_or_default();
            (!value.is_empty() || !imported || !raw.0["identity"][key].is_null()).then_some(value)
        },
    )))
}

pub(crate) fn validate_metadata(item: &Item) -> Result<()> {
    if let Some(raw) = &item.transfer_metadata {
        ensure!(
            raw.len() <= MAX_BYTES,
            "Transfer metadata exceeds the supported size"
        );
        let value = metadata(item)?;
        validate_dates(&value.0)?;
        ensure!(
            item.kind != Kind::Passkey,
            "Provider passkeys cannot carry Bitwarden transfer metadata"
        );
        if let Some(value) = value.0.get("type") {
            ensure!(
                value.as_i64() == Some(wire(item.kind)?.0),
                "Transfer metadata does not match the item type"
            );
        } else {
            ensure!(
                value.0.as_object().unwrap().keys().all(|key| matches!(
                    key.as_str(),
                    "creationDate"
                        | "revisionDate"
                        | "archivedDate"
                        | "deletedDate"
                        | "attachments"
                        | "passwordHistory"
                        | "login"
                )),
                "Native date metadata contains unsupported fields"
            );
            ensure!(
                array(&value.0, "attachments")?.is_empty(),
                "Native date metadata cannot contain attachments"
            );
            if let Some(login) = value.0.get("login") {
                ensure!(
                    item.kind == Kind::Login
                        && login.as_object().is_some_and(|fields| fields
                            .keys()
                            .all(|key| key == "passwordRevisionDate")),
                    "Invalid native login history metadata"
                );
                let date = text(login, "passwordRevisionDate")?;
                ensure!(
                    date.is_empty() || chrono::DateTime::parse_from_rfc3339(&date).is_ok(),
                    "Invalid password revision date"
                );
            }
        }
        drop(password_history(item)?);
        ensure!(
            optional_number(&value.0, "reprompt")?.unwrap_or(0) == 0,
            "Unsupported local reprompt policy in transfer metadata"
        );
    }
    Ok(())
}

pub(crate) fn password_history(item: &Item) -> Result<Vec<crate::password_history::Entry>> {
    let original = metadata(item)?;
    array(&original.0, "passwordHistory")?
        .iter()
        .map(|row| {
            ensure!(row.is_object(), "Invalid password history row");
            crate::password_history::Entry::new(
                Zeroizing::new(text(row, "password")?),
                &row["lastUsedDate"],
            )
        })
        .collect()
}

/// The dates of an item, from its retained metadata.
pub(crate) fn dates(item: &Item) -> Result<crate::item_dates::ItemDates> {
    if item.transfer_metadata.is_none() {
        return Ok(Default::default());
    }
    crate::item_dates::ItemDates::read(&metadata(item)?.0)
}

/// Whether the item keeps the record of the file it was imported from.
pub(crate) fn is_imported(item: &Item) -> Result<bool> {
    Ok(item.transfer_metadata.is_some() && metadata(item)?.0.get("type").is_some())
}

fn record_password_history(
    old: &Item,
    item: &mut Item,
    at: chrono::DateTime<chrono::Utc>,
) -> Result<()> {
    let changes = crate::password_history::changed_values(old, item);
    if changes.is_empty() {
        return Ok(());
    }
    let mut original = metadata(item)?;
    drop(password_history(item)?);
    let mut rows = Json(Value::Array(Vec::new()));
    let date = at.to_rfc3339_opts(chrono::SecondsFormat::Millis, true);
    for password in changes.iter().take(5) {
        rows.0
            .as_array_mut()
            .unwrap()
            .push(json!({"password":password.as_str(),"lastUsedDate":date}));
    }
    let remaining = 5 - rows.0.as_array().unwrap().len();
    rows.0.as_array_mut().unwrap().extend(
        array(&original.0, "passwordHistory")?
            .iter()
            .take(remaining)
            .cloned(),
    );
    let object = original.0.as_object_mut().unwrap();
    put(object, "passwordHistory", std::mem::take(&mut rows.0));
    if crate::password_history::login_password_changed(old, item) {
        if !object.get("login").is_some_and(Value::is_object) {
            put(object, "login", json!({}));
        }
        put(
            object.get_mut("login").unwrap().as_object_mut().unwrap(),
            "passwordRevisionDate",
            Value::String(date),
        );
    }
    let serialized = serde_json::to_string(&original.0)?;
    item.transfer_metadata.zeroize();
    item.transfer_metadata = Some(serialized);
    Ok(())
}

pub(crate) fn login_subtitle(item: &Item) -> Result<String> {
    if !item.username.is_empty() || item.transfer_metadata.is_none() {
        return Ok(item.username.clone());
    }
    let original = metadata(item)?;
    let Some(login) = original.0.get("login") else {
        return Ok(String::new());
    };
    let rows = array(login, "fido2Credentials")?;
    rows.first()
        .map_or_else(|| Ok(String::new()), |row| text(row, "userName"))
}

/// The first passkey of an imported login.
pub(crate) fn passkey(item: &Item) -> Result<Option<crate::passkey::Passkey>> {
    if item.transfer_metadata.is_none() {
        return Ok(None);
    }
    let original = metadata(item)?;
    let Some(row) = original.0["login"]["fido2Credentials"].get(0) else {
        return Ok(None);
    };
    crate::passkey::Passkey::from_login(item, |name| text(row, name)).map(Some)
}

/// Signs in with the first passkey of an imported login and stores its next counter.
pub(crate) fn sign_passkey(
    item: &mut Item,
    question: &crate::passkey::Question,
) -> Result<(Vec<u8>, u32)> {
    let stored = passkey(item)?.context("The passkey no longer exists")?;
    let mut original = metadata(item)?;
    let row = &mut original.0["login"]["fido2Credentials"][0];
    // Imported passkeys came from a synced account, so websites know them as backed up.
    let (answer, counter) =
        crate::passkey::sign_login(question, &stored, |name| text(row, name), true)?;
    if counter != 0 {
        row["counter"] = counter.to_string().into();
        let serialized = serde_json::to_string(&original.0)?;
        item.transfer_metadata.zeroize();
        item.transfer_metadata = Some(serialized);
    }
    Ok((answer, counter))
}

/// Converts personal CSV to the same validated item metadata as JSON imports.
pub fn parse_csv(bytes: &[u8]) -> Result<Contents> {
    let document = csv_document(bytes)?;
    let mut staged = Contents::default();
    let mut folders = BTreeMap::new();
    for row in array(&document.0, "folders")? {
        let name = text(row, "name")?;
        folders.insert(name.clone(), name.clone());
        staged.folders.push(name);
    }
    for (index, row) in array(&document.0, "items")?.iter().enumerate() {
        let item = parse_item(row, &folders)
            .with_context(|| format!("CSV item {} failed; nothing was imported", index + 1))?;
        staged.items.push(item);
    }
    Ok(staged)
}

/// Every column the importer reads, with the older names of the login columns.
const CSV_COLUMNS: [&str; 16] = [
    "folder",
    "favorite",
    "type",
    "name",
    "notes",
    "fields",
    "reprompt",
    "archivedDate",
    "login_uri",
    "login_username",
    "login_password",
    "login_totp",
    "uri",
    "username",
    "password",
    "totp",
];

/// Rewrites personal CSV as a plaintext export document; a folder's name is also its ID.
pub(crate) fn csv_document(bytes: &[u8]) -> Result<Json> {
    let rows = crate::csv_import::rows(bytes)?;
    ensure!(rows.len() > 1, "CSV contains no items");
    let header = &rows[0];
    // Names are not repeated: without a header row they would be somebody's data.
    if let Some(index) = header.iter().enumerate().position(|(index, name)| {
        !CSV_COLUMNS.contains(&name.strip_prefix('\u{feff}').unwrap_or(name))
            && rows[1..]
                .iter()
                .any(|row| row.get(index).is_some_and(|value| !value.is_empty()))
    }) {
        bail!(
            "CSV column {} is not part of the Bitwarden format; nothing was imported. Export the file from Bitwarden, or rename or remove that column",
            index + 1
        );
    }
    let mut folders: Vec<String> = Vec::new();
    let mut items = Json(Value::Array(Vec::new()));
    for (index, row) in rows[1..].iter().enumerate() {
        ensure!(
            row.len() == header.len(),
            "CSV row {} has a different number of columns; nothing was imported",
            index + 2
        );
        let get = |key: &str| {
            header
                .iter()
                .position(|name| name.strip_prefix('\u{feff}').unwrap_or(name) == key)
                .and_then(|index| row.get(index))
                .map_or("", |value| value.as_str())
        };
        let or_null = |value: &str| {
            if value.trim_matches(crate::search::whitespace).is_empty() {
                Value::Null
            } else {
                Value::String(value.to_owned())
            }
        };
        let mut folder = Zeroizing::new(
            get("folder")
                .chars()
                .map(|ch| if ch == '\\' { '/' } else { ch })
                .collect::<String>(),
        );
        if !folder.trim_matches(crate::search::whitespace).is_empty() {
            let leading = folder.bytes().take_while(|byte| *byte == b'/').count();
            folder.drain(..leading);
            crate::folders::validate_path(&folder)?;
            let mut parent = folder.as_str();
            loop {
                if !folders.iter().any(|name| name == parent) {
                    folders.push(parent.to_owned());
                }
                let Some((next, _)) = parent.rsplit_once('/') else {
                    break;
                };
                parent = next;
            }
        } else {
            folder.clear();
        }
        let mut value = Json(json!({
            "type":if get("type").eq_ignore_ascii_case("note") {2} else {1},
            "name":if get("name").trim_matches(crate::search::whitespace).is_empty() {"--"} else {get("name")},
            "notes":or_null(get("notes")),"favorite":!get("favorite").trim_matches(crate::search::whitespace).is_empty() && get("favorite")!="0",
            "folderId":if folder.is_empty() {Value::Null} else {Value::String(folder.to_string())},
            "reprompt":csv_reprompt(get("reprompt"))?,"fields":[]
        }));
        if !get("archivedDate")
            .trim_matches(crate::search::whitespace)
            .is_empty()
        {
            let input = get("archivedDate").trim_matches(crate::search::whitespace);
            let date = chrono::DateTime::parse_from_rfc3339(input)
                .map(|date| date.with_timezone(&chrono::Utc))
                .or_else(|_| {
                    chrono::NaiveDate::parse_from_str(input, "%Y-%m-%d").map(|date| {
                        date.and_hms_opt(0, 0, 0)
                            .expect("Midnight is valid")
                            .and_utc()
                    })
                })
                .map_err(|_| {
                    anyhow::anyhow!(
                        "CSV archive date must be an ISO timestamp or date; nothing was imported"
                    )
                })?;
            value.0["archivedDate"] =
                Value::String(date.to_rfc3339_opts(chrono::SecondsFormat::Millis, true));
        }
        for field in get("fields").split('\n') {
            if field.trim_matches(crate::search::whitespace).is_empty() {
                continue;
            }
            if let Some((name, value_text)) = field.rsplit_once(": ") {
                value.0["fields"].as_array_mut().expect("Initialized fields").push(json!({"name":name,"value":if value_text.is_empty() {Value::Null} else {Value::String(value_text.to_owned())},"type":0}));
            }
        }
        if value.0["type"] == 2 {
            value.0["secureNote"] = json!({"type":0});
        } else {
            let alias = |primary: &str, legacy: &str| {
                if get(primary).is_empty() {
                    get(legacy)
                } else {
                    get(primary)
                }
            };
            let mut uris = Json(Value::Array(Vec::new()));
            for uri in crate::csv_import::first_row(alias("login_uri", "uri"))? {
                let text = uri.trim_matches(crate::search::whitespace);
                let mut fixed = Zeroizing::new(String::new());
                if !text.contains("://") && text.contains('.') {
                    fixed.push_str("http://");
                }
                fixed.push_str(text);
                if fixed.is_empty() {
                    continue;
                }
                let units = Zeroizing::new(fixed.encode_utf16().take(1000).collect::<Vec<_>>());
                let truncated = Zeroizing::new(String::from_utf16(&units).map_err(|_| {
                    anyhow::anyhow!(
                        "CSV URI truncation splits a Unicode character; nothing was imported"
                    )
                })?);
                uris.0
                    .as_array_mut()
                    .expect("Initialized URIs")
                    .push(json!({"uri":&*truncated,"match":null}));
            }
            value.0["login"] = json!({"username":or_null(alias("login_username","username")),"password":or_null(alias("login_password","password")),"totp":or_null(alias("login_totp","totp")),"uris":std::mem::take(&mut uris.0)});
        }
        items
            .0
            .as_array_mut()
            .expect("Initialized items")
            .push(std::mem::take(&mut value.0));
    }
    let folders: Vec<_> = folders
        .into_iter()
        .map(|name| json!({"id":name,"name":name}))
        .collect();
    let mut document = Json(json!({"encrypted":false,"folders":folders}));
    document.0["items"] = std::mem::take(&mut items.0);
    Ok(document)
}

fn csv_reprompt(value: &str) -> Result<i64> {
    let value = value.trim_matches(crate::search::whitespace);
    if value.is_empty() {
        return Ok(0);
    }
    let digits = value.strip_prefix(['+', '-']).unwrap_or(value);
    let count = digits.bytes().take_while(u8::is_ascii_digit).count();
    ensure!(
        count > 0,
        "Invalid CSV reprompt value; nothing was imported"
    );
    let length = value.len() - digits.len() + count;
    value[..length]
        .parse()
        .map_err(|_| anyhow::anyhow!("Invalid CSV reprompt value; nothing was imported"))
}

pub fn parse(bytes: &[u8]) -> Result<Contents> {
    ensure!(
        bytes.len() <= MAX_BYTES,
        "Import exceeds the supported size"
    );
    let root =
        Json(serde_json::from_slice(bytes).map_err(|_| anyhow::anyhow!("Invalid import JSON"))?);
    ensure!(root.0.is_object(), "Import must be a JSON object");
    ensure!(
        root.0.get("encrypted").is_none_or(|v| v == false),
        "Choose an unencrypted Bitwarden JSON export"
    );
    ensure!(
        array(&root.0, "collections")?.is_empty(),
        "Organization imports are not supported by this destination"
    );
    let items = root
        .0
        .get("items")
        .and_then(Value::as_array)
        .context("Import has no items array")?;
    let mut folders = BTreeMap::new();
    let mut names = HashSet::new();
    let mut staged = Contents::default();
    for row in array(&root.0, "folders")? {
        ensure!(row.is_object(), "Invalid imported folder");
        let id = text(row, "id")?;
        let name = text(row, "name")?;
        ensure!(
            !id.is_empty() && !folders.contains_key(&id),
            "Missing or duplicate imported folder ID"
        );
        crate::folders::validate_path(&name)?;
        ensure!(
            names.insert(name.clone()),
            "Duplicate folder names cannot be represented by the local vault"
        );
        staged.folders.push(name.clone());
        folders.insert(id, name);
    }
    for (index, row) in items.iter().enumerate() {
        let item = parse_item(row, &folders)
            .with_context(|| format!("Import item {} failed; nothing was imported", index + 1))?;
        staged.items.push(item);
    }
    Ok(staged)
}

fn parse_item(row: &Value, folders: &BTreeMap<String, String>) -> Result<Item> {
    ensure!(row.is_object(), "Invalid imported item");
    validate_dates(row)?;
    ensure!(
        row.get("data").is_none_or(Value::is_null) && row.get("key").is_none_or(Value::is_null),
        "Encrypted cipher data is not a plaintext export"
    );
    ensure!(
        row.get("organizationId").is_none_or(Value::is_null),
        "Organization items are not supported by this destination"
    );
    ensure!(
        optional_number(row, "reprompt")?.unwrap_or(0) == 0,
        "Local master-password reprompt must be supported before importing this protected item"
    );
    let kind = kind(optional_number(row, "type")?.context("Imported item type is missing")?)?;
    let (_, payload_key) = wire(kind)?;
    let payload = row.get(payload_key).filter(|value| !value.is_null());
    ensure!(
        payload.is_none_or(Value::is_object),
        "Invalid imported item details"
    );
    let empty = Value::Null;
    let payload = payload.unwrap_or(&empty);
    let mut item = Item::default();
    item.kind = kind;
    item.name = text(row, "name")?;
    if item.name.trim_matches(crate::search::whitespace).is_empty() {
        item.name = "--".into();
    }
    item.notes = text(row, "notes")?;
    if item
        .notes
        .trim_matches(crate::search::whitespace)
        .is_empty()
    {
        item.notes.zeroize();
    }
    item.favorite = boolean(row, "favorite")?;
    item.trash = !text(row, "deletedDate")?.is_empty();
    item.archived = !text(row, "archivedDate")?.is_empty();
    item.folder = folders
        .get(&text(row, "folderId")?)
        .cloned()
        .unwrap_or_default();
    match kind {
        Kind::Login => {
            for row in array(payload, "fido2Credentials")? {
                ensure!(row.is_object(), "Invalid imported passkey metadata");
                drop(Zeroizing::new(text(row, "userName")?));
            }
            item.username = text(payload, "username")?;
            item.secret = text(payload, "password")?;
            item.totp = Some(text(payload, "totp")?);
            let rows = array(payload, "uris")?
                .iter()
                .enumerate()
                .map(|(index, row)| {
                    ensure!(row.is_object(), "Invalid imported login URI");
                    Ok(LoginUri {
                        uri: text(row, "uri")?,
                        match_detection: optional_number(row, "match")?,
                        source_index: Some(index),
                    })
                })
                .collect::<Result<Vec<_>>>()?;
            item.set_uris(rows);
        }
        Kind::Ssh => item.secret = text(payload, "privateKey")?,
        Kind::Note => ensure!(
            optional_number(payload, "type")?.unwrap_or(0) == 0,
            "Unsupported secure note type"
        ),
        _ => {
            let mut values = Map::new();
            let template = match kind {
                Kind::Card => Details::Card(Default::default()),
                Kind::Identity => Details::Identity(Default::default()),
                Kind::BankAccount => Details::BankAccount(Default::default()),
                Kind::DriversLicense => Details::DriversLicense(Default::default()),
                Kind::Passport => Details::Passport(Default::default()),
                _ => unreachable!(),
            };
            for field in template.fields() {
                values.insert(field.key.into(), Value::String(text(payload, field.key)?));
            }
            let wrapped = Json(Value::Object(values));
            item.details = Some(match kind {
                Kind::Card => Details::Card(serde_json::from_value(wrapped.0.clone())?),
                Kind::Identity => Details::Identity(serde_json::from_value(wrapped.0.clone())?),
                Kind::BankAccount => {
                    Details::BankAccount(serde_json::from_value(wrapped.0.clone())?)
                }
                Kind::DriversLicense => {
                    Details::DriversLicense(serde_json::from_value(wrapped.0.clone())?)
                }
                Kind::Passport => Details::Passport(serde_json::from_value(wrapped.0.clone())?),
                _ => unreachable!(),
            });
        }
    }
    item.custom_fields = Some(
        array(row, "fields")?
            .iter()
            .enumerate()
            .map(|(index, row)| {
                ensure!(row.is_object(), "Invalid imported custom field");
                Ok(Field {
                    name: text(row, "name")?,
                    value: match row.get("value") {
                        None | Some(Value::Null) => None,
                        _ => Some(text(row, "value")?),
                    },
                    kind: FieldType::from_wire(optional_number(row, "type")?),
                    linked_id: optional_number(row, "linkedId")?,
                    source_index: Some(index),
                })
            })
            .collect::<Result<Vec<_>>>()?,
    );
    let mut original = Json(row.clone());
    for history in array(&original.0, "passwordHistory")? {
        ensure!(history.is_object(), "Invalid imported password history");
        drop(Zeroizing::new(text(history, "password")?));
        let date = Zeroizing::new(text(history, "lastUsedDate")?);
        ensure!(
            date.is_empty() || chrono::DateTime::parse_from_rfc3339(&date).is_ok(),
            "Password history date must be an ISO timestamp"
        );
    }
    let object = original.0.as_object_mut().unwrap();
    for key in ["id", "organizationId", "collectionIds", "key"] {
        remove(object, key);
    }
    if let Some(Value::Array(history)) = object.get_mut("passwordHistory") {
        for mut value in history.drain(5.min(history.len())..) {
            wipe(&mut value);
        }
    }
    let serialized = serde_json::to_string(&original.0)?;
    item.transfer_metadata.zeroize();
    item.transfer_metadata = Some(serialized);
    vault::validate(&item)?;
    Ok(item)
}

/// Stages an additive import; IDs never update or replace an existing item.
pub fn merge(existing: &Contents, mut imported: Contents) -> Result<Contents> {
    let mut merged = existing.clone();
    let mut ids: HashSet<_> = merged.items.iter().map(|item| item.id.clone()).collect();
    for item in &imported.items {
        ensure!(
            !item.id.is_empty(),
            "Assign a new identifier before committing an imported item"
        );
        ensure!(
            ids.insert(item.id.clone()),
            "Imported item ID collides with the destination"
        );
    }
    merged.items.append(&mut imported.items);
    for name in imported.folders.drain(..) {
        if !merged.folders.contains(&name) {
            merged.folders.push(name);
        }
    }
    Ok(merged)
}

fn guid(domain: &str, id: &str) -> String {
    let mut hash = Sha256::new();
    hash.update(domain);
    hash.update([0]);
    hash.update(id);
    let bytes = hash.finalize();
    let mut bytes: [u8; 16] = bytes[..16].try_into().unwrap();
    bytes[6] = (bytes[6] & 15) | 0x40;
    bytes[8] = (bytes[8] & 63) | 0x80;
    let hex: String = bytes.iter().map(|byte| format!("{byte:02x}")).collect();
    format!(
        "{}-{}-{}-{}-{}",
        &hex[..8],
        &hex[8..12],
        &hex[12..16],
        &hex[16..20],
        &hex[20..]
    )
}

/// Builds a self-contained plaintext export. Trashed items match the source's exclusion.
pub fn export(contents: &Contents) -> Result<Zeroizing<Vec<u8>>> {
    let names: std::collections::BTreeSet<_> = contents
        .folders
        .iter()
        .chain(contents.items.iter().map(|item| &item.folder))
        .filter(|name| !name.is_empty())
        .collect();
    let folders: BTreeMap<_, _> = names
        .into_iter()
        .map(|name| (name.clone(), guid("folder", name)))
        .collect();
    let mut output = Json(json!({"encrypted":false,"folders":[],"items":[]}));
    for (name, id) in &folders {
        output.0["folders"]
            .as_array_mut()
            .unwrap()
            .push(json!({"id":id,"name":name}));
    }
    let mut ids = HashSet::new();
    for item in contents
        .items
        .iter()
        .filter(|item| TransferFormat::Json.includes(item))
    {
        ensure!(
            !item.id.is_empty() && ids.insert(&item.id),
            "Missing or duplicate native item ID"
        );
        let mut row = export_item(item, &folders)?;
        output.0["items"]
            .as_array_mut()
            .unwrap()
            .push(std::mem::take(&mut row.0));
    }
    let bytes = Zeroizing::new(serde_json::to_vec_pretty(&output.0)?);
    ensure!(
        bytes.len() <= MAX_BYTES,
        "Export exceeds the supported size"
    );
    Ok(bytes)
}

/// Matches personal CSV export, including its intentional loss of non-Login/Note data.
pub fn export_csv(contents: &Contents) -> Result<Zeroizing<Vec<u8>>> {
    let folders: BTreeMap<_, _> = contents
        .folders
        .iter()
        .chain(contents.items.iter().map(|item| &item.folder))
        .filter(|name| !name.is_empty())
        .map(|name| (name.clone(), guid("folder", name)))
        .collect();
    let mut output = Zeroizing::new(Vec::new());
    let mut ids = HashSet::new();
    for item in contents
        .items
        .iter()
        .filter(|item| ExportFormat::Csv.includes(item))
    {
        ensure!(
            !item.id.is_empty() && ids.insert(&item.id),
            "Missing or duplicate native item ID"
        );
        let row = export_item(item, &folders)?;
        append_csv_row(&mut output, &row.0, &item.folder)?;
    }
    Ok(output)
}

pub(crate) fn append_csv_row(output: &mut Vec<u8>, value: &Value, folder: &str) -> Result<()> {
    const HEADER: &str = "folder,favorite,type,name,notes,fields,reprompt,archivedDate,login_uri,login_username,login_password,login_totp";
    ensure!(
        matches!(value["type"].as_u64(), Some(1 | 2)),
        "CSV requires Login or Note rows"
    );
    let reprompt = value["reprompt"].as_i64().unwrap_or(0).to_string();
    let text = |key: &str| value.get(key).and_then(Value::as_str).unwrap_or_default();
    let mut fields = Zeroizing::new(String::new());
    if let Some(rows) = value.get("fields").and_then(Value::as_array) {
        for field in rows {
            if !fields.is_empty() {
                fields.push('\n');
            }
            fields.push_str(
                field
                    .get("name")
                    .and_then(Value::as_str)
                    .unwrap_or_default(),
            );
            fields.push_str(": ");
            fields.push_str(
                field
                    .get("value")
                    .and_then(Value::as_str)
                    .unwrap_or_default(),
            );
        }
    }
    let mut uris = Zeroizing::new(String::new());
    if let Some(rows) = value.pointer("/login/uris").and_then(Value::as_array) {
        for (index, uri) in rows.iter().enumerate() {
            if index > 0 {
                uris.push(',');
            }
            uris.push_str(uri.get("uri").and_then(Value::as_str).unwrap_or_default());
        }
    }
    let archive = if text("archivedDate").is_empty() {
        String::new()
    } else {
        chrono::DateTime::parse_from_rfc3339(text("archivedDate"))
            .context("Invalid archive date for CSV export")?
            .with_timezone(&chrono::Utc)
            .to_rfc3339_opts(chrono::SecondsFormat::Millis, true)
    };
    let login = |key: &str| {
        value
            .get("login")
            .and_then(|v| v.get(key))
            .and_then(Value::as_str)
            .unwrap_or_default()
    };
    if output.is_empty() {
        output.extend_from_slice(HEADER.as_bytes());
    }
    output.extend_from_slice(b"\r\n");
    let cells = [
        folder,
        if value["favorite"].as_bool() == Some(true) {
            "1"
        } else {
            ""
        },
        if value["type"].as_u64() == Some(1) {
            "login"
        } else {
            "note"
        },
        text("name"),
        text("notes"),
        &fields,
        &reprompt,
        &archive,
        &uris,
        login("username"),
        login("password"),
        login("totp"),
    ];
    for (index, cell) in cells.into_iter().enumerate() {
        if index > 0 {
            output.push(b',');
        }
        csv_cell(output, cell)?;
    }
    Ok(())
}

fn csv_cell(output: &mut Vec<u8>, cell: &str) -> Result<()> {
    let quoted = cell.contains(['"', ',', '\r', '\n', '\u{feff}'])
        || cell.starts_with(' ')
        || cell.ends_with(' ');
    let size =
        cell.len() + cell.bytes().filter(|byte| *byte == b'"').count() + usize::from(quoted) * 2;
    ensure!(
        output
            .len()
            .checked_add(size)
            .is_some_and(|size| size <= MAX_BYTES),
        "Export exceeds the supported size"
    );
    if quoted {
        output.push(b'"');
    }
    for byte in cell.bytes() {
        if byte == b'"' {
            output.push(b'"');
        }
        output.push(byte);
    }
    if quoted {
        output.push(b'"');
    }
    Ok(())
}

fn export_item(item: &Item, folders: &BTreeMap<String, String>) -> Result<Json> {
    let (kind, payload_key) = wire(item.kind)?;
    let mut original = metadata(item)?;
    let object = original.0.as_object_mut().unwrap();
    let imported = object.contains_key("type");
    ensure!(
        object
            .get("reprompt")
            .is_none_or(|value| value.is_null() || value.as_i64() == Some(0)),
        "Protected local metadata is not exportable without supported verification"
    );
    if item.archived {
        ensure!(
            object
                .get("archivedDate")
                .and_then(Value::as_str)
                .is_some_and(|s| !s.is_empty()),
            "An old archived item has no archive date; unarchive and archive it again before export"
        );
    } else {
        remove(object, "archivedDate");
    }
    for key in [
        "key",
        "data",
        "deletedDate",
        "login",
        "secureNote",
        "card",
        "identity",
        "sshKey",
        "bankAccount",
        "driversLicense",
        "passport",
    ] {
        if key != payload_key {
            remove(object, key);
        }
    }
    put(object, "id", Value::String(guid("item", &item.id)));
    put(object, "organizationId", Value::Null);
    put(object, "collectionIds", Value::Null);
    put(
        object,
        "folderId",
        folders
            .get(&item.folder)
            .map_or(Value::Null, |id| Value::String(id.clone())),
    );
    put(object, "type", kind.into());
    put(object, "reprompt", 0.into());
    put(object, "name", Value::String(item.name.clone()));
    put(
        object,
        "notes",
        if item.notes.is_empty() {
            Value::Null
        } else {
            Value::String(item.notes.clone())
        },
    );
    put(object, "favorite", Value::Bool(item.favorite));
    let mut payload = Json(
        object
            .get(payload_key)
            .cloned()
            .filter(Value::is_object)
            .unwrap_or_else(|| json!({})),
    );
    let values = payload.0.as_object_mut().unwrap();
    match item.kind {
        Kind::Login => {
            put_text(values, "username", &item.username, imported);
            put_text(values, "password", &item.secret, imported);
            if let Some(totp) = &item.totp {
                put_text(values, "totp", totp, imported);
            } else {
                put_optional(values, "totp", None);
            }
            let old = Json(values.get("uris").cloned().unwrap_or(Value::Null));
            let mut rows = Json(Value::Array(Vec::new()));
            let uri_rows = item.uris.clone().unwrap_or_else(|| {
                if item.uri.is_empty() {
                    Vec::new()
                } else {
                    vec![LoginUri::new(item.uri.clone())]
                }
            });
            for row in uri_rows {
                let mut value = Json(
                    row.source_index
                        .and_then(|index| old.0.get(index))
                        .cloned()
                        .filter(Value::is_object)
                        .unwrap_or_else(|| json!({})),
                );
                let fields = value.0.as_object_mut().unwrap();
                put_text(fields, "uri", &row.uri, row.source_index.is_some());
                put_optional(fields, "match", row.match_detection.map(Value::from));
                remove(fields, "uriChecksum");
                rows.0
                    .as_array_mut()
                    .unwrap()
                    .push(std::mem::take(&mut value.0));
            }
            put(values, "uris", std::mem::take(&mut rows.0));
        }
        Kind::Note => {
            ensure!(
                item.secret.is_empty(),
                "Move legacy secure-note content into Notes before exporting"
            );
            put(values, "type", 0.into());
        }
        Kind::Ssh => {
            let unchanged =
                values.get("privateKey").and_then(Value::as_str) == Some(item.secret.as_str());
            if !unchanged {
                let public = crate::agent::public_metadata(&item.secret, &item.name)?;
                put(values, "publicKey", Value::String(public.public_key));
                put(values, "keyFingerprint", Value::String(public.fingerprint));
            }
            put(values, "privateKey", Value::String(item.secret.clone()));
        }
        _ => {
            if let Some(details) = &item.details {
                ensure!(
                    details.kind() == item.kind,
                    "Structured fields do not match the export type"
                );
                for field in details.fields() {
                    put_text(
                        values,
                        field.key,
                        details.value(field.key).unwrap_or_default(),
                        imported,
                    );
                }
            }
        }
    }
    put(object, payload_key, std::mem::take(&mut payload.0));
    if let Some(fields) = &item.custom_fields {
        let old = Json(object.get("fields").cloned().unwrap_or(Value::Null));
        let mut rows = Json(Value::Array(Vec::new()));
        for field in fields {
            let source = field
                .source_index
                .and_then(|index| old.0.get(index))
                .filter(|value| value.is_object());
            let mut value = Json(
                field
                    .source_index
                    .and_then(|index| old.0.get(index))
                    .cloned()
                    .filter(Value::is_object)
                    .unwrap_or_else(|| json!({})),
            );
            let row = value.0.as_object_mut().unwrap();
            put_text(row, "name", &field.name, source.is_some());
            put_optional(
                row,
                "value",
                field.value.as_ref().map(|s| Value::String(s.clone())),
            );
            if let Some(kind) = field.kind.wire() {
                put(row, "type", kind.into());
            } else {
                ensure!(
                    source.is_some(),
                    "Unsupported custom field has no source type"
                );
            }
            put_optional(row, "linkedId", field.linked_id.map(Value::from));
            rows.0
                .as_array_mut()
                .unwrap()
                .push(std::mem::take(&mut value.0));
        }
        put(object, "fields", std::mem::take(&mut rows.0));
    }
    Ok(original)
}

/// Records a real native archive transition, retaining unexposed imported metadata.
pub(crate) fn archive_transition(
    item: &mut Item,
    previous: bool,
    at: chrono::DateTime<chrono::Utc>,
) -> Result<()> {
    if previous == item.archived {
        return Ok(());
    }
    let mut original = metadata(item)?;
    let object = original.0.as_object_mut().unwrap();
    if item.archived {
        put(
            object,
            "archivedDate",
            Value::String(at.to_rfc3339_opts(chrono::SecondsFormat::Millis, true)),
        );
    } else {
        remove(object, "archivedDate");
    }
    let serialized = serde_json::to_string(&original.0)?;
    item.transfer_metadata.zeroize();
    item.transfer_metadata = Some(serialized);
    Ok(())
}

pub(crate) fn clone_metadata(item: &mut Item, at: chrono::DateTime<chrono::Utc>) -> Result<()> {
    if item.transfer_metadata.is_none() {
        return Ok(());
    }
    let mut original = metadata(item)?;
    let object = original.0.as_object_mut().unwrap();
    for key in ["id", "key", "archivedDate", "deletedDate"] {
        remove(object, key);
    }
    put(object, "attachments", Value::Array(Vec::new()));
    let date = at.to_rfc3339_opts(chrono::SecondsFormat::Millis, true);
    put(object, "creationDate", Value::String(date.clone()));
    put(object, "revisionDate", Value::String(date));
    if let Some(Value::Object(login)) = object.get_mut("login") {
        put(login, "fido2Credentials", Value::Null);
    }
    let serialized = serde_json::to_string(&original.0)?;
    item.transfer_metadata.zeroize();
    item.transfer_metadata = Some(serialized);
    Ok(())
}

/// Rebases known values so retained metadata cannot keep stale copies of edited credentials.
pub fn prepare_update(
    previous: &Contents,
    updated: &mut Contents,
    at: chrono::DateTime<chrono::Utc>,
) -> Result<()> {
    let previous: std::collections::HashMap<_, _> = previous
        .items
        .iter()
        .map(|item| (item.id.as_str(), item))
        .collect();
    for item in &mut updated.items {
        if item.kind == Kind::Passkey {
            continue;
        }
        let now = at.to_rfc3339_opts(chrono::SecondsFormat::Millis, true);
        let Some(old) = previous.get(item.id.as_str()) else {
            // Imported and cloned items already carry their dates.
            if item.transfer_metadata.is_none() {
                item.transfer_metadata = Some(serde_json::to_string(
                    &json!({"creationDate": now, "revisionDate": now}),
                )?);
            }
            continue;
        };
        item.transfer_metadata.zeroize();
        item.transfer_metadata = old.transfer_metadata.clone();
        archive_transition(item, old.archived, at)?;
        record_password_history(old, item, at)?;
        if item == *old {
            continue;
        }
        let mut folders = BTreeMap::new();
        if !item.folder.is_empty() {
            folders.insert(item.folder.clone(), guid("folder", &item.folder));
        }
        let mut current = metadata(item)?;
        let imported = current.0.get("type").is_some();
        if imported {
            current = export_item(item, &folders)?;
        }
        let object = current.0.as_object_mut().unwrap();
        put(object, "revisionDate", Value::String(now));
        for key in ["id", "folderId", "organizationId", "collectionIds", "key"] {
            remove(object, key);
        }
        let serialized = serde_json::to_string(&current.0)?;
        item.transfer_metadata.zeroize();
        item.transfer_metadata = Some(serialized);
        if imported {
            if let Some(fields) = &mut item.custom_fields {
                for (index, field) in fields.iter_mut().enumerate() {
                    field.source_index = Some(index);
                }
            }
            if let Some(rows) = &mut item.uris {
                for (index, row) in rows.iter_mut().enumerate() {
                    row.source_index = Some(index);
                }
            }
        }
    }
    Ok(())
}
