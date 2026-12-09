//! Typed structured values shared by the native forms and server ciphers.
use crate::vault::Kind;
use anyhow::{Result, bail};
use serde::{Deserialize, Serialize};
use zeroize::{Zeroize, ZeroizeOnDrop};

#[derive(Clone, Copy)]
pub struct Field {
    pub key: &'static str,
    pub label: &'static str,
    pub section: &'static str,
    pub sensitive: bool,
}

macro_rules! record {
    ($name:ident, $(($member:ident,$key:literal,$label:literal,$section:literal,$sensitive:literal)),+ $(,)?) => {
        #[derive(Clone, Default, PartialEq, Eq, Serialize, Deserialize, Zeroize, ZeroizeOnDrop)]
        pub struct $name { $(#[serde(default,rename=$key)] pub $member:String),+ }
        impl $name {
            pub const FIELDS:&'static [Field]=&[$(Field{key:$key,label:$label,section:$section,sensitive:$sensitive}),+];
            fn value(&self,key:&str)->Option<&str> {match key {$($key=>Some(&self.$member)),+, _=>None}}
            fn value_mut(&mut self,key:&str)->Option<&mut String> {match key {$($key=>Some(&mut self.$member)),+, _=>None}}
            fn set(&mut self,key:&str,value:String)->Result<()> {match key {$($key=>{self.$member.zeroize();self.$member=value;}),+, _=>bail!("Unknown structured field: {key}")};Ok(())}
        }
    };
}
record!(
    Card,
    (
        cardholder_name,
        "cardholderName",
        "Cardholder name",
        "Card details",
        false
    ),
    (number, "number", "Number", "Card details", true),
    (brand, "brand", "Brand", "Card details", false),
    (
        exp_month,
        "expMonth",
        "Expiration month",
        "Card details",
        false
    ),
    (
        exp_year,
        "expYear",
        "Expiration year",
        "Card details",
        false
    ),
    (code, "code", "Security code", "Card details", true),
);
record!(
    Identity,
    (title, "title", "Title", "Personal details", false),
    (
        first_name,
        "firstName",
        "First name",
        "Personal details",
        false
    ),
    (
        middle_name,
        "middleName",
        "Middle name",
        "Personal details",
        false
    ),
    (
        last_name,
        "lastName",
        "Last name",
        "Personal details",
        false
    ),
    (username, "username", "Username", "Personal details", false),
    (company, "company", "Company", "Personal details", false),
    (ssn, "ssn", "Social security number", "Identification", true),
    (
        passport_number,
        "passportNumber",
        "Passport number",
        "Identification",
        true
    ),
    (
        license_number,
        "licenseNumber",
        "License number",
        "Identification",
        false
    ),
    (email, "email", "Email", "Contact information", false),
    (phone, "phone", "Phone", "Contact information", false),
    (
        address1,
        "address1",
        "Address 1",
        "Contact information",
        false
    ),
    (
        address2,
        "address2",
        "Address 2",
        "Contact information",
        false
    ),
    (
        address3,
        "address3",
        "Address 3",
        "Contact information",
        false
    ),
    (city, "city", "City / town", "Contact information", false),
    (
        state,
        "state",
        "State / province",
        "Contact information",
        false
    ),
    (
        postal_code,
        "postalCode",
        "Postal code",
        "Contact information",
        false
    ),
    (country, "country", "Country", "Contact information", false),
);

record!(
    BankAccount,
    (
        bank_name,
        "bankName",
        "Bank name",
        "Bank account details",
        false
    ),
    (
        name_on_account,
        "nameOnAccount",
        "Name on account",
        "Bank account details",
        false
    ),
    (
        account_type,
        "accountType",
        "Account type",
        "Bank account details",
        false
    ),
    (
        account_number,
        "accountNumber",
        "Account number",
        "Bank account details",
        true
    ),
    (
        routing_number,
        "routingNumber",
        "Routing number",
        "Bank account details",
        false
    ),
    (
        branch_number,
        "branchNumber",
        "Branch/institution number",
        "Bank account details",
        false
    ),
    (pin, "pin", "PIN", "Bank account details", true),
    (
        swift_code,
        "swiftCode",
        "SWIFT code",
        "Bank account details",
        true
    ),
    (iban, "iban", "IBAN", "Bank account details", true),
    (
        bank_contact_phone,
        "bankContactPhone",
        "Bank contact phone",
        "Bank account details",
        false
    ),
);

record!(
    Passport,
    (
        given_name,
        "givenName",
        "First name",
        "Passport details",
        false
    ),
    (surname, "surname", "Last name", "Passport details", false),
    (
        date_of_birth,
        "dateOfBirth",
        "Date of birth",
        "Passport details",
        false
    ),
    (sex, "sex", "Sex", "Passport details", false),
    (
        birth_place,
        "birthPlace",
        "Birth place",
        "Passport details",
        false
    ),
    (
        nationality,
        "nationality",
        "Nationality",
        "Passport details",
        false
    ),
    (
        passport_number,
        "passportNumber",
        "Passport number",
        "Passport details",
        true
    ),
    (
        passport_type,
        "passportType",
        "Passport type",
        "Passport details",
        false
    ),
    (
        national_identification_number,
        "nationalIdentificationNumber",
        "National identification number",
        "Passport details",
        true
    ),
    (
        issuing_country,
        "issuingCountry",
        "Issuing country",
        "Passport details",
        false
    ),
    (
        issuing_authority,
        "issuingAuthority",
        "Issuing authority",
        "Passport details",
        false
    ),
    (
        issue_date,
        "issueDate",
        "Issue date",
        "Passport details",
        false
    ),
    (
        expiration_date,
        "expirationDate",
        "Expiration date",
        "Passport details",
        false
    ),
);
record!(
    DriversLicense,
    (
        first_name,
        "firstName",
        "First name",
        "License details",
        false
    ),
    (
        middle_name,
        "middleName",
        "Middle name",
        "License details",
        false
    ),
    (last_name, "lastName", "Last name", "License details", false),
    (
        license_number,
        "licenseNumber",
        "License number",
        "License details",
        true
    ),
    (
        date_of_birth,
        "dateOfBirth",
        "Date of birth",
        "License details",
        false
    ),
    (
        issuing_country,
        "issuingCountry",
        "Issuing country",
        "License details",
        false
    ),
    (
        issuing_state,
        "issuingState",
        "Issuing state / province",
        "License details",
        false
    ),
    (
        issuing_authority,
        "issuingAuthority",
        "Issuing authority",
        "License details",
        false
    ),
    (
        issue_date,
        "issueDate",
        "Issue date",
        "License details",
        false
    ),
    (
        expiration_date,
        "expirationDate",
        "Expiration date",
        "License details",
        false
    ),
    (
        license_class,
        "licenseClass",
        "License class",
        "License details",
        false
    ),
);

#[derive(Clone, PartialEq, Eq, Serialize, Deserialize, Zeroize, ZeroizeOnDrop)]
pub enum Details {
    Card(Card),
    Identity(Box<Identity>),
    BankAccount(Box<BankAccount>),
    Passport(Box<Passport>),
    DriversLicense(Box<DriversLicense>),
}
impl Details {
    pub fn table_subtitle(&self) -> String {
        match self {
            Self::Passport(passport) => {
                let name = [passport.given_name.as_str(), &passport.surname]
                    .into_iter()
                    .filter(|s| !s.is_empty())
                    .collect::<Vec<_>>()
                    .join(" ");
                [name.as_str(), &passport.issuing_country]
                    .into_iter()
                    .filter(|s| !s.is_empty())
                    .collect::<Vec<_>>()
                    .join(", ")
            }
            Self::DriversLicense(license) => {
                let name = [license.first_name.as_str(), &license.last_name]
                    .into_iter()
                    .filter(|s| !s.is_empty())
                    .collect::<Vec<_>>()
                    .join(" ");
                [name.as_str(), &license.issuing_state]
                    .into_iter()
                    .filter(|s| !s.is_empty())
                    .collect::<Vec<_>>()
                    .join(", ")
            }
            Self::Card(card) => {
                let length = card.number.encode_utf16().count();
                let suffix = if length >= 4 {
                    let count = if length >= 5
                        && (card.number.starts_with("34") || card.number.starts_with("37"))
                    {
                        5
                    } else {
                        4
                    };
                    format!("*{}", utf16_suffix(&card.number, count))
                } else {
                    String::new()
                };
                [card.brand.as_str(), &suffix]
                    .into_iter()
                    .filter(|part| !part.is_empty())
                    .collect::<Vec<_>>()
                    .join(", ")
            }
            Self::Identity(identity) => {
                if identity.first_name.is_empty() {
                    identity.last_name.clone()
                } else {
                    format!("{} {}", identity.first_name, identity.last_name)
                }
            }
            Self::BankAccount(bank) => {
                let account_type = if !bank.account_type.is_empty()
                    && Self::choices("accountType").contains(&bank.account_type.as_str())
                {
                    Self::choice_label("accountType", &bank.account_type)
                } else {
                    String::new()
                };
                let length = bank.account_number.encode_utf16().count();
                let suffix = if length > 1 {
                    format!(
                        "*{}",
                        utf16_suffix(
                            &bank.account_number,
                            if length > 4 { 4 } else { length - 1 }
                        )
                    )
                } else {
                    String::new()
                };
                [account_type.as_str(), &suffix]
                    .into_iter()
                    .filter(|part| !part.is_empty())
                    .collect::<Vec<_>>()
                    .join(", ")
            }
        }
    }
    pub fn view_fields(&self) -> &'static [Field] {
        const CARD: &[Field] = &[
            Card::FIELDS[0],
            Card::FIELDS[1],
            Field {
                key: "expiration",
                label: "Expiration",
                section: "Card details",
                sensitive: false,
            },
            Card::FIELDS[5],
        ];
        const IDENTITY: &[Field] = &[
            Field {
                key: "fullName",
                label: "Name",
                section: "Personal details",
                sensitive: false,
            },
            Identity::FIELDS[4],
            Identity::FIELDS[5],
            Identity::FIELDS[6],
            Identity::FIELDS[7],
            Identity::FIELDS[8],
            Identity::FIELDS[9],
            Identity::FIELDS[10],
            Field {
                key: "address",
                label: "Address",
                section: "Contact information",
                sensitive: false,
            },
        ];
        match self {
            Self::Card(_) => CARD,
            Self::Identity(_) => IDENTITY,
            Self::BankAccount(_) => BankAccount::FIELDS,
            Self::Passport(_) => Passport::FIELDS,
            Self::DriversLicense(_) => DriversLicense::FIELDS,
        }
    }
    pub fn section_title(&self, section: &str) -> String {
        if section == "Card details"
            && let Self::Card(card) = self
            && !card.brand.is_empty()
            && card.brand != "Other"
        {
            return format!("{} details", card.brand);
        }
        section.into()
    }
    pub fn copy_value(&self, key: &str, current_year: i32) -> Option<String> {
        match (self, key) {
            (Self::Card(card), "expiration") => Some(card.expiration(current_year)),
            (Self::Identity(identity), "fullName") => Some(identity.full_name()),
            (Self::Identity(identity), "address") => Some(identity.address_fields()),
            _ => self.value(key).map(str::to_owned),
        }
    }
    pub fn can_copy(&self, key: &str) -> bool {
        if matches!(self, Self::Passport(_)) {
            return matches!(
                key,
                "givenName" | "surname" | "passportNumber" | "nationalIdentificationNumber"
            );
        }
        if matches!(self, Self::DriversLicense(_)) {
            return matches!(
                key,
                "firstName" | "middleName" | "lastName" | "licenseNumber"
            );
        }
        key != "expiration"
            && !(matches!(self, Self::BankAccount(_))
                && matches!(key, "bankName" | "accountType" | "bankContactPhone"))
    }
    pub fn display_value(&self, key: &str, current_year: i32) -> Option<String> {
        match (self, key) {
            (Self::Passport(_) | Self::DriversLicense(_), key)
                if crate::document_date::labels(key).is_some() =>
            {
                self.value(key).map(|value| {
                    crate::document_date::display(value, matches!(self, Self::Passport(_)))
                        .unwrap_or_else(|error| format!("Invalid date ({error}): {value}"))
                })
            }
            (Self::Card(card), "number") => Some(Card::format_number(&card.number, &card.brand)),
            (Self::BankAccount(bank), "accountType") => Some(if bank.account_type.is_empty() {
                String::new()
            } else {
                Self::choice_label(key, &bank.account_type)
            }),
            _ => self.copy_value(key, current_year),
        }
    }
    pub fn choice_label(key: &str, value: &str) -> String {
        if value.is_empty() {
            return "Select".into();
        }
        if key == "brand" && value == "Amex" {
            return "American Express".into();
        }
        if key == "accountType" {
            return match value {
                "checking" => "Checking",
                "savings" => "Savings",
                "certificateOfDeposit" => "Certificate of deposit",
                "lineOfCredit" => "Line of credit",
                "investmentBrokerage" => "Investment/brokerage",
                "moneyMarket" => "Money market",
                "other" => "Other",
                _ => value,
            }
            .into();
        }
        if key == "expMonth"
            && let Ok(month) = value.parse::<usize>()
            && (1..=12).contains(&month)
        {
            return format!(
                "{month:02} - {}",
                [
                    "January",
                    "February",
                    "March",
                    "April",
                    "May",
                    "June",
                    "July",
                    "August",
                    "September",
                    "October",
                    "November",
                    "December"
                ][month - 1]
            );
        }
        value.into()
    }
    pub fn new(kind: Kind) -> Option<Self> {
        match kind {
            Kind::Card => Some(Self::Card(Card::default())),
            Kind::Identity => Some(Self::Identity(Box::default())),
            Kind::BankAccount => Some(Self::BankAccount(Box::default())),
            Kind::Passport => Some(Self::Passport(Box::default())),
            Kind::DriversLicense => Some(Self::DriversLicense(Box::default())),
            _ => None,
        }
    }
    pub fn kind(&self) -> Kind {
        match self {
            Self::Card(_) => Kind::Card,
            Self::Identity(_) => Kind::Identity,
            Self::BankAccount(_) => Kind::BankAccount,
            Self::Passport(_) => Kind::Passport,
            Self::DriversLicense(_) => Kind::DriversLicense,
        }
    }
    pub fn fields(&self) -> &'static [Field] {
        match self {
            Self::Card(_) => Card::FIELDS,
            Self::Identity(_) => Identity::FIELDS,
            Self::BankAccount(_) => BankAccount::FIELDS,
            Self::Passport(_) => Passport::FIELDS,
            Self::DriversLicense(_) => DriversLicense::FIELDS,
        }
    }
    pub fn value(&self, key: &str) -> Option<&str> {
        match self {
            Self::Card(card) => card.value(key),
            Self::Identity(identity) => identity.value(key),
            Self::BankAccount(bank) => bank.value(key),
            Self::Passport(passport) => passport.value(key),
            Self::DriversLicense(license) => license.value(key),
        }
    }
    pub fn value_mut(&mut self, key: &str) -> Option<&mut String> {
        match self {
            Self::Card(card) => card.value_mut(key),
            Self::Identity(identity) => identity.value_mut(key),
            Self::BankAccount(bank) => bank.value_mut(key),
            Self::Passport(passport) => passport.value_mut(key),
            Self::DriversLicense(license) => license.value_mut(key),
        }
    }
    pub fn normalize(&mut self, current_year: i32) {
        if let Self::Card(card) = self {
            card.exp_year = normalize_year(&card.exp_year, current_year);
        }
    }
    pub fn set(&mut self, key: &str, value: String) -> Result<()> {
        match self {
            Self::Card(card) => card.set(key, value),
            Self::Identity(identity) => identity.set(key, value),
            Self::BankAccount(bank) => bank.set(key, value),
            Self::Passport(passport) => passport.set(key, value),
            Self::DriversLicense(license) => license.set(key, value),
        }
    }
    pub fn summary(&self) -> &str {
        match self {
            Self::Card(card) => &card.cardholder_name,
            Self::Identity(identity) => &identity.first_name,
            Self::BankAccount(bank) => &bank.bank_name,
            Self::Passport(passport) => &passport.given_name,
            Self::DriversLicense(license) => &license.first_name,
        }
    }
    pub fn choices(key: &str) -> &'static [&'static str] {
        match key {
            "brand" => &[
                "",
                "Visa",
                "Mastercard",
                "Amex",
                "Discover",
                "Diners Club",
                "JCB",
                "Maestro",
                "UnionPay",
                "RuPay",
                "Other",
            ],
            "expMonth" => &[
                "", "1", "2", "3", "4", "5", "6", "7", "8", "9", "10", "11", "12",
            ],
            "title" => &["", "Mr", "Mrs", "Ms", "Mx", "Dr"],
            "accountType" => &[
                "",
                "checking",
                "savings",
                "certificateOfDeposit",
                "lineOfCredit",
                "investmentBrokerage",
                "moneyMarket",
                "other",
            ],
            _ => &[],
        }
    }
}

