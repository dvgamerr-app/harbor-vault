//! Source CipherBlobV1 validation; raw authenticated content remains owned by its caller.
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use zeroize::{Zeroize, ZeroizeOnDrop};

#[derive(Serialize, Deserialize, Zeroize, ZeroizeOnDrop)]
#[serde(rename_all = "camelCase")]
struct CipherBlobV1 {
    name: String,
    notes: Option<String>,
    type_data: CipherTypeDataV1,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    fields: Vec<FieldDataV1>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    password_history: Vec<PasswordHistoryDataV1>,
}

pub(super) fn shared_content(value: &serde_json::Value) -> anyhow::Result<serde_json::Value> {
    let mut content = CipherBlobV1::deserialize(value)
        .map_err(|_| anyhow::anyhow!("Invalid shared vault content"))?;
    content.password_history.clear();
    if let CipherTypeDataV1::Login(login) = &mut content.type_data {
        login.fido2_credentials.clear();
    }
    Ok(serde_json::to_value(&content)?)
}

#[derive(Serialize, Deserialize, Zeroize, ZeroizeOnDrop)]
#[serde(tag = "type", rename_all = "camelCase")]
enum CipherTypeDataV1 {
    Login(LoginDataV1),
    Card(CardDataV1),
    Identity(IdentityDataV1),
    SecureNote(SecureNoteDataV1),
    SshKey(SshKeyDataV1),
    BankAccount(BankAccountDataV1),
    Passport(PassportDataV1),
    DriversLicense(DriversLicenseDataV1),
}

#[derive(Serialize, Deserialize, Zeroize, ZeroizeOnDrop)]
#[serde(rename_all = "camelCase")]
struct LoginDataV1 {
    username: Option<String>,
    password: Option<String>,
    #[zeroize(skip)]
    password_revision_date: Option<DateTime<Utc>>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    uris: Vec<LoginUriDataV1>,
    totp: Option<String>,
    autofill_on_page_load: Option<bool>,
    /// Defaults to `false` for blobs sealed before the setting existed.
    #[serde(default)]
    http_authentication_enabled: bool,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    fido2_credentials: Vec<Fido2CredentialDataV1>,
}

#[derive(Serialize, Deserialize, Zeroize, ZeroizeOnDrop)]
#[serde(rename_all = "camelCase")]
struct LoginUriDataV1 {
    uri: Option<String>,
    r#match: Option<UriMatchType>,
}

#[derive(Serialize, Deserialize, Zeroize, ZeroizeOnDrop)]
#[serde(rename_all = "camelCase")]
struct Fido2CredentialDataV1 {
    credential_id: String,
    key_type: String,
    key_algorithm: String,
    key_curve: String,
    key_value: String,
    rp_id: String,
    user_handle: Option<String>,
    user_name: Option<String>,
    counter: u64,
    rp_name: Option<String>,
    user_display_name: Option<String>,
    discoverable: bool,
    #[zeroize(skip)]
    creation_date: DateTime<Utc>,
}

#[derive(Serialize, Deserialize, Zeroize, ZeroizeOnDrop)]
#[serde(rename_all = "camelCase")]
struct CardDataV1 {
    cardholder_name: Option<String>,
    exp_month: Option<String>,
    exp_year: Option<String>,
    code: Option<String>,
    brand: Option<String>,
    number: Option<String>,
}

#[derive(Serialize, Deserialize, Zeroize, ZeroizeOnDrop)]
#[serde(rename_all = "camelCase")]
struct IdentityDataV1 {
    title: Option<String>,
    first_name: Option<String>,
    middle_name: Option<String>,
    last_name: Option<String>,
    address1: Option<String>,
    address2: Option<String>,
    address3: Option<String>,
    city: Option<String>,
    state: Option<String>,
    postal_code: Option<String>,
    country: Option<String>,
    company: Option<String>,
    email: Option<String>,
    phone: Option<String>,
    ssn: Option<String>,
    username: Option<String>,
    passport_number: Option<String>,
    license_number: Option<String>,
}

#[derive(Serialize, Deserialize, Zeroize, ZeroizeOnDrop)]
#[serde(rename_all = "camelCase")]
struct SecureNoteDataV1 {
    #[serde(rename = "secureNoteType")]
    r#type: SecureNoteType,
}

#[derive(Serialize, Deserialize, Zeroize, ZeroizeOnDrop)]
#[serde(rename_all = "camelCase")]
struct SshKeyDataV1 {
    private_key: String,
    public_key: String,
    fingerprint: String,
}

#[derive(Serialize, Deserialize, Zeroize, ZeroizeOnDrop)]
#[serde(rename_all = "camelCase")]
struct PassportDataV1 {
    surname: Option<String>,
    given_name: Option<String>,
    date_of_birth: Option<String>,
    sex: Option<String>,
    birth_place: Option<String>,
    nationality: Option<String>,
    issuing_country: Option<String>,
    passport_number: Option<String>,
    passport_type: Option<String>,
    national_identification_number: Option<String>,
    issuing_authority: Option<String>,
    issue_date: Option<String>,
    expiration_date: Option<String>,
}

