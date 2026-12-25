//! Personal-vault import: plaintext export documents are re-encrypted through the creation path.
use super::*;
use crate::{
    creation::Destination,
    structured,
    vault_transfer::{Archive, Json, TransferControl, TransferFormat, TransferSummary},
};

struct Prepared {
    body: Value,
    folder: Option<usize>,
    files: Vec<(usize, String)>,
}

fn rows<'a>(value: &'a Value, name: &str) -> Result<&'a [Value]> {
    match &value[name] {
        Value::Null => Ok(&[]),
        Value::Array(rows) => Ok(rows),
        _ => bail!("Expected an array property in the imported record"),
    }
}

fn plain<'a>(value: &'a Value, name: &str) -> Result<&'a str> {
    match &value[name] {
        Value::Null => Ok(""),
        Value::String(text) => Ok(text),
        _ => bail!("Expected a text property in the imported record"),
    }
}

/// Encrypts the named text properties; absent and empty values stay absent.
fn seal_texts(output: &mut Value, input: &Value, names: &[&str], key: &[u8]) -> Result<()> {
    for name in names {
        let text = plain(input, name)?;
        if !text.is_empty() {
            output[*name] = encrypt(text.as_bytes(), key)?.into();
        }
    }
    Ok(())
}

/// Encrypts one plaintext export row into the classic cipher wire shape.
fn wire_cipher(row: &Value, kind: Kind, key: &[u8]) -> Result<Value> {
    let reprompt = match &row["reprompt"] {
        Value::Null => 0,
        value => value
            .as_u64()
            .filter(|value| *value <= 1)
            .context("Unsupported verification policy")?,
    };
    let name = plain(row, "name")?;
    let name = if name.trim_matches(crate::search::whitespace).is_empty() {
        "--"
    } else {
        name
    };
    let mut body = json!({
        "type":cipher_type(kind),
        "organizationId":null,
        "name":encrypt(name.as_bytes(), key)?,
        "notes":encrypt(plain(row, "notes")?.as_bytes(), key)?,
        "favorite":row["favorite"].as_bool().unwrap_or(false),
        "reprompt":reprompt,
    });
    if !plain(row, "archivedDate")?.is_empty() {
        body["archivedDate"] = row["archivedDate"].clone();
    }
    let mut fields = Vec::new();
    for field in rows(row, "fields")? {
        let mut output = json!({
            "type":field["type"].as_u64().filter(|kind| *kind <= 3).context("Unsupported custom field type")?,
            "linkedId":field["linkedId"],
        });
        seal_texts(&mut output, field, &["name", "value"], key)?;
        fields.push(output);
    }
    body["fields"] = fields.into();
    let mut history = Vec::new();
    for entry in rows(row, "passwordHistory")?.iter().take(5) {
        let used = plain(entry, "lastUsedDate")?;
        let used = if used.is_empty() {
            chrono::Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Millis, true)
        } else {
            used.to_owned()
        };
        history.push(json!({
            "password":encrypt(plain(entry, "password")?.as_bytes(), key)?,
            "lastUsedDate":used,
        }));
    }
    body["passwordHistory"] = history.into();
    let (section, names): (&str, Vec<&str>) = match kind {
        Kind::Login => ("login", vec!["username", "password", "totp"]),
        Kind::Note => ("secureNote", vec![]),
        Kind::Ssh => ("sshKey", vec!["privateKey", "publicKey", "keyFingerprint"]),
        Kind::Card => ("card", keys(structured::Card::FIELDS)),
        Kind::Identity => ("identity", keys(structured::Identity::FIELDS)),
        Kind::BankAccount => ("bankAccount", keys(structured::BankAccount::FIELDS)),
        Kind::DriversLicense => ("driversLicense", keys(structured::DriversLicense::FIELDS)),
        Kind::Passport => ("passport", keys(structured::Passport::FIELDS)),
        Kind::Passkey => bail!("Unsupported imported item type"),
    };
    let input = &row[section];
    ensure!(
        input.is_null() || input.is_object(),
        "Invalid imported item details"
    );
    let mut output = json!({});
    seal_texts(&mut output, input, &names, key)?;
    if kind == Kind::Note {
        output["type"] = 0.into();
    }
    if kind == Kind::Login {
        for name in ["httpAuthenticationEnabled", "passwordRevisionDate"] {
            if !input[name].is_null() {
                output[name] = input[name].clone();
            }
        }
        let mut uris = Vec::new();
        for uri in rows(input, "uris")? {
            let text = plain(uri, "uri")?;
            if text.is_empty() {
                continue;
            }
            uris.push(json!({
                "uri":encrypt(text.as_bytes(), key)?,
                "match":uri["match"],
                "uriChecksum":encrypt(STANDARD.encode(Sha256::digest(text.as_bytes())).as_bytes(), key)?,
            }));
        }
        output["uris"] = uris.into();
        let mut credentials = Vec::new();
        for credential in rows(input, "fido2Credentials")? {
            let mut sealed = json!({"creationDate":credential["creationDate"]});
            seal_texts(
                &mut sealed,
                credential,
                &[
                    "credentialId",
                    "keyType",
                    "keyAlgorithm",
                    "keyCurve",
                    "keyValue",
                    "rpId",
                    "counter",
                    "userHandle",
                    "userName",
                    "rpName",
                    "userDisplayName",
                    "discoverable",
                ],
                key,
            )?;
            credentials.push(sealed);
        }
        output["fido2Credentials"] = credentials.into();
    }
    body[section] = output;
    Ok(body)
}