// Source slice/substr boundaries count UTF-16 units, including imported non-digit values.
fn utf16_suffix(value: &str, count: usize) -> String {
    let units: Vec<_> = value.encode_utf16().collect();
    String::from_utf16_lossy(&units[units.len().saturating_sub(count)..])
}

impl Card {
    pub fn expiration(&self, current_year: i32) -> String {
        let year = normalize_year(&self.exp_year, current_year);
        if self.exp_month.is_empty() && year.is_empty() {
            return String::new();
        }
        let month = if self.exp_month.is_empty() {
            "__".into()
        } else {
            let padded = format!("0{}", self.exp_month);
            padded
                .chars()
                .skip(padded.chars().count().saturating_sub(2))
                .collect::<String>()
        };
        format!("{month} / {}", if year.is_empty() { "____" } else { &year })
    }
    pub fn format_number(number: &str, brand: &str) -> String {
        let digits: String = number.chars().filter(char::is_ascii_digit).collect();
        let blocks: &[usize] = match (brand, digits.len()) {
            ("Maestro", 13) => &[4, 4, 5],
            ("Maestro", 15) | ("Amex", _) => &[4, 6, 5],
            ("Maestro", 19) => &[4, 4, 4, 4, 3],
            ("Diners Club", _) => &[4, 6, 4],
            ("UnionPay", 19) => &[6, 13],
            _ => &[4, 4, 4, 4],
        };
        let mut position = 0;
        let mut chunks = Vec::with_capacity(blocks.len() + 1);
        for block in blocks {
            let end = (position + block).min(digits.len());
            chunks.push(&digits[position..end]);
            position = end;
        }
        if position < digits.len() {
            chunks.push(&digits[position..]);
        }
        chunks.join(" ")
    }
    /// Preserves the source pattern ordering, including its unformatted Mastercard requirement.
    pub fn brand_for(number: &str) -> Option<&'static str> {
        if number.starts_with('4') {
            return Some("Visa");
        }
        let prefix = |length| {
            number
                .get(..length)
                .filter(|text| text.bytes().all(|byte| byte.is_ascii_digit()))
                .and_then(|text| text.parse::<u32>().ok())
        };
        if number.len() == 16
            && number.bytes().all(|byte| byte.is_ascii_digit())
            && (prefix(2).is_some_and(|n| (51..=55).contains(&n))
                || prefix(6).is_some_and(|n| (222100..=272099).contains(&n)))
        {
            return Some("Mastercard");
        }
        if number.starts_with("34") || number.starts_with("37") {
            return Some("Amex");
        }
        if number.starts_with("6011")
            || number.starts_with("65")
            || prefix(6).is_some_and(|n| (622126..=622925).contains(&n))
        {
            return Some("Discover");
        }
        if number.starts_with("36") || prefix(3).is_some_and(|n| (300..=305).contains(&n)) {
            return Some("Diners Club");
        }
        if prefix(4).is_some_and(|n| (3528..=3589).contains(&n)) {
            return Some("JCB");
        }
        None
    }
}

