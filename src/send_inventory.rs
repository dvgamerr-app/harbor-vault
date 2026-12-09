//! Account-scoped ciphertext from a complete Send Sync, decrypted only on read.
use crate::{password_prelogin::property, send};
use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use std::collections::{HashMap, HashSet};

#[derive(Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Inventory {
    subject: String,
    complete: bool,
    records: Vec<Value>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pending_deletions: Option<Vec<String>>,
}

fn uuid(value: &str) -> Result<String> {
    Ok(value
        .parse::<bitwarden_core::UserId>()
        .context("Invalid Send account or record UUID")?
        .to_string())
}

fn id(raw: &Value) -> Result<String> {
    uuid(property(raw, "Id").as_str().context("Missing Send UUID")?)
}

fn project(raw: &Value, names: &[&str]) -> Value {
    let mut result = Map::new();
    for name in names {
        let key = format!("{}{}", name[..1].to_ascii_lowercase(), &name[1..]);
        result.insert(key, property(raw, name).clone());
    }
    Value::Object(result)
}

fn projection(raw: &Value) -> Value {
    let mut result = project(
        raw,
        &[
            "Id",
            "AccessId",
            "Name",
            "Notes",
            "Key",
            "Password",
            "Type",
            "AuthType",
            "Emails",
            "MaxAccessCount",
            "AccessCount",
            "Disabled",
            "HideEmail",
            "RevisionDate",
            "DeletionDate",
            "ExpirationDate",
        ],
    );
    for (name, fields) in [
        ("Text", &["Text", "Hidden"][..]),
        ("File", &["Id", "FileName", "Size", "SizeName"][..]),
        ("Data", &["EncryptionVersion", "Data", "Metadata"][..]),
    ] {
        let value = property(raw, name);
        result[name.to_ascii_lowercase()] = if value.is_object() {
            project(value, fields)
        } else {
            value.clone()
        };
    }
    let metadata = property(property(raw, "Data"), "Metadata");
    if metadata.is_object() {
        result["data"]["metadata"] = project(
            metadata,
            &[
                "ItemId",
                "FolderName",
                "CollectionNames",
                "OrganizationName",
                "CreationDate",
                "RevisionDate",
            ],
        );
    }
    result
}

impl Inventory {
    pub(crate) fn uses_deletion_queue(&self) -> bool {
        self.pending_deletions.is_some()
    }

    pub(crate) fn pending_deletions(&self, subject: Option<&str>) -> Result<Vec<String>> {
        self.validate(subject)?;
        Ok(self.pending_deletions.clone().unwrap_or_default())
    }

    pub(crate) fn enqueue_deletion(&mut self, subject: Option<&str>, target: &str) -> Result<()> {
        self.validate(subject)?;
        let target = uuid(target)?;
        let queue = self.pending_deletions.get_or_insert_with(Vec::new);
        if !queue.contains(&target) {
            queue.push(target);
        }
        Ok(())
    }

    pub(crate) fn resolve_deletion(&mut self, subject: Option<&str>, target: &str) -> Result<()> {
        self.validate(subject)?;
        let target = uuid(target)?;
        self.records
            .retain(|raw| !id(raw).is_ok_and(|id| id == target));
        if let Some(queue) = &mut self.pending_deletions {
            queue.retain(|id| id != &target);
        }
        Ok(())
    }

    pub(crate) fn invalidate(&mut self) {
        self.complete = false;
    }

    pub(crate) fn require(&self, subject: Option<&str>, target: Option<&str>) -> Result<()> {
        self.ready(subject)?;
        if let Some(target) = target {
            let target = uuid(target)?;
            ensure!(
                self.records
                    .iter()
                    .any(|raw| id(raw).is_ok_and(|id| id == target)),
                "Send is no longer in this account; Sync again"
            );
        }
        Ok(())
    }