fn keys(fields: &[structured::Field]) -> Vec<&'static str> {
    fields.iter().map(|field| field.key).collect()
}

impl Session {
    /// Imports a JSON, CSV or encrypted JSON file into the personal server vault.
    pub(crate) fn import_file(
        &mut self,
        bytes: &[u8],
        format: TransferFormat,
        file_password: &str,
        control: &TransferControl,
    ) -> Result<TransferSummary> {
        ensure!(
            bytes.len() <= crate::vault_transfer::MAX_BYTES,
            "Import exceeds the supported size"
        );
        let parse = |bytes: &[u8]| -> Result<Json> {
            Ok(Json(
                serde_json::from_slice(bytes)
                    .map_err(|_| anyhow::anyhow!("Invalid import JSON"))?,
            ))
        };
        let document = match format {
            TransferFormat::Csv => crate::vault_transfer::csv_document(bytes)?,
            TransferFormat::Json => {
                let document = parse(bytes)?;
                if document.0["encrypted"] == true {
                    ensure!(
                        document.0["passwordProtected"] != true,
                        "Choose the password-protected format for this file"
                    );
                    self.open_account_export(&document.0)?
                } else {
                    document
                }
            }
            TransferFormat::PasswordProtectedJson => {
                parse(&crate::protected_transfer::unprotect(bytes, file_password)?)?
            }
        };
        control.check()?;
        self.import_document(&document.0, None, control)
    }

    pub(crate) fn import_zip(
        &mut self,
        path: &std::path::Path,
        control: &TransferControl,
    ) -> Result<TransferSummary> {
        let (mut archive, document) = Archive::open(path)?;
        control.check()?;
        self.import_document(&document.0, Some(&mut archive), control)
    }

    /// Decrypts an account-restricted export after proving it belongs to this account key.
    fn open_account_export(&self, document: &Value) -> Result<Json> {
        let validation = document["encKeyValidation_DO_NOT_EDIT"]
            .as_str()
            .context("Encrypted export has no key validation value")?;
        decrypt(validation, &self.key).map_err(|_| {
            anyhow::anyhow!(
                "This encrypted export belongs to a different account or an earlier account key; nothing was imported"
            )
        })?;
        ensure!(
            rows(document, "collections")?.is_empty(),
            "Organization imports are not supported"
        );
        let mut output = Json(json!({"encrypted":false,"folders":[],"items":[]}));
        for folder in rows(document, "folders")? {
            let name = field(folder, "name", &self.key)?;
            output.0["folders"]
                .as_array_mut()
                .expect("Initialized folders")
                .push(json!({"id":folder["id"],"name":name}));
        }
        for row in rows(document, "items")? {
            ensure!(row.is_object(), "Invalid imported item");
            ensure!(
                row["organizationId"].is_null(),
                "Organization items are not supported"
            );
            let mut raw = Json(row.clone());
            let object = raw.0.as_object_mut().context("Invalid imported item")?;
            if !object
                .get("data")
                .and_then(Value::as_str)
                .is_some_and(|data| data.contains("\"format_version\""))
            {
                object.remove("data");
            }
            let mut hydrated = Json(Self::hydrate_cipher(
                &raw.0,
                self.modern.as_ref(),
                &self.organization_context,
            )?);
            let key = self.item_key(&hydrated.0)?;
            hydrated
                .0
                .as_object_mut()
                .context("Invalid imported item")?
                .remove("data");
            let mut item = crate::server_export::cipher(&hydrated.0, &key)?;
            output.0["items"]
                .as_array_mut()
                .expect("Initialized items")
                .push(std::mem::take(&mut item.0));
        }
        Ok(output)
    }

