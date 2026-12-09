//! Account-bound client event metadata stored in the encrypted server cache.
use anyhow::{Context, Result, ensure};
use bitwarden_core::{OrganizationId, UserId};
use chrono::{DateTime, SecondsFormat, Utc};
use serde::{Deserialize, Serialize};

pub(crate) const BATCH_SIZE: usize = 100;
const MAX_PENDING: usize = 10_000;

/// Client action metadata; no field values are included in event records.
#[derive(Clone, Copy, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CipherEventKind {
    Viewed,
    PasswordRevealed,
    HiddenFieldRevealed,
    CardCodeRevealed,
    PasswordCopied,
    HiddenFieldCopied,
    CardCodeCopied,
    CardNumberRevealed,
    TotpSeedRevealed,
    BankAccountNumberCopied,
    BankAccountPinCopied,
    BankAccountNumberRevealed,
    BankAccountPinRevealed,
    LicenseNumberCopied,
    LicenseNumberRevealed,
    PassportNumberCopied,
    PassportNumberRevealed,
    SwiftCodeCopied,
    SwiftCodeRevealed,
    IbanCopied,
    IbanRevealed,
    NationalIdentificationNumberCopied,
    NationalIdentificationNumberRevealed,
}
impl CipherEventKind {
    /// Maps supported detail fields to the source's copy events.
    pub fn copied(kind: crate::vault::Kind, field: &str) -> Option<Self> {
        use crate::vault::Kind;
        Some(match (kind, field) {
            (Kind::Login, "password") => Self::PasswordCopied,
            (Kind::Card, "code") => Self::CardCodeCopied,
            (Kind::BankAccount, "accountNumber") => Self::BankAccountNumberCopied,
            (Kind::BankAccount, "pin") => Self::BankAccountPinCopied,
            (Kind::BankAccount, "swiftCode") => Self::SwiftCodeCopied,
            (Kind::BankAccount, "iban") => Self::IbanCopied,
            (Kind::DriversLicense, "licenseNumber") => Self::LicenseNumberCopied,
            (Kind::Passport, "passportNumber") => Self::PassportNumberCopied,
            (Kind::Passport, "nationalIdentificationNumber") => {
                Self::NationalIdentificationNumberCopied
            }
            _ => return None,
        })
    }
    /// Maps supported detail fields to the source's Show events; Hide has no event.
    pub fn revealed(kind: crate::vault::Kind, field: &str) -> Option<Self> {
        use crate::vault::Kind;
        Some(match (kind, field) {
            (Kind::Login, "password") => Self::PasswordRevealed,
            (Kind::Login, "totp") => Self::TotpSeedRevealed,
            (Kind::Card, "code") => Self::CardCodeRevealed,
            (Kind::Card, "number") => Self::CardNumberRevealed,
            (Kind::BankAccount, "accountNumber") => Self::BankAccountNumberRevealed,
            (Kind::BankAccount, "pin") => Self::BankAccountPinRevealed,
            (Kind::BankAccount, "swiftCode") => Self::SwiftCodeRevealed,
            (Kind::BankAccount, "iban") => Self::IbanRevealed,
            (Kind::DriversLicense, "licenseNumber") => Self::LicenseNumberRevealed,
            (Kind::Passport, "passportNumber") => Self::PassportNumberRevealed,
            (Kind::Passport, "nationalIdentificationNumber") => {
                Self::NationalIdentificationNumberRevealed
            }
            _ => return None,
        })
    }
    pub(crate) fn requires_sensitive_access(self) -> bool {
        !matches!(self, Self::Viewed)
    }
    fn event_type(self) -> u32 {
        match self {
            Self::Viewed => 1107,
            Self::PasswordRevealed => 1108,
            Self::HiddenFieldRevealed => 1109,
            Self::CardCodeRevealed => 1110,
            Self::PasswordCopied => 1111,
            Self::HiddenFieldCopied => 1112,
            Self::CardCodeCopied => 1113,
            Self::CardNumberRevealed => 1117,
            Self::TotpSeedRevealed => 1118,
            Self::BankAccountNumberCopied => 1119,
            Self::BankAccountPinCopied => 1120,
            Self::BankAccountNumberRevealed => 1121,
            Self::BankAccountPinRevealed => 1122,
            Self::LicenseNumberCopied => 1123,
            Self::LicenseNumberRevealed => 1124,
            Self::PassportNumberCopied => 1125,
            Self::PassportNumberRevealed => 1126,
            Self::SwiftCodeCopied => 1127,
            Self::SwiftCodeRevealed => 1128,
            Self::IbanCopied => 1129,
            Self::IbanRevealed => 1130,
            Self::NationalIdentificationNumberCopied => 1131,
            Self::NationalIdentificationNumberRevealed => 1132,
        }
    }
}
#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct CipherEvent {
    #[serde(deserialize_with = "cipher_id")]
    id: String,
    kind: CipherEventKind,
}

