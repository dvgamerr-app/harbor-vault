//! Typed source-desktop row Copy actions; values stay behind backend authorization.
use crate::{
    ownership_events::CipherEventKind,
    vault::{Item, Kind},
};
use zeroize::Zeroizing;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Field {
    Username,
    Password,
    Totp,
    CardNumber,
    SecurityCode,
    Address,
    Email,
    Phone,
    SecureNote,
    PrivateKey,
    PublicKey,
    Fingerprint,
    NameOnAccount,
    AccountNumber,
    RoutingNumber,
    BranchNumber,
    Pin,
    Iban,
    SwiftCode,
    LicenseFirstName,
    LicenseMiddleName,
    LicenseLastName,
    LicenseNumber,
    GivenName,
    Surname,
    PassportNumber,
    NationalIdentificationNumber,
}

#[derive(Clone, Copy, Debug)]
pub struct Availability {
    pub field: Field,
    pub present: bool,
    pub permitted: bool,
}

impl Field {
    pub fn for_kind(kind: Kind) -> &'static [Self] {
        use Field::*;
        match kind {
            Kind::Login => &[Username, Password, Totp],
            Kind::Card => &[SecurityCode, CardNumber],
            Kind::Identity => &[Address, Email, Username, Phone],
            Kind::Note => &[SecureNote],
            Kind::Ssh => &[PrivateKey, PublicKey, Fingerprint],
            Kind::BankAccount => &[
                NameOnAccount,
                AccountNumber,
                RoutingNumber,
                BranchNumber,
                Pin,
                Iban,
                SwiftCode,
            ],
            Kind::DriversLicense => &[
                LicenseFirstName,
                LicenseMiddleName,
                LicenseLastName,
                LicenseNumber,
            ],
            Kind::Passport => &[
                GivenName,
                Surname,
                PassportNumber,
                NationalIdentificationNumber,
            ],
            Kind::Passkey => &[],
        }
    }

    pub fn protected(self) -> bool {
        !matches!(
            self,
            Self::Username
                | Self::NameOnAccount
                | Self::RoutingNumber
                | Self::BranchNumber
                | Self::LicenseFirstName
                | Self::LicenseMiddleName
                | Self::LicenseLastName
                | Self::GivenName
                | Self::Surname
        )
    }

    pub fn key(self) -> &'static str {
        match self {
            Self::Username => "username",
            Self::Password => "password",
            Self::Totp => "totp",
            Self::CardNumber => "number",
            Self::SecurityCode => "code",
            Self::Address => "address",
            Self::Email => "email",
            Self::Phone => "phone",
            Self::SecureNote => "notes",
            Self::PrivateKey => "privateKey",
            Self::PublicKey => "publicKey",
            Self::Fingerprint => "keyFingerprint",
            Self::NameOnAccount => "nameOnAccount",
            Self::AccountNumber => "accountNumber",
            Self::RoutingNumber => "routingNumber",
            Self::BranchNumber => "branchNumber",
            Self::Pin => "pin",
            Self::Iban => "iban",
            Self::SwiftCode => "swiftCode",
            Self::LicenseFirstName => "firstName",
            Self::LicenseMiddleName => "middleName",
            Self::LicenseLastName => "lastName",
            Self::LicenseNumber => "licenseNumber",
            Self::GivenName => "givenName",
            Self::Surname => "surname",
            Self::PassportNumber => "passportNumber",
            Self::NationalIdentificationNumber => "nationalIdentificationNumber",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Username => "Copy username",
            Self::Password => "Copy password",
            Self::Totp => "Copy verification code",
            Self::CardNumber => "Copy number",
            Self::SecurityCode => "Copy security code",
            Self::Address => "Copy address",
            Self::Email => "Copy email",
            Self::Phone => "Copy phone",
            Self::SecureNote => "Copy note",
            Self::PrivateKey => "Copy private key",
            Self::PublicKey => "Copy public key",
            Self::Fingerprint => "Copy fingerprint",
            Self::NameOnAccount => "Copy name on account",
            Self::AccountNumber => "Copy account number",
            Self::RoutingNumber => "Copy routing number",
            Self::BranchNumber => "Copy branch number",
            Self::Pin => "Copy PIN",
            Self::Iban => "Copy IBAN",
            Self::SwiftCode => "Copy SWIFT code",
            Self::LicenseFirstName | Self::GivenName => "Copy first name",
            Self::LicenseMiddleName => "Copy middle name",
            Self::LicenseLastName | Self::Surname => "Copy last name",
            Self::LicenseNumber => "Copy license number",
            Self::PassportNumber => "Copy passport number",
            Self::NationalIdentificationNumber => "Copy national identification number",
        }
    }

    pub fn event(self, kind: Kind) -> Option<CipherEventKind> {
        CipherEventKind::copied(kind, self.key())
    }

    pub(crate) fn value(self, item: &Item) -> Zeroizing<String> {
        let text = match (item.kind, self) {
            (Kind::Login, Self::Username) => &item.username,
            (Kind::Login, Self::Password) | (Kind::Ssh, Self::PrivateKey) => &item.secret,
            (Kind::Login, Self::Totp) => item.totp.as_deref().unwrap_or_default(),
            (Kind::Note, Self::SecureNote) => &item.notes,
            _ if Self::for_kind(item.kind).contains(&self) => item
                .details
                .as_ref()
                .and_then(|details| details.value(self.key()))
                .unwrap_or_default(),
            _ => "",
        };
        Zeroizing::new(text.to_owned())
    }
}

pub(crate) fn identity_address(
    [first, second, third, city, state, postal, country]: [Option<&str>; 7],
) -> Zeroizing<String> {
    let populated = |value: &str| !value.trim_matches(crate::search::whitespace).is_empty();
    let mut address = Zeroizing::new(first.unwrap_or_default().to_owned());
    for line in [second, third]
        .into_iter()
        .flatten()
        .filter(|value| populated(value))
    {
        if populated(&address) {
            address.push_str(", ");
        }
        address.push_str(line);
    }
    if city.is_some() || state.is_some() || postal.is_some() {
        address.push('\n');
        let city_value = city.filter(|value| populated(value));
        let state_value = state.filter(|value| populated(value));
        let postal_value = postal.filter(|value| populated(value));
        if city_value.is_none() && state_value.is_none() && postal_value.is_none() {
            address.push_str("undefined");
        } else {
            address.push_str(city_value.unwrap_or("-"));
            if let Some(state) = state_value {
                address.push_str(", ");
                address.push_str(state);
            }
            address.push_str(", ");
            address.push_str(postal_value.unwrap_or("-"));
        }
    }
    if let Some(country) = country {
        address.push('\n');
        address.push_str(country);
    }
    address
}
