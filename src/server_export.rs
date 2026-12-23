//! Source export projections from authenticated full server fields, never display snapshots.
use crate::{
    server, structured,
    vault_transfer::{self, Json, TransferControl, TransferSummary},
};
use anyhow::{Context, Result, ensure};
use serde_json::{Value, json};

fn optional(output: &mut Value, input: &Value, name: &str) -> Result<()> {
    if let Some(value) = input.get(name).filter(|value| !value.is_null()) {
        ensure!(
            !value.is_object() && !value.is_array(),
            "Invalid export scalar"
        );
        output[name] = value.clone();
    }
    Ok(())
}
fn date(output: &mut Value, input: &Value, name: &str) -> Result<()> {
    if let Some(value) = input.get(name).filter(|value| !value.is_null()) {
        let parsed =
            chrono::DateTime::parse_from_rfc3339(value.as_str().context("Invalid export date")?)
                .map_err(|_| anyhow::anyhow!("Invalid export date"))?;
        output[name] = Value::String(
            parsed
                .with_timezone(&chrono::Utc)
                .to_rfc3339_opts(chrono::SecondsFormat::Millis, true),
        );
    }
    Ok(())
}
fn texts(
    output: &mut Value,
    input: &Value,
    names: &[&str],
    key: &[u8],
    required: bool,
) -> Result<()> {
    ensure!(
        input.is_null() || input.is_object(),
        "Invalid encrypted export section"
    );
    for name in names {
        if let Some(value) = input.get(name).filter(|value| !value.is_null()) {
            let encrypted = value.as_str().context("Invalid encrypted export field")?;
            let plain = crate::server::decrypt(encrypted, key)?;
            let text = std::str::from_utf8(&plain)
                .map_err(|_| anyhow::anyhow!("Export field is not UTF-8"))?;
            output[name] = Value::String(text.to_owned());
        } else if required {
            output[name] = Value::String(String::new());
        }
    }
    Ok(())
}
fn array<'a>(value: &'a Value, name: &str) -> Result<&'a [Value]> {
    match value.get(name) {
        None | Some(Value::Null) => Ok(&[]),
        Some(value) => value
            .as_array()
            .map(Vec::as_slice)
            .context("Invalid encrypted export array"),
    }
}

fn section(kind: u64) -> Result<&'static str> {
    Ok(match kind {
        1 => "login",
        2 => "secureNote",
        3 => "card",
        4 => "identity",
        5 => "sshKey",
        6 => "bankAccount",
        7 => "driversLicense",
        8 => "passport",
        _ => anyhow::bail!("Unsupported personal export item type"),
    })
}

/// Keeps one personal item encrypted for the account-restricted JSON format.
pub(crate) fn account_cipher(raw: &Value) -> Result<Json> {
    server::validate_identifier(raw["id"].as_str().context("Missing export item ID")?)?;
    let kind = raw["type"].as_u64().context("Missing export item type")?;
    ensure!(
        raw["viewPassword"].is_null() || raw["viewPassword"].as_bool() == Some(true),
        "An export item restricts sensitive access"
    );
    let mut value = Json(json!({"organizationId":null,"collectionIds":null}));
    let sealed = raw["data"]
        .as_str()
        .is_some_and(|data| data.contains("\"format_version\""));
    let content: &[&str] = if sealed {
        &["data"]
    } else {
        &["name", "notes", "fields", "passwordHistory", section(kind)?]
    };
    for name in [
        "id",
        "folderId",
        "type",
        "reprompt",
        "favorite",
        "key",
        "creationDate",
        "revisionDate",
        "deletedDate",
        "archivedDate",
    ]
    .iter()
    .chain(content)
    {
        if let Some(field) = raw.get(*name).filter(|field| !field.is_null()) {
            value.0[*name] = field.clone();
        }
    }
    Ok(value)
}

