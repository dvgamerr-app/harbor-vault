//! Bridge verified blobs into the existing encrypted-field read and editor paths.
use crate::{
    server,
    v2_crypto::{Account, Blob},
    vault_transfer::Json,
};
use anyhow::{Context, Result, ensure};
use base64::{Engine, engine::general_purpose::STANDARD};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};

const SECTIONS: [&str; 8] = [
    "login",
    "secureNote",
    "card",
    "identity",
    "sshKey",
    "bankAccount",
    "driversLicense",
    "passport",
];
const CONTENT_FIELDS: [&str; 12] = [
    "name",
    "notes",
    "login",
    "secureNote",
    "card",
    "identity",
    "sshKey",
    "bankAccount",
    "driversLicense",
    "passport",
    "fields",
    "passwordHistory",
];

#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct State {
    pub keys: Value,
    pub user_id: Option<String>,
}
pub(crate) struct Modern {
    pub account: Account,
    pub state: State,
}
impl Modern {
    pub fn restore(key: &[u8], state: State) -> Result<Self> {
        let account = Account::from_response(key, &state.keys)?;
        server::validate_identifier(
            state
                .user_id
                .as_deref()
                .context("Cached V2 state has no account identifier")?,
        )?;
        Ok(Self { account, state })
    }

    pub fn set_user(&mut self, profile: &Value) -> Result<()> {
        let id = profile["id"]
            .as_str()
            .context("V2 Sync is missing its account identifier")?;
        server::validate_identifier(id)?;
        ensure!(
            self.state.user_id.as_deref().is_none_or(|old| old == id),
            "Sync account identifier changed"
        );
        self.state.user_id = Some(id.to_owned());
        Ok(())
    }

    pub fn hydrate(&self, raw: &Value) -> Result<Value> {
        hydrate(raw, &self.account.scope())
    }

    pub fn seal(&self, projected: Value, source: Option<&Value>) -> Result<Value> {
        seal(
            projected,
            source,
            &self.account.scope(),
            self.state
                .user_id
                .as_deref()
                .context("Missing V2 account identifier")?,
        )
    }
}

pub(crate) fn hydrate(raw: &Value, scope: &crate::v2_crypto::Scope<'_>) -> Result<Value> {
    scope.validate_owner(&raw["organizationId"])?;
    ensure!(
        raw["key"].is_null() || raw["key"].is_string(),
        "Invalid cipher item-key wrapper"
    );
    ensure!(
        raw["partialData"].is_null(),
        "Restricted views cannot be opened as full items"
    );
    let Some(data) = raw.get("data").filter(|v| !v.is_null()) else {
        return Ok(raw.clone());
    };
    let key = scope.item_key(raw["key"].as_str())?;
    let blob = scope.open_blob(
        raw["key"].as_str(),
        data.as_str().context("Invalid V2 cipher data")?,
    )?;
    project_content(raw, &key, Json(blob.content().clone()))
}

fn project_content(raw: &Value, key: &[u8], mut content: Json) -> Result<Value> {
    let kind = content.0["typeData"]["type"]
        .as_str()
        .context("Missing authenticated item type")?
        .to_owned();
    let index = SECTIONS
        .iter()
        .position(|section| *section == kind)
        .context("Unsupported authenticated item type")?;
    let mut section = Json(content.0["typeData"].clone());
    section
        .0
        .as_object_mut()
        .context("Invalid authenticated item data")?
        .remove("type");
    if kind == "secureNote" {
        rename(&mut section.0, "secureNoteType", "type")?;
    }
    if kind == "sshKey" {
        rename(&mut section.0, "fingerprint", "keyFingerprint")?;
    }
    credential_scalars(&mut section.0, true)?;
    crypt(&mut section.0, key, true)?;
    if kind == "login"
        && let Some(uris) = section.0["uris"].as_array_mut()
    {
        for uri in uris {
            if let Some(text) = uri["uri"].as_str() {
                let plain = server::decrypt(text, key)?;
                uri["uriChecksum"] =
                    server::encrypt(STANDARD.encode(Sha256::digest(&plain)).as_bytes(), key)?
                        .into();
            }
        }
    }
    let mut output = raw.clone();
    for name in CONTENT_FIELDS {
        output
            .as_object_mut()
            .context("Invalid cipher")?
            .remove(name);
    }
    for name in ["name", "notes", "fields", "passwordHistory"] {
        if let Some(value) = content.0.get_mut(name) {
            crypt(value, key, true)?;
            output[name] = std::mem::take(value);
        }
    }
    output["type"] = (index as u64 + 1).into();
    output[&kind] = std::mem::take(&mut section.0);
    Ok(output)
}