    fn import_document(
        &mut self,
        document: &Value,
        mut archive: Option<&mut Archive>,
        control: &TransferControl,
    ) -> Result<TransferSummary> {
        // Current policies and a fresh baseline for confirming what the server created.
        self.sync()
            .context("Sync failed; nothing was imported. Importing requires the server")?;
        self.validate_creation(&Destination::Personal)?;
        ensure!(
            document["encrypted"].is_null() || document["encrypted"] == false,
            "Choose an unencrypted Bitwarden JSON export"
        );
        ensure!(
            rows(document, "collections")?.is_empty(),
            "Organization imports are not supported"
        );
        ensure!(document["items"].is_array(), "Import has no items array");
        let mut folders = Vec::new();
        let mut folder_index = HashMap::new();
        for folder in rows(document, "folders")? {
            let (id, name) = (plain(folder, "id")?, plain(folder, "name")?);
            crate::folders::validate_path(name)?;
            // Items with files find their new folder by name, so equal names share one folder.
            let same = archive
                .as_ref()
                .and_then(|_| folders.iter().position(|folder| folder == name));
            ensure!(
                !id.is_empty()
                    && folder_index
                        .insert(id, same.unwrap_or(folders.len()))
                        .is_none(),
                "Missing or duplicate imported folder ID"
            );
            if same.is_none() {
                folders.push(name.to_owned());
            }
        }
        let mut prepared = Vec::new();
        let mut excluded = 0;
        for (index, row) in rows(document, "items")?.iter().enumerate() {
            let item = (|| -> Result<Option<Prepared>> {
                ensure!(row.is_object(), "Invalid imported item");
                ensure!(
                    row["organizationId"].is_null(),
                    "Organization items are not supported"
                );
                ensure!(
                    row["data"].is_null() && row["key"].is_null(),
                    "Encrypted cipher data is not a plaintext export"
                );
                let kind = crate::vault_transfer::kind(
                    row["type"]
                        .as_i64()
                        .context("Imported item type is missing")?,
                )?;
                if !self
                    .organization_directory
                    .as_ref()
                    .is_some_and(|directory| directory.creation_kind_allowed(kind))
                {
                    return Ok(None);
                }
                let mut key = Zeroizing::new(vec![0; 64]);
                OsRng.fill_bytes(&mut key);
                let seed = self.creation_seed(kind, &Destination::Personal, &key)?;
                let mut body = wire_cipher(row, kind, &key)?;
                body["key"] = seed["key"].clone();
                let body = self.finish_cipher(body, Some(&seed))?;
                let files = archive
                    .as_ref()
                    .and_then(|archive| archive.files.get(row["id"].as_str()?))
                    .cloned()
                    .unwrap_or_default();
                Ok(Some(Prepared {
                    body,
                    folder: row["folderId"]
                        .as_str()
                        .and_then(|id| folder_index.get(id))
                        .copied(),
                    files,
                }))
            })()
            .with_context(|| format!("Import item {} failed; nothing was imported", index + 1))?;
            match item {
                Some(item) => prepared.push(item),
                None => excluded += 1,
            }
        }
        ensure!(
            !prepared.is_empty() || !folders.is_empty(),
            "Nothing to import; {excluded} items are restricted by organization policy"
        );
        ensure!(
            self.premium || prepared.iter().all(|item| item.files.is_empty()),
            "Premium is required to import attachments; nothing was imported"
        );
        let (with_files, bulk): (Vec<_>, Vec<_>) = prepared
            .into_iter()
            .partition(|item| !item.files.is_empty());
        let mut summary = TransferSummary {
            items: 0,
            folders: folders.len(),
            excluded,
            attachments: 0,
        };
        control.check()?;
        self.refresh_access()?;
        control.begin_commit()?;
        let old_folders: std::collections::HashSet<_> = self.folders.keys().cloned().collect();
        if !bulk.is_empty() || !folders.is_empty() {
            self.post_import(&folders, &bulk)?;
            summary.items = bulk.len();
        }
        let total = bulk.len() + with_files.len();
        for item in with_files {
            let archive = archive.as_deref_mut().context("Missing ZIP archive")?;
            self.import_with_files(item, &folders, &old_folders, archive, &mut summary)
                .with_context(|| {
                    format!(
                        "Import stopped partway after {} of {total} items and {} attachments. Review your vault before importing again, or those will be duplicated",
                        summary.items, summary.attachments
                    )
                })?;
        }
        Ok(summary)
    }