/// Writes `data.json` and every exported item's attachments into an already opened new file.
pub(crate) fn zip(
    session: &mut server::Session,
    password: &str,
    file: &mut std::fs::File,
    control: &TransferControl,
) -> Result<TransferSummary> {
    use std::io::Write;
    use zip::{ZipWriter, write::SimpleFileOptions};

    let data = session.export_data(password, vault_transfer::TransferFormat::Json, "")?;
    let mut summary = data.summary;
    let document = Json(serde_json::from_slice(&data.bytes)?);
    let options = SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
    let mut writer = ZipWriter::new(file);
    writer.start_file("data.json", options)?;
    writer.write_all(&data.bytes)?;
    let mut total = data.bytes.len() as u64;
    for row in document.0["items"]
        .as_array()
        .context("Invalid export items")?
    {
        control.check()?;
        let id = row["id"].as_str().context("Missing export item ID")?;
        // The master password was verified above, which also satisfies an item reprompt.
        if session.item_access(id) != server::ItemAccess::Allowed {
            session.verify_item(id, password)?;
        }
        let mut names = std::collections::HashSet::new();
        for attachment in session.attachments(id)? {
            let bytes = session
                .attachment_bytes(id, &attachment.id, control)
                .with_context(|| format!("Cannot export attachment {}", attachment.file_name))?;
            total = total.saturating_add(bytes.len() as u64);
            ensure!(
                total <= vault_transfer::MAX_ZIP_BYTES,
                "Export exceeds 1 GiB"
            );
            let base = vault_transfer::safe_entry_name(&attachment.file_name);
            let mut name = base.clone();
            let mut count = 0;
            while !names.insert(name.to_lowercase()) {
                count += 1;
                name = match base.rsplit_once('.') {
                    Some((stem, suffix)) => format!("{stem}_{count}.{suffix}"),
                    None => format!("{base}_{count}"),
                };
            }
            writer.start_file(format!("attachments/{id}/{name}"), options)?;
            writer.write_all(&bytes)?;
            summary.attachments += 1;
        }
        session.clear_item_verification();
    }
    writer.finish()?.sync_all()?;
    Ok(summary)
}