pub(crate) fn seal(
    mut projected: Value,
    source: Option<&Value>,
    scope: &crate::v2_crypto::Scope<'_>,
    encrypted_for: &str,
) -> Result<Value> {
    let _: bitwarden_core::UserId = encrypted_for
        .parse()
        .context("Invalid cipher encrypting user UUID")?;
    let blob = updated_content(&projected, source, scope)?;
    let key = scope.item_key(projected["key"].as_str())?;
    // Existing attachments and local data remain under the same item key, including parent-key fallback.
    let wrapped = match projected["key"].as_str() {
        Some(key) => Some(key.to_owned()),
        None if source.is_some() => Some(scope.wrap_item_key(&key)?),
        None => None,
    };
    let sealed = scope.seal_blob(&blob, wrapped.as_deref())?;
    for name in CONTENT_FIELDS {
        projected
            .as_object_mut()
            .context("Invalid cipher")?
            .remove(name);
    }
    projected["key"] = sealed.key.into();
    projected["data"] = sealed.data.into();
    projected["encryptedFor"] = encrypted_for.into();
    projected["encryptedByKeyId"] = scope.key_id()?.into();
    if projected["reprompt"].is_null() {
        projected["reprompt"] = 0.into();
    }
    attachments_request(&mut projected)?;
    Ok(projected)
}

pub(crate) fn legacy(
    mut projected: Value,
    source: &Value,
    scope: &crate::v2_crypto::Scope<'_>,
    encrypted_for: &str,
) -> Result<Value> {
    use rand::{RngCore, rngs::OsRng};
    use zeroize::Zeroizing;

    let _: bitwarden_core::UserId = encrypted_for
        .parse()
        .context("Invalid cipher encrypting user UUID")?;
    ensure!(
        projected["organizationId"].is_string() && source["data"].is_string(),
        "Field conversion requires a full organization blob"
    );
    let blob = updated_content(&projected, Some(source), scope)?;
    let content = Json(blob.legacy_content()?);
    let old_key = scope.item_key(source["key"].as_str())?;
    let mut key = Zeroizing::new(old_key.to_vec());
    if source["key"].is_null() {
        key.resize(64, 0);
        OsRng.fill_bytes(&mut key);
        for field in ["attachments", "localData"] {
            if let Some(value) = projected.get_mut(field) {
                server::reencrypt_fields(value, &old_key, &key)?;
            }
        }
    }
    projected["key"] = scope.wrap_item_key(&key)?.into();
    let mut body = project_content(&projected, &key, content)?;
    body.as_object_mut()
        .context("Invalid cipher")?
        .remove("data");
    body["encryptedFor"] = encrypted_for.into();
    body["encryptedByKeyId"] = scope.key_id()?.into();
    attachments_request(&mut body)?;
    Ok(body)
}

