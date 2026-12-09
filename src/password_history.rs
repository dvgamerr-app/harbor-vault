//! Zeroizing item history and the source cipher service's change ordering.
use crate::{
    custom_fields::FieldType,
    vault::{Item, Kind},
};
use anyhow::{Context, Result};
use chrono::{DateTime, Utc};
use serde_json::Value;
use zeroize::Zeroizing;

/// A historical secret is kept outside general vault display snapshots.
#[derive(Clone)]
pub struct Entry {
    pub password: Zeroizing<String>,
    pub last_used: Option<DateTime<Utc>>,
}
impl std::fmt::Debug for Entry {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Entry")
            .field("password", &"[REDACTED]")
            .field("last_used", &self.last_used)
            .finish()
    }
}
impl Entry {
    pub(crate) fn new(password: Zeroizing<String>, date: &Value) -> Result<Self> {
        let last_used = if date.is_null() {
            None
        } else {
            let date = date
                .as_str()
                .context("Password history date must be text")?;
            if date.is_empty() {
                None
            } else {
                Some(
                    DateTime::parse_from_rfc3339(date)
                        .context("Invalid password history date")?
                        .with_timezone(&Utc),
                )
            }
        };
        Ok(Self {
            password,
            last_used,
        })
    }
}

pub(crate) fn login_password_changed(old: &Item, updated: &Item) -> bool {
    old.kind == Kind::Login
        && updated.kind == Kind::Login
        && !old.secret.is_empty()
        && old.secret != updated.secret
}

/// Returns newest first, including the source's first-name-match rule for duplicates.
pub(crate) fn changed_values(old: &Item, updated: &Item) -> Vec<Zeroizing<String>> {
    let mut values = Vec::new();
    if login_password_changed(old, updated) {
        values.push(Zeroizing::new(old.secret.clone()));
    }
    let before = old.custom_fields.as_deref().unwrap_or_default();
    let after = updated.custom_fields.as_deref().unwrap_or(before);
    for field in before.iter().filter(|field| {
        field.kind == FieldType::Hidden
            && !field.name.is_empty()
            && field.value.as_ref().is_some_and(|value| !value.is_empty())
    }) {
        let matched = after.iter().find(|next| {
            next.kind == FieldType::Hidden && !next.name.is_empty() && next.name == field.name
        });
        if matched.is_none_or(|next| next.value != field.value) {
            values.push(Zeroizing::new(format!(
                "{}: {}",
                field.name,
                field.value.as_deref().unwrap_or_default()
            )));
        }
    }
    values.reverse();
    values
}
