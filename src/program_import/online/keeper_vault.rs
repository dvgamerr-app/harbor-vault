//! Decrypts a downloaded Keeper vault and turns its records into items.
use super::{
    super::{
        CARD, Draft, HIDDEN, IDENTITY, Import, LOGIN, SECURE_NOTE, SSH, blank, json, list, string,
    },
    keeper::{Fields, opened},
    *,
};
use crate::vault_transfer::Json;
use aes::cipher::{BlockDecryptMut, KeyIvInit, block_padding::Pkcs7};
use std::collections::{HashMap, HashSet};

type Keys = HashMap<String, Bytes>;

/// The IV and the data.
fn cbc(key: &[u8], data: &[u8]) -> Result<Bytes> {
    let failed = "A key of the Keeper vault cannot be decrypted";
    let (iv, data) = data.split_at_checked(16).context(failed)?;
    cbc::Decryptor::<aes::Aes256>::new_from_slices(key, iv)
        .ok()
        .and_then(|cipher| cipher.decrypt_padded_vec_mut::<Pkcs7>(data).ok())
        .map(Zeroizing::new)
        .context(failed)
}

fn typed_key(key: &[u8], data: &[u8], kind: u64) -> Result<Bytes> {
    match kind {
        1 => cbc(key, data),
        3 => opened(key, data),
        _ => bail!("A key of the Keeper vault has an unsupported type"),
    }
}

/// Keys of records tell their type only by their length.
fn record_key(key: &[u8], data: &[u8]) -> Result<Bytes> {
    if data.len() == 60 {
        opened(key, data)
    } else {
        cbc(key, data)
    }
}

fn folder_name(key: &[u8], data: &[u8]) -> Result<String> {
    let data = Json(serde_json::from_slice(&cbc(key, data)?)?);
    data.0["name"]
        .as_str()
        .map(str::to_owned)
        .context("A folder has no name")
}