impl Identity {
    pub fn full_name(&self) -> String {
        [
            &self.title,
            &self.first_name,
            &self.middle_name,
            &self.last_name,
        ]
        .into_iter()
        .filter(|value| !value.trim().is_empty())
        .map(String::as_str)
        .collect::<Vec<_>>()
        .join(" ")
        .trim()
        .to_string()
    }
    pub fn address_fields(&self) -> String {
        let has_city = !self.city.trim().is_empty();
        let has_state = !self.state.trim().is_empty();
        let has_postal = !self.postal_code.trim().is_empty();
        let part2 = if has_city || has_state || has_postal {
            let city = if has_city { self.city.as_str() } else { "-" };
            let postal = if has_postal {
                self.postal_code.as_str()
            } else {
                "-"
            };
            if has_state {
                format!("{city}, {}, {postal}", self.state)
            } else {
                format!("{city}, {postal}")
            }
        } else {
            String::new()
        };
        [
            &self.address1,
            &self.address2,
            &self.address3,
            &part2,
            &self.country,
        ]
        .into_iter()
        .filter(|value| !value.is_empty())
        .map(String::as_str)
        .collect::<Vec<_>>()
        .join("\n")
    }
}

/// The caller supplies the current year so tests never depend on the clock.
pub fn normalize_year(input: &str, current_year: i32) -> String {
    if input.len() == 4
        && input.starts_with(|c: char| ('1'..='9').contains(&c))
        && input.bytes().all(|b| b.is_ascii_digit())
    {
        return input.into();
    }
    let digits: String = input.chars().filter(char::is_ascii_digit).collect();
    if digits.is_empty() {
        return String::new();
    }
    let trimmed = digits.trim_start_matches('0');
    let trimmed = if trimmed.is_empty() { "0" } else { trimmed };
    if trimmed.len() == 4 {
        return trimmed.into();
    }
    let suffix = &trimmed[trimmed.len().saturating_sub(2)..];
    format!("{}{:0>2}", current_year / 100, suffix)
}