fn cipher_id<'de, D: serde::Deserializer<'de>>(deserializer: D) -> Result<String, D::Error> {
    let id = String::deserialize(deserializer)?;
    id.parse::<OrganizationId>()
        .map(|id| id.to_string())
        .map_err(serde::de::Error::custom)
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Event {
    organization_id: OrganizationId,
    date: DateTime<Utc>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    cipher: Option<CipherEvent>,
}
impl Event {
    pub(crate) fn request(&self) -> serde_json::Value {
        serde_json::json!({"type":self.cipher.as_ref().map_or(1618,|c|c.kind.event_type()),
            "cipherId":self.cipher.as_ref().map(|c|&c.id),"organizationId":self.organization_id,
            "date":self.date.to_rfc3339_opts(SecondsFormat::Millis,true)})
    }
}

#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Queue {
    account_id: UserId,
    pub(crate) events: Vec<Event>,
}
impl Queue {
    pub(crate) fn new(subject: &str) -> Result<Self> {
        Ok(Self {
            account_id: subject.parse().context("Invalid event account UUID")?,
            events: Vec::new(),
        })
    }
    pub(crate) fn validate(&self, subject: Option<&str>) -> Result<()> {
        let subject = subject
            .context("Event queue requires authenticated account metadata")?
            .parse::<UserId>()
            .context("Invalid event account UUID")?;
        ensure!(self.account_id == subject, "Event queue account changed");
        ensure!(
            self.events.len() <= MAX_PENDING,
            "Vault event queue exceeds its limit"
        );
        Ok(())
    }
    pub(crate) fn require_capacity(&self) -> Result<()> {
        ensure!(
            self.events.len() < MAX_PENDING,
            "Upload pending vault events before recording more activity"
        );
        Ok(())
    }
    pub(crate) fn push(&mut self, organization: &str) -> Result<()> {
        self.push_event(organization, None)
    }
    pub(crate) fn push_cipher(
        &mut self,
        kind: CipherEventKind,
        id: &str,
        organization: &str,
    ) -> Result<()> {
        let cipher = CipherEvent {
            id: id
                .parse::<OrganizationId>()
                .context("Invalid event cipher UUID")?
                .to_string(),
            kind,
        };
        self.push_event(organization, Some(cipher))
    }
    pub(crate) fn uses_cipher_metadata(&self) -> bool {
        self.events.iter().any(|event| event.cipher.is_some())
    }
    fn push_event(&mut self, organization: &str, cipher: Option<CipherEvent>) -> Result<()> {
        self.require_capacity()?;
        let organization_id = organization
            .parse()
            .context("Invalid event organization UUID")?;
        let date = DateTime::from_timestamp_millis(Utc::now().timestamp_millis())
            .context("Invalid event timestamp")?;
        self.events.push(Event {
            organization_id,
            date,
            cipher,
        });
        Ok(())
    }
}