    pub(crate) fn upsert(
        &mut self,
        subject: Option<&str>,
        key: &[u8],
        raw: Value,
    ) -> Result<String> {
        self.ready(subject)?;
        let view = Self::decrypt(&raw, key)?;
        let target = view.id.context("Missing Send UUID")?;
        if let Some(record) = self
            .records
            .iter_mut()
            .find(|raw| id(raw).is_ok_and(|id| id == target))
        {
            *record = raw;
        } else {
            self.records.push(raw);
        }
        Ok(target)
    }

    pub(crate) fn sync(
        previous: Option<&Self>,
        sync: &Value,
        subject: Option<&str>,
    ) -> Result<Option<Self>> {
        let incoming = property(sync, "Sends");
        if incoming.is_null() {
            return previous
                .map(|previous| {
                    previous.validate(subject)?;
                    let mut retained = previous.clone();
                    retained.complete = false;
                    Ok(retained)
                })
                .transpose();
        }
        let incoming = incoming.as_array().context("Invalid Sync Send inventory")?;
        let subject =
            uuid(subject.context("Send Sync requires an authenticated account identity")?)?;
        let pending_deletions = if let Some(previous) = previous {
            previous.validate(Some(&subject))?;
            previous.pending_deletions.clone()
        } else {
            None
        };
        let mut records = Vec::with_capacity(incoming.len());
        let mut positions = HashMap::new();
        for record in incoming {
            if let Ok(id) = id(record) {
                if let Some(&position) = positions.get(&id) {
                    records[position] = record.clone();
                    continue;
                }
                positions.insert(id, records.len());
            }
            records.push(record.clone());
        }
        Ok(Some(Self {
            subject,
            complete: true,
            records,
            pending_deletions,
        }))
    }

    pub(crate) fn validate(&self, subject: Option<&str>) -> Result<()> {
        ensure!(
            uuid(&self.subject)? == self.subject,
            "Noncanonical Send account UUID"
        );
        if let Some(subject) = subject {
            ensure!(
                uuid(subject)? == self.subject,
                "Send inventory belongs to another account"
            );
        }
        if let Some(queue) = &self.pending_deletions {
            let mut unique = HashSet::new();
            for target in queue {
                ensure!(
                    uuid(target)? == *target && unique.insert(target),
                    "Invalid or duplicate queued Send UUID"
                );
            }
        }
        let mut ids = HashSet::new();
        for record in &self.records {
            if let Ok(id) = id(record) {
                ensure!(ids.insert(id), "Duplicate cached Send UUID");
            }
        }
        Ok(())
    }

    fn ready(&self, subject: Option<&str>) -> Result<()> {
        self.validate(subject)?;
        ensure!(
            self.complete,
            "Sync again to load the complete Send inventory"
        );
        Ok(())
    }

    pub(crate) fn decrypt(record: &Value, key: &[u8]) -> Result<send::View> {
        let id = id(record)?;
        let mut view = crate::send_crypto::decrypt(&projection(record), key)?;
        view.id = Some(id);
        Ok(view)
    }

    pub(crate) fn rows(&self, subject: Option<&str>, key: &[u8]) -> Result<Vec<send::Row>> {
        self.ready(subject)?;
        Ok(self
            .records
            .iter()
            .map(|record| match Self::decrypt(record, key) {
                Ok(view) => send::Row::Decrypted(Box::new(view)),
                Err(error) => send::Row::Unavailable {
                    id: id(record).ok(),
                    message: error.to_string(),
                },
            })
            .collect())
    }

    pub(crate) fn view(
        &self,
        subject: Option<&str>,
        key: &[u8],
        target: &str,
    ) -> Result<send::View> {
        self.ready(subject)?;
        let target = uuid(target)?;
        let record = self
            .records
            .iter()
            .find(|record| id(record).is_ok_and(|id| id == target))
            .context("Send is no longer in this account; Sync again")?;
        Self::decrypt(record, key)
    }
}