/// Items and what could not be read, by its identifier.
pub(super) fn read(pages: &[Bytes], data_key: &[u8]) -> Result<(Import, Vec<String>)> {
    let pages = pages
        .iter()
        .map(|page| Fields::read(page))
        .collect::<Result<Vec<_>>>()?;
    let rows = |field| -> Result<Vec<Fields>> {
        pages
            .iter()
            .flat_map(|page| page.all(field))
            .map(Fields::read)
            .collect()
    };
    let mut skipped = Vec::new();
    let mut names = HashMap::new();
    let mut parents = HashMap::new();
    for folder in &rows(4)? {
        let id = encode64(folder.bytes(1));
        let name = typed_key(data_key, folder.bytes(3), folder.number(4))
            .and_then(|key| folder_name(&key, folder.bytes(6)));
        match name {
            Ok(name) => _ = names.insert(id.clone(), name),
            Err(_) => skipped.push(id.clone()),
        }
        parents.insert(id, encode64(folder.bytes(2)));
    }
    let mut folder_keys = Keys::new();
    for folder in &rows(5)? {
        let id = encode64(folder.bytes(1));
        let name = typed_key(data_key, folder.bytes(3), folder.number(4)).and_then(|key| {
            let name = if folder.bytes(5).is_empty() {
                cbc(&key, folder.bytes(13)).map(|name| String::from_utf8_lossy(&name).into_owned())
            } else {
                folder_name(&key, folder.bytes(5))
            };
            folder_keys.insert(id.clone(), key);
            name
        });
        match name {
            Ok(name) => _ = names.insert(id, name),
            Err(_) => skipped.push(id),
        }
    }
    for row in &rows(6)? {
        parents.insert(encode64(row.bytes(2)), encode64(row.bytes(1)));
    }
    for folder in &rows(7)? {
        let (shared, id) = (encode64(folder.bytes(1)), encode64(folder.bytes(2)));
        let name = folder_keys
            .get(&shared)
            .context("The shared folder has no key")
            .and_then(|key| typed_key(key, folder.bytes(4), folder.number(5)))
            .and_then(|key| folder_name(&key, folder.bytes(7)));
        match name {
            Ok(name) => _ = names.insert(id.clone(), name),
            Err(_) => skipped.push(id.clone()),
        }
        let parent = encode64(folder.bytes(3));
        parents.insert(id, if parent.is_empty() { shared } else { parent });
    }

    // Keys that do not open are missing below, where their records are reported.
    let mut keys = Keys::new();
    for row in &rows(9)? {
        if let Ok(key) = typed_key(data_key, row.bytes(3), row.number(4)) {
            keys.insert(encode64(row.bytes(1)), key);
        }
    }
    let shared_records = rows(13)?;
    for row in &shared_records {
        if let Some(folder) = folder_keys.get(&encode64(row.bytes(1)))
            && let Ok(key) = record_key(folder, row.bytes(3))
        {
            keys.insert(encode64(row.bytes(2)), key);
        }
    }
    // A linked record can itself be the parent of another.
    let links = rows(11)?;
    loop {
        let mut found = false;
        for link in &links {
            let child = encode64(link.bytes(2));
            if !keys.contains_key(&child)
                && let Some(parent) = keys.get(&encode64(link.bytes(1)))
                && let Ok(key) = record_key(parent, link.bytes(3))
            {
                keys.insert(child, key);
                found = true;
            }
        }
        if !found {
            break;
        }
    }

    let mut places: HashMap<String, Vec<String>> = HashMap::new();
    for (rows, folder, record) in [
        (&rows(12)?, 1, 2),
        (&shared_records, 1, 2),
        (&rows(14)?, 2, 3),
    ] {
        for row in rows {
            // The root is no folder.
            if let Some(path) = path(&encode64(row.bytes(folder)), &names, &parents) {
                let record = encode64(row.bytes(record));
                places.entry(record).or_default().push(path);
            }
        }
    }

    let mut import = Import::new();
    let mut drafts: Vec<(String, Draft, Json)> = Vec::new();
    let mut seen = HashSet::new();
    for record in &rows(8)? {
        let id = encode64(record.bytes(1));
        if !seen.insert(id.clone()) {
            continue;
        }
        let data = keys
            .get(&id)
            .filter(|_| record.number(3) >= 3)
            .context("The record has no key")
            .and_then(|key| opened(key, record.bytes(6)))
            .and_then(|data| Ok(Json(serde_json::from_slice(&data)?)));
        let Ok(data) = data else {
            skipped.push(id);
            continue;
        };
        // The content of these is in a file that needs another download.
        if matches!(data.0["type"].as_str(), Some("file" | "photo")) {
            skipped.push(string(&data.0["title"]));
            continue;
        }
        let mut item = draft(&data.0);
        for path in places.get(&id).into_iter().flatten() {
            let folder = import.folder(path);
            if item.folder.is_empty() {
                item.folder = folder;
            }
        }
        drafts.push((id, item, data));
    }
    // A record can point at the address or card of another one.
    for index in 0..drafts.len() {
        let mut found = Vec::new();
        for field in fields(&drafts[index].2.0) {
            let Some(kind) = field["type"]
                .as_str()
                .and_then(|kind| kind.strip_suffix("Ref"))
            else {
                continue;
            };
            for id in list(&field["value"]) {
                found.extend(
                    drafts
                        .iter()
                        .find(|(other, ..)| id == other.as_str())
                        .and_then(|(_, item, _)| item.fields.iter().find(|field| field.0 == kind))
                        .cloned(),
                );
            }
        }
        for (name, value, _) in found {
            drafts[index].1.text(&name, &value);
        }
    }
    for (_, item, _) in drafts {
        import.add(item);
    }
    Ok((import, skipped))
}

fn path(
    id: &str,
    names: &HashMap<String, String>,
    parents: &HashMap<String, String>,
) -> Option<String> {
    let mut parts = Vec::new();
    let mut seen = HashSet::new();
    let mut next = Some(id);
    while let Some(id) = next.filter(|id| !id.is_empty()) {
        // A damaged vault could go in circles.
        if !seen.insert(id) {
            break;
        }
        let name = names.get(id).map_or(id, String::as_str);
        parts.push(name.replace(['\\', '/'], "-"));
        next = parents.get(id).map(String::as_str);
    }
    parts.reverse();
    Some(parts.join("/")).filter(|path| !path.is_empty())
}