pub(crate) fn cipher(raw: &Value, key: &[u8]) -> Result<Json> {
    if key.len() != 64 {
        use bitwarden_crypto::{BitwardenLegacyKeyBytes, SymmetricCryptoKey};
        ensure!(
            matches!(
                SymmetricCryptoKey::try_from(&BitwardenLegacyKeyBytes::from(key))?,
                SymmetricCryptoKey::XAes256GcmKey(_)
            ),
            "Unsupported export item key"
        );
    }
    ensure!(
        !raw["data"]
            .as_str()
            .is_some_and(|data| data.contains("\"format_version\"")),
        "Sealed-data ciphers require supported blob decoding before export"
    );
    ensure!(
        raw["data"].is_null() || raw["data"].is_string(),
        "Unsupported encrypted export data"
    );
    let id = raw["id"].as_str().context("Missing export item ID")?;
    crate::server::validate_identifier(id)?;
    let kind = raw["type"].as_u64().context("Missing export item type")?;
    let reprompt = if raw["reprompt"].is_null() {
        0
    } else {
        raw["reprompt"]
            .as_u64()
            .context("Invalid export verification policy")?
    };
    ensure!(reprompt <= 1, "Unsupported export verification policy");
    ensure!(
        raw["viewPassword"].is_null() || raw["viewPassword"].as_bool() == Some(true),
        "An export item restricts sensitive access"
    );
    let favorite = if raw["favorite"].is_null() {
        false
    } else {
        raw["favorite"]
            .as_bool()
            .context("Invalid export favorite")?
    };
    let mut value = Json(
        json!({"id":id,"type":kind,"name":"","favorite":favorite,"reprompt":reprompt,"collectionIds":null,"fields":[],"passwordHistory":[]}),
    );
    texts(&mut value.0, raw, &["name"], key, true)?;
    texts(&mut value.0, raw, &["notes"], key, false)?;
    for field in ["folderId", "organizationId"] {
        optional(&mut value.0, raw, field)?;
    }
    if let Some(folder) = value.0["folderId"].as_str() {
        crate::server::validate_identifier(folder)?;
    }
    for name in [
        "creationDate",
        "revisionDate",
        "deletedDate",
        "archivedDate",
    ] {
        date(&mut value.0, raw, name)?;
    }
    ensure!(
        raw["isArchived"].as_bool() != Some(true) || value.0["archivedDate"].is_string(),
        "Archived export item has no archive date; sync before exporting"
    );
    if !raw["fields"].is_null() {
        let mut fields = Json(Value::Array(Vec::new()));
        for row in array(raw, "fields")? {
            ensure!(row.is_object(), "Invalid custom export field");
            let kind = row["type"]
                .as_u64()
                .context("Missing custom export field type")?;
            ensure!(kind <= 3, "Unsupported custom export field type");
            let mut field = Json(json!({"type":kind}));
            texts(&mut field.0, row, &["name", "value"], key, false)?;
            optional(&mut field.0, row, "linkedId")?;
            fields
                .0
                .as_array_mut()
                .expect("Initialized fields")
                .push(std::mem::take(&mut field.0));
        }
        value.0["fields"] = std::mem::take(&mut fields.0);
    }
    if !raw["passwordHistory"].is_null() {
        let mut history = Json(Value::Array(Vec::new()));
        for row in array(raw, "passwordHistory")? {
            ensure!(row.is_object(), "Invalid password export history");
            let mut entry = Json(json!({}));
            texts(&mut entry.0, row, &["password"], key, true)?;
            date(&mut entry.0, row, "lastUsedDate")?;
            history
                .0
                .as_array_mut()
                .expect("Initialized history")
                .push(std::mem::take(&mut entry.0));
        }
        value.0["passwordHistory"] = std::mem::take(&mut history.0);
    }
    let section = section(kind)?;
    let input = &raw[section];
    ensure!(
        input.is_null() || input.is_object(),
        "Invalid encrypted item export section"
    );
    let mut payload = Json(json!({}));
    match kind {
        1 => {
            texts(
                &mut payload.0,
                input,
                &["username", "password", "totp"],
                key,
                false,
            )?;
            optional(&mut payload.0, input, "httpAuthenticationEnabled")?;
            let mut uris = Json(Value::Array(Vec::new()));
            for row in array(input, "uris")? {
                ensure!(row.is_object(), "Invalid export URI");
                let mut uri = Json(json!({}));
                texts(&mut uri.0, row, &["uri"], key, false)?;
                if uri.0["uri"].as_str().is_none_or(str::is_empty) {
                    continue;
                }
                optional(&mut uri.0, row, "match")?;
                uris.0
                    .as_array_mut()
                    .expect("Initialized URIs")
                    .push(std::mem::take(&mut uri.0));
            }
            payload.0["uris"] = std::mem::take(&mut uris.0);
            let mut credentials = Json(Value::Array(Vec::new()));
            for row in array(input, "fido2Credentials")? {
                ensure!(row.is_object(), "Invalid export passkey");
                let mut credential = Json(json!({}));
                texts(
                    &mut credential.0,
                    row,
                    &[
                        "credentialId",
                        "keyType",
                        "keyAlgorithm",
                        "keyCurve",
                        "keyValue",
                        "rpId",
                        "counter",
                    ],
                    key,
                    true,
                )?;
                texts(
                    &mut credential.0,
                    row,
                    &[
                        "userHandle",
                        "userName",
                        "rpName",
                        "userDisplayName",
                        "discoverable",
                    ],
                    key,
                    false,
                )?;
                let counter = credential.0["counter"]
                    .as_str()
                    .context("Missing passkey counter")?
                    .parse::<u64>()
                    .map_err(|_| anyhow::anyhow!("Invalid export passkey counter"))?;
                credential.0["counter"] = Value::String(counter.to_string());
                credential.0["discoverable"] = Value::String(
                    if credential.0["discoverable"]
                        .as_str()
                        .is_some_and(|value| value.eq_ignore_ascii_case("true"))
                    {
                        "true"
                    } else {
                        "false"
                    }
                    .to_owned(),
                );
                date(&mut credential.0, row, "creationDate")?;
                credentials
                    .0
                    .as_array_mut()
                    .expect("Initialized passkeys")
                    .push(std::mem::take(&mut credential.0));
            }
            payload.0["fido2Credentials"] = std::mem::take(&mut credentials.0);
        }
        2 => {
            let note = if input["type"].is_null() {
                0
            } else {
                input["type"]
                    .as_u64()
                    .context("Invalid secure note export type")?
            };
            ensure!(note == 0, "Unsupported secure note export type");
            payload.0["type"] = 0.into();
        }
        5 => texts(
            &mut payload.0,
            input,
            &["privateKey", "publicKey", "keyFingerprint"],
            key,
            true,
        )?,
        _ => {
            let fields = match kind {
                3 => structured::Card::FIELDS,
                4 => structured::Identity::FIELDS,
                6 => structured::BankAccount::FIELDS,
                7 => structured::DriversLicense::FIELDS,
                8 => structured::Passport::FIELDS,
                _ => unreachable!("Structured export kind"),
            };
            for field in fields {
                texts(&mut payload.0, input, &[field.key], key, false)?;
            }
        }
    }
    value.0[section] = std::mem::take(&mut payload.0);
    Ok(value)
}