#[derive(Serialize, Deserialize, Zeroize, ZeroizeOnDrop)]
#[serde(rename_all = "camelCase")]
struct DriversLicenseDataV1 {
    first_name: Option<String>,
    middle_name: Option<String>,
    last_name: Option<String>,
    date_of_birth: Option<String>,
    license_number: Option<String>,
    issuing_country: Option<String>,
    issuing_state: Option<String>,
    issue_date: Option<String>,
    expiration_date: Option<String>,
    issuing_authority: Option<String>,
    license_class: Option<String>,
}

#[derive(Serialize, Deserialize, Zeroize, ZeroizeOnDrop)]
#[serde(rename_all = "camelCase")]
struct BankAccountDataV1 {
    bank_name: Option<String>,
    name_on_account: Option<String>,
    account_type: Option<String>,
    account_number: Option<String>,
    routing_number: Option<String>,
    branch_number: Option<String>,
    pin: Option<String>,
    swift_code: Option<String>,
    iban: Option<String>,
    bank_contact_phone: Option<String>,
}

#[derive(Serialize, Deserialize, Zeroize, ZeroizeOnDrop)]
#[serde(rename_all = "camelCase")]
struct FieldDataV1 {
    name: Option<String>,
    value: Option<String>,
    r#type: FieldType,
    linked_id: Option<LinkedIdType>,
}

#[derive(Serialize, Deserialize, Zeroize, ZeroizeOnDrop)]
#[serde(rename_all = "camelCase")]
struct PasswordHistoryDataV1 {
    password: String,
    #[zeroize(skip)]
    last_used_date: DateTime<Utc>,
}

use crate::vault::Kind;
use anyhow::Result;
use serde::de::Error;

pub(super) fn validate(value: &serde_json::Value) -> Result<Kind> {
    let parsed: CipherBlobV1 = CipherBlobV1::deserialize(value)
        .map_err(|_| anyhow::anyhow!("Invalid vault blob content schema"))?;
    Ok(match &parsed.type_data {
        CipherTypeDataV1::Login(_) => Kind::Login,
        CipherTypeDataV1::SecureNote(_) => Kind::Note,
        CipherTypeDataV1::Card(_) => Kind::Card,
        CipherTypeDataV1::Identity(_) => Kind::Identity,
        CipherTypeDataV1::SshKey(_) => Kind::Ssh,
        CipherTypeDataV1::BankAccount(_) => Kind::BankAccount,
        CipherTypeDataV1::DriversLicense(_) => Kind::DriversLicense,
        CipherTypeDataV1::Passport(_) => Kind::Passport,
    })
}

pub(super) fn legacy_content(value: &serde_json::Value) -> Result<serde_json::Value> {
    let parsed = CipherBlobV1::deserialize(value)
        .map_err(|_| anyhow::anyhow!("Invalid vault blob content schema"))?;
    Ok(serde_json::to_value(&parsed)?)
}

#[derive(Serialize, Zeroize, ZeroizeOnDrop)]
struct FieldType(u8);
impl<'de> Deserialize<'de> for FieldType {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> std::result::Result<Self, D::Error> {
        let value = u8::deserialize(d)?;
        if value <= 3 {
            Ok(Self(value))
        } else {
            Err(D::Error::custom("unsupported custom field type"))
        }
    }
}
#[derive(Serialize, Zeroize, ZeroizeOnDrop)]
struct UriMatchType(u8);
impl<'de> Deserialize<'de> for UriMatchType {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> std::result::Result<Self, D::Error> {
        let value = u8::deserialize(d)?;
        if value <= 5 {
            Ok(Self(value))
        } else {
            Err(D::Error::custom("unsupported URI match type"))
        }
    }
}
#[derive(Serialize, Zeroize, ZeroizeOnDrop)]
struct SecureNoteType(u8);
impl<'de> Deserialize<'de> for SecureNoteType {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> std::result::Result<Self, D::Error> {
        let value = u8::deserialize(d)?;
        if value == 0 {
            Ok(Self(value))
        } else {
            Err(D::Error::custom("unsupported secure note type"))
        }
    }
}
#[derive(Serialize, Zeroize, ZeroizeOnDrop)]
struct LinkedIdType(u16);
impl<'de> Deserialize<'de> for LinkedIdType {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> std::result::Result<Self, D::Error> {
        let value = u16::deserialize(d)?;
        if matches!(value, 100..=101 | 300..=305 | 400..=418) {
            Ok(Self(value))
        } else {
            Err(D::Error::custom("unsupported linked field identifier"))
        }
    }
}