pub(crate) fn transfer(
    source: &Value,
    user: &crate::v2_crypto::Scope<'_>,
    destination: &crate::v2_crypto::Scope<'_>,
    organization_id: &str,
    encrypted_for: &str,
) -> Result<Value> {
    use rand::{RngCore, rngs::OsRng};
    use zeroize::Zeroizing;

    ensure!(
        source["organizationId"].is_null(),
        "Only personal items can be transferred"
    );
    ensure!(
        source["attachments"]
            .as_array()
            .is_none_or(|rows| rows.iter().all(|row| row["key"].is_string())),
        "Update legacy attachments before transferring this item"
    );
    destination.validate_owner(&Value::String(organization_id.into()))?;
    let mut projected = hydrate(source, user)?;
    let content = Json(updated_content(&projected, Some(source), user)?.legacy_content()?);
    let old_key = user.item_key(source["key"].as_str())?;
    let key = if source["key"].is_null() {
        let mut key = Zeroizing::new(vec![0; 64]);
        OsRng.fill_bytes(&mut key);
        if let Some(attachments) = projected.get_mut("attachments") {
            server::reencrypt_fields(attachments, &old_key, &key)?;
        }
        key
    } else {
        old_key
    };
    let mut body = project_content(&projected, &key, content)?;
    body.as_object_mut()
        .context("Invalid transfer cipher")?
        .retain(|name, _| {
            CONTENT_FIELDS.contains(&name.as_str())
                || matches!(
                    name.as_str(),
                    "id" | "folderId" | "type" | "favorite" | "reprompt" | "attachments"
                )
        });
    body["favorite"] = source
        .get("favorite")
        .filter(|value| !value.is_null())
        .map(|value| value.as_bool().context("Invalid favorite state"))
        .transpose()?
        .unwrap_or(false)
        .into();
    body["reprompt"] = if source["reprompt"].is_null() {
        0
    } else {
        source["reprompt"]
            .as_u64()
            .filter(|value| *value <= 1)
            .context("Unsupported verification policy")?
    }
    .into();
    let revision = source["revisionDate"]
        .as_str()
        .context("Sync the item before transferring it")?;
    let _ =
        chrono::DateTime::parse_from_rfc3339(revision).context("Invalid source revision date")?;
    body["organizationId"] = organization_id.into();
    body["key"] = destination.wrap_item_key(&key)?.into();
    body["encryptedFor"] = encrypted_for.into();
    body["encryptedByKeyId"] = destination.key_id()?.into();
    body["lastKnownRevisionDate"] = source["revisionDate"].clone();
    // Attachment requests carry their own revision alongside the cipher revision.
    body["revisionDate"] = source["revisionDate"].clone();
    attachments_request(&mut body)?;
    body.as_object_mut()
        .context("Invalid transfer cipher")?
        .remove("revisionDate");
    Ok(body)
}

fn rename(value: &mut Value, from: &str, to: &str) -> Result<()> {
    let object = value.as_object_mut().context("Invalid cipher section")?;
    if let Some(value) = object.remove(from) {
        object.insert(to.to_owned(), value);
    }
    Ok(())
}

fn credential_scalars(section: &mut Value, encrypt: bool) -> Result<()> {
    let Some(rows) = section.get_mut("fido2Credentials").filter(|v| !v.is_null()) else {
        return Ok(());
    };
    for row in rows.as_array_mut().context("Invalid passkey list")? {
        if encrypt {
            let counter = row["counter"]
                .as_u64()
                .context("Invalid authenticated passkey counter")?;
            let discoverable = row["discoverable"]
                .as_bool()
                .context("Invalid authenticated passkey discoverability")?;
            row["counter"] = counter.to_string().into();
            row["discoverable"] = discoverable.to_string().into();
        } else {
            let counter = row["counter"]
                .as_str()
                .context("Missing passkey counter")?
                .parse::<u64>()
                .context("Invalid passkey counter")?;
            let discoverable = row["discoverable"]
                .as_str()
                .context("Missing passkey discoverability")?
                .parse::<bool>()
                .context("Invalid passkey discoverability")?;
            row["counter"] = counter.into();
            row["discoverable"] = discoverable.into();
        }
    }
    Ok(())
}

