//! What the account settings show about the signed-in account.
use crate::password_prelogin::property;
use anyhow::{Context, Result};
use chrono::{DateTime, Local, Utc};
use serde_json::Value;

#[derive(Clone, Debug)]
pub enum AccountPage {
    Fingerprint(String),
    Devices(Vec<Device>),
    Delete {
        owns_organizations: bool,
        /// False when a code from an email replaces the password.
        has_password: bool,
    },
}

#[derive(Clone, Debug)]
pub struct Device {
    pub name: String,
    pub current: bool,
    pub trusted: bool,
    /// The device waits for its login request to be answered.
    pub pending: bool,
    pub first_login: DateTime<Utc>,
    pub last_activity: Option<DateTime<Utc>>,
}
impl Device {
    pub(crate) fn from_wire(row: &Value, current: &str) -> Result<Self> {
        let first_login = date(property(row, "CreationDate"))?.context("Missing device date")?;
        let kind = property(row, "Type")
            .as_u64()
            .context("Missing device type")?;
        Ok(Self {
            name: type_name(kind),
            current: property(row, "Identifier").as_str() == Some(current),
            trusted: property(row, "IsTrusted").as_bool() == Some(true),
            pending: !property(row, "DevicePendingAuthRequest").is_null(),
            first_login,
            last_activity: date(property(row, "LastActivityDate"))?,
        })
    }

    /// This device, waiting devices, then the most recently used ones.
    pub(crate) fn order(&self) -> impl Ord + use<> {
        use std::cmp::Reverse;
        (
            Reverse(self.current),
            Reverse(self.pending),
            Reverse(self.last_activity),
            Reverse(self.first_login),
        )
    }

    /// How long ago the device was used, in calendar days.
    pub fn activity(&self) -> Option<&'static str> {
        let used = self.last_activity?.with_timezone(&Local).date_naive();
        let days = (Local::now().date_naive() - used).num_days();
        Some(match days {
            ..=0 => "Today",
            1..7 => "Past 7 days",
            7..14 => "Past 14 days",
            14..30 => "Past 30 days",
            _ => "Over 30 days ago",
        })
    }
}

fn date(value: &Value) -> Result<Option<DateTime<Utc>>> {
    value
        .as_str()
        .map(|text| {
            Ok(DateTime::parse_from_rfc3339(text)
                .context("Invalid device date")?
                .with_timezone(&Utc))
        })
        .transpose()
}

fn type_name(kind: u64) -> String {
    let (category, platform) = match kind {
        0 => ("Mobile", "Android"),
        1 => ("Mobile", "iOS"),
        2 => ("Extension", "Chrome"),
        3 => ("Extension", "Firefox"),
        4 => ("Extension", "Opera"),
        5 => ("Extension", "Edge"),
        6 => ("Desktop", "Windows"),
        7 => ("Desktop", "macOS"),
        8 => ("Desktop", "Linux"),
        9 => ("Web app", "Chrome"),
        10 => ("Web app", "Firefox"),
        11 => ("Web app", "Opera"),
        12 => ("Web app", "Edge"),
        13 => ("Web app", "IE"),
        15 => ("Mobile", "Amazon"),
        16 => ("Desktop", "Windows UWP"),
        17 => ("Web app", "Safari"),
        18 => ("Web app", "Vivaldi"),
        19 => ("Extension", "Vivaldi"),
        20 => ("Extension", "Safari"),
        21 => return "SDK".into(),
        22 => return "Server".into(),
        23 => ("CLI", "Windows"),
        24 => ("CLI", "macOS"),
        25 => ("CLI", "Linux"),
        26 => ("Web app", "DuckDuckGo"),
        27 => ("Extension", "DuckDuckGo"),
        _ => return "Unknown device".into(),
    };
    format!("{category} - {platform}")
}