fn fields(record: &Value) -> impl Iterator<Item = &Value> {
    list(&record["fields"])
        .iter()
        .chain(list(&record["custom"]))
}

fn draft(record: &Value) -> Draft {
    let mut item = Draft::new(&string(&record["title"]));
    item.notes = string(&record["notes"]);
    let rows = list(&record["fields"]);
    let first = |kind: &str| {
        rows.iter()
            .position(|field| field["type"] == kind && !list(&field["value"]).is_empty())
            .map(|index| (index, &rows[index]["value"][0]))
    };
    let mut used = HashSet::new();
    let number = match record["type"].as_str().unwrap_or("") {
        "bankCard" => {
            item.kind = CARD;
            for (index, field) in rows.iter().enumerate() {
                let value = &field["value"][0];
                match field["type"].as_str().unwrap_or("") {
                    _ if value.is_null() => continue,
                    "paymentCard" => {
                        item.card_number(&string(&value["cardNumber"]));
                        item.set("code", &string(&value["cardSecurityCode"]));
                        let expiry = string(&value["cardExpirationDate"]);
                        if let Some((month, year)) = expiry.split_once('/') {
                            item.set("expMonth", month);
                            item.set("expYear", year);
                        } else {
                            item.text("Expiration date", &expiry);
                        }
                    }
                    "text" if field["label"] == "cardholderName" => {
                        item.set("cardholderName", &string(value));
                    }
                    "pinCode" => item.field("PIN", &string(value), HIDDEN),
                    _ => continue,
                }
                used.insert(index);
            }
            None
        }
        "driverLicense" => Some("licenseNumber"),
        "ssnCard" => Some("ssn"),
        "passport" => Some("passportNumber"),
        "sshKeys" => {
            let password = first("password");
            let passphrase = password.map(|(_, value)| string(value)).unwrap_or_default();
            let pair = first("keyPair").filter(|(_, pair)| !blank(&string(&pair["privateKey"])));
            if let Some((index, pair)) = pair {
                item.ssh(&string(&pair["privateKey"]), &passphrase);
                used.insert(index);
                if item.kind != SSH {
                    item.text("Public key", &string(&pair["publicKey"]));
                }
            } else {
                item.kind = SECURE_NOTE;
                item.field("Passphrase", &passphrase, HIDDEN);
            }
            if item.kind != SSH {
                used.extend(password.map(|(index, _)| index));
            }
            None
        }
        _ => None,
    };
    if let Some(number) = number {
        item.kind = IDENTITY;
        for (index, field) in rows.iter().enumerate() {
            let value = &field["value"][0];
            match field["type"].as_str().unwrap_or("") {
                _ if value.is_null() => continue,
                "accountNumber" => item.set(number, &string(value)),
                "name" => {
                    item.set("firstName", &string(&value["first"]));
                    item.set("middleName", &string(&value["middle"]));
                    item.set("lastName", &string(&value["last"]));
                }
                _ => continue,
            }
            used.insert(index);
        }
    }
    let rest = rows
        .iter()
        .enumerate()
        .filter(|(index, _)| !used.contains(index))
        .map(|(_, field)| field);
    for field in rest.chain(list(&record["custom"])) {
        let kind = field["type"].as_str().unwrap_or("");
        if kind.ends_with("Ref") {
            continue;
        }
        let label = string(&field["label"]);
        for value in list(&field["value"]) {
            match kind {
                "login" if item.kind == LOGIN && item.username.is_empty() => {
                    item.username = string(value);
                }
                "login" => item.text("Username", &string(value)),
                "password" if item.kind == LOGIN && item.password.is_empty() => {
                    item.password = string(value);
                }
                "password" => item.field("Password", &string(value), HIDDEN),
                _ => {
                    json::keeper_value(&mut item, kind, super::super::first(&[&label, kind]), value)
                }
            }
        }
    }
    item.note_if_empty();
    item
}