fn crypt(value: &mut Value, key: &[u8], encrypt: bool) -> Result<()> {
    match value {
        Value::String(text) => {
            let replacement = if encrypt {
                server::encrypt(text.as_bytes(), key)?
            } else {
                let bytes = server::decrypt(text, key)?;
                std::str::from_utf8(&bytes)
                    .context("Invalid UTF-8 cipher content")?
                    .to_owned()
            };
            use zeroize::Zeroize;
            text.zeroize();
            *text = replacement;
        }
        Value::Array(rows) => {
            for row in rows {
                crypt(row, key, encrypt)?;
            }
        }
        Value::Object(object) => {
            for (name, value) in object {
                if !matches!(
                    name.as_str(),
                    "creationDate" | "passwordRevisionDate" | "lastUsedDate"
                ) {
                    crypt(value, key, encrypt)?;
                }
            }
        }
        _ => {}
    }
    Ok(())
}

fn updated_content(
    projected: &Value,
    source: Option<&Value>,
    scope: &crate::v2_crypto::Scope<'_>,
) -> Result<Blob> {
    ensure!(
        projected["partialData"].is_null(),
        "Restricted views cannot be resealed as full items"
    );
    scope.validate_owner(&projected["organizationId"])?;
    ensure!(
        projected["key"].is_null() || projected["key"].is_string(),
        "Invalid cipher item-key wrapper"
    );
    if let Some(source) = source {
        scope.validate_owner(&source["organizationId"])?;
        ensure!(
            source["key"].is_null() || source["key"].is_string(),
            "Invalid source item-key wrapper"
        );
        ensure!(
            source["partialData"].is_null(),
            "Restricted source cannot be resealed as a full item"
        );
    }
    let kind = projected["type"]
        .as_u64()
        .and_then(|i| i.checked_sub(1))
        .and_then(|i| SECTIONS.get(i as usize))
        .context("Unsupported V2 item type")?;
    let key = scope.item_key(projected["key"].as_str())?;
    if let Some(source) = source {
        ensure!(
            scope.item_key(source["key"].as_str())?.as_slice() == key.as_slice(),
            "Changing the cipher item key requires an explicit re-encryption flow"
        );
    }
    let mut content = match source.filter(|raw| !raw["data"].is_null()) {
        Some(raw) => Json(
            scope
                .open_blob(
                    raw["key"].as_str(),
                    raw["data"].as_str().context("Invalid source blob")?,
                )?
                .content()
                .clone(),
        ),
        None => Json(json!({})),
    };
    for name in ["name", "notes", "fields", "passwordHistory"] {
        let mut value = Json(projected[name].clone());
        crypt(&mut value.0, &key, false)?;
        if matches!(name, "fields" | "passwordHistory") && value.0.is_null() {
            value.0 = json!([]);
        }
        content.0[name] = std::mem::take(&mut value.0);
    }
    let mut section = Json(projected[*kind].clone());
    if section.0.is_null() {
        section.0 = json!({});
    }
    crypt(&mut section.0, &key, false)?;
    if *kind == "secureNote" {
        rename(&mut section.0, "type", "secureNoteType")?;
    }
    if *kind == "sshKey" {
        rename(&mut section.0, "keyFingerprint", "fingerprint")?;
    }
    if *kind == "login" {
        credential_scalars(&mut section.0, false)?;
        if let Some(uris) = section.0["uris"].as_array_mut() {
            for uri in uris {
                uri.as_object_mut()
                    .context("Invalid URI")?
                    .remove("uriChecksum");
            }
        }
    }
    section.0["type"] = (*kind).into();
    content.0["typeData"] = std::mem::take(&mut section.0);
    Blob::from_content(std::mem::take(&mut content.0))
}

pub(crate) fn attachments_request(projected: &mut Value) -> Result<()> {
    if let Some(rows) = projected["attachments"].as_array() {
        let mut attachments = json!({});
        for row in rows {
            let id = row["id"]
                .as_str()
                .context("Missing attachment identifier")?;
            server::validate_identifier(id)?;
            let mut value = json!({"fileName":row["fileName"],"lastKnownRevisionDate":projected["revisionDate"]});
            if !row["key"].is_null() {
                value["key"] = row["key"].clone();
            }
            attachments[id] = value;
        }
        projected
            .as_object_mut()
            .context("Invalid cipher")?
            .remove("attachments");
        projected["attachments2"] = attachments;
    }
    Ok(())
}