    /// Sends the bulk request exactly once and confirms the new records through Sync.
    fn post_import(&mut self, folders: &[String], items: &[Prepared]) -> Result<()> {
        let mut names = Vec::with_capacity(folders.len());
        for name in folders {
            names.push(json!({"name":encrypt(name.as_bytes(), &self.key)?}));
        }
        let relationships: Vec<_> = items
            .iter()
            .enumerate()
            .filter_map(|(index, item)| Some(json!({"key":index,"value":item.folder?})))
            .collect();
        let request = json!({
            "ciphers":items.iter().map(|item| &item.body).collect::<Vec<_>>(),
            "folders":names,
            "folderRelationships":relationships,
        });
        let ciphers: std::collections::HashSet<_> = self.raw.keys().cloned().collect();
        let old_folders = self.folders.len();
        let sent = self.authorized(|session| {
            session
                .client
                .post(format!("{}/ciphers/import", session.endpoints.api))
                .timeout(Duration::from_secs(300))
                .json(&request)
        });
        let unanswered = match sent {
            Ok(response) if response.status().is_success() => None,
            Ok(response) if response.status().is_client_error() => bail!(
                "Server rejected the import ({}); nothing was imported",
                response.status()
            ),
            Ok(response) => Some(format!("Server returned {}", response.status())),
            Err(error) if error.is_connect() => {
                bail!("Could not connect to the server; nothing was imported")
            }
            Err(_) => Some("The server did not answer".to_owned()),
        };
        let synced = self.sync();
        let added = self
            .data
            .items
            .iter()
            .filter(|item| !ciphers.contains(&item.id) && !item.decryption_failure)
            .count();
        if let Some(problem) = unanswered {
            let state = match synced {
                Ok(()) => format!("Sync shows {added} new items of {} sent", items.len()),
                Err(error) => format!("Sync also failed: {error:#}"),
            };
            bail!(
                "{problem} after the import was sent, so it may have succeeded. Do not import again before checking your vault. {state}"
            );
        }
        synced.context(
            "The server accepted the import but Sync failed. Do not import again; Sync to see it",
        )?;
        ensure!(
            added >= items.len() && self.folders.len() >= old_folders + folders.len(),
            "The server accepted the import but Sync does not show all of it. Review your vault before importing again"
        );
        Ok(())
    }

    /// Creates one item on its own, which returns the ID its attachments need.
    fn import_with_files(
        &mut self,
        mut item: Prepared,
        folders: &[String],
        old_folders: &std::collections::HashSet<String>,
        archive: &mut Archive,
        summary: &mut TransferSummary,
    ) -> Result<()> {
        if let Some(index) = item.folder {
            let folder = self
                .folders
                .iter()
                .find(|(id, name)| !old_folders.contains(*id) && **name == folders[index])
                .map(|(id, _)| id.clone())
                .context("Imported folder is missing after Sync")?;
            item.body["folderId"] = folder.into();
        }
        let created = self.request(Method::POST, "/ciphers", Some(&item.body))?;
        let id = required(&created, "id")?.to_owned();
        validate_identifier(&id)?;
        self.sync()?;
        ensure!(
            self.raw.contains_key(&id),
            "Created item was not confirmed after Sync"
        );
        summary.items += 1;
        for (index, name) in item.files {
            let bytes = archive.read(index, attachments::MAX_FILE_BYTES)?;
            // The user supplied this item, so its reprompt does not block attaching its own files.
            self.verified_item = Some(id.clone());
            let uploaded = self.upload_attachment(&id, &name, &bytes, &TransferControl::default());
            self.clear_item_verification();
            uploaded.with_context(|| format!("Cannot upload attachment {name}"))?;
            summary.attachments += 1;
        }
        Ok(())
    }
}
