//! When an item was created and changed, as its stored record states it.
use anyhow::{Context, Result};
use chrono::{DateTime, Utc};
use serde_json::Value;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ItemDates {
    pub edited: Option<DateTime<Utc>>,
    pub created: Option<DateTime<Utc>>,
    pub password: Option<DateTime<Utc>>,
}
impl ItemDates {
    pub(crate) fn read(record: &Value) -> Result<Self> {
        Ok(Self {
            edited: date(&record["revisionDate"])?,
            created: date(&record["creationDate"])?,
            password: date(&record["login"]["passwordRevisionDate"])?,
        })
    }
}

fn date(value: &Value) -> Result<Option<DateTime<Utc>>> {
    match value.as_str() {
        None | Some("") => Ok(None),
        Some(text) => Ok(Some(
            DateTime::parse_from_rfc3339(text)
                .context("Invalid item date")?
                .with_timezone(&Utc),
        )),
    }
}
