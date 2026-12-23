//! Personal credential generation; no persistence, alias-service or clipboard IO.
use crate::{
    generator_preferences::PasswordType,
    organizations::{Organization, Status},
    password_prelogin::property,
};
use anyhow::{Context, Result, ensure};
use rand::{CryptoRng, Rng, rngs::OsRng, seq::SliceRandom};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeMap;
use zeroize::Zeroizing;

pub enum UsernameOptions<'a> {
    RandomWord {
        capitalize: bool,
        include_number: bool,
    },
    PlusAddress {
        email: &'a str,
    },
    Catchall {
        domain: &'a str,
    },
    WebsiteCatchall {
        website: &'a str,
        domain: &'a str,
    },
}

pub fn username(options: &UsernameOptions<'_>) -> Zeroizing<String> {
    username_with_rng(options, &mut OsRng)
}

pub(crate) fn username_with_rng(
    options: &UsernameOptions<'_>,
    rng: &mut (impl Rng + CryptoRng),
) -> Zeroizing<String> {
    let mut result = Zeroizing::new(String::new());
    match options {
        UsernameOptions::RandomWord {
            capitalize,
            include_number,
        } => {
            let words: Vec<_> = include_str!("../assets/wordlists/eff-long.txt")
                .lines()
                .collect();
            let word = words[rng.gen_range(0..words.len())];
            if *capitalize {
                result.push(char::from(word.as_bytes()[0]).to_ascii_uppercase());
                result.push_str(&word[1..]);
            } else {
                result.push_str(word);
            }
            if *include_number {
                for _ in 0..4 {
                    result.push(char::from(b'0' + rng.gen_range(0..10)));
                }
            }
        }
        UsernameOptions::PlusAddress { email } => {
            static PARSER: std::sync::OnceLock<regex::Regex> = std::sync::OnceLock::new();
            // Preserve the source's unanchored match and JavaScript dot semantics.
            let parser = PARSER.get_or_init(|| regex::Regex::new(
                r"(?<username>[^@+]+)(?<subaddress>\+[^\r\n\x{2028}\x{2029}]+)?(?<domain>@[^\r\n\x{2028}\x{2029}]+)"
            ).expect("Static source subaddress pattern"));
            if let Some(parsed) = parser.captures(email) {
                result.push_str(&parsed["username"]);
                result.push_str(parsed.name("subaddress").map_or("+", |m| m.as_str()));
                append_email_random(&mut result, rng);
                result.push_str(&parsed["domain"]);
            } else {
                result.push_str(email);
            }
        }
        UsernameOptions::Catchall { domain } => {
            if !domain.strip_prefix('@').unwrap_or(domain).is_empty() {
                append_email_random(&mut result, rng);
                result.push('@');
                result.push_str(domain);
            }
        }
        UsernameOptions::WebsiteCatchall { website, domain } => {
            let domain = domain.strip_prefix('@').unwrap_or(domain);
            if !website.is_empty() && !domain.is_empty() {
                let host = website_hostname(website);
                result.push_str(host.as_deref().unwrap_or(website));
                result.push('@');
                result.push_str(domain);
            }
        }
    }
    result
}

fn website_hostname(website: &str) -> Option<String> {
    let website = website.trim();
    if ["data:", "about:", "file:"]
        .iter()
        .any(|prefix| website.starts_with(prefix))
    {
        return None;
    }
    let clean: String = website
        .chars()
        .filter(|c| !matches!(c, '\t' | '\n' | '\r'))
        .collect();
    let input = clean.trim_matches(|c: char| c <= ' ');
    let mut authority = input;
    let mut special = true;
    if input.starts_with(['/', '\\'])
        && input
            .as_bytes()
            .get(1)
            .is_some_and(|c| matches!(c, b'/' | b'\\'))
    {
        authority = input.trim_start_matches(['/', '\\']);
    } else if let Some((scheme, rest)) = input.split_once(':') {
        let valid_scheme = scheme
            .as_bytes()
            .first()
            .is_some_and(u8::is_ascii_alphabetic)
            && scheme
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b"+-.".contains(&b));
        if valid_scheme {
            match scheme.to_ascii_lowercase().as_str() {
                "data" | "javascript" => return None,
                "http" | "https" | "ftp" | "ws" | "wss" => {
                    authority = rest.trim_start_matches(['/', '\\'])
                }
                "file" => {
                    authority = rest
                        .strip_prefix("//")
                        .or_else(|| rest.strip_prefix("\\\\"))?
                }
                _ if rest.starts_with("//") => {
                    authority = &rest[2..];
                    special = false;
                }
                _ => {
                    let segment = input.split(['/', '\\', '?', '#']).next()?;
                    let port = segment.split_once(':').map(|(_, port)| port).unwrap_or("");
                    if !segment.contains('@')
                        && !(port.bytes().all(|b| b.is_ascii_digit()) && !port.is_empty())
                        && segment.parse::<std::net::Ipv6Addr>().is_err()
                    {
                        return None;
                    }
                }
            }
        } else if !input.starts_with('[') {
            let segment = input.split(['/', '\\', '?', '#']).next()?;
            let port = segment.split_once(':').map(|(_, port)| port).unwrap_or("");
            if !segment.contains('@')
                && !port.bytes().all(|b| b.is_ascii_digit())
                && segment.parse::<std::net::Ipv6Addr>().is_err()
            {
                return None;
            }
        }
    }
    let authority = authority
        .split(|c| matches!(c, '/' | '?' | '#') || (special && c == '\\'))
        .next()?;
    let host_port = authority.rsplit('@').next()?;
    if let Some(bracketed) = host_port.strip_prefix('[') {
        let (host, port) = bracketed.split_once(']')?;
        if !port.is_empty() && !port.starts_with(':') {
            return None;
        }
        host.parse::<std::net::Ipv6Addr>().ok()?;
        return Some(host.to_lowercase());
    }
    if host_port.parse::<std::net::Ipv6Addr>().is_ok() {
        return Some(host_port.to_lowercase());
    }
    let host = host_port.split(':').next()?;
    let decoded = if special && host.contains('%') {
        let mut bytes = Vec::with_capacity(host.len());
        let mut index = 0;
        while index < host.len() {
            if host.as_bytes()[index] == b'%' {
                let hex = host.get(index + 1..index + 3)?;
                bytes.push(u8::from_str_radix(hex, 16).ok()?);
                index += 3;
            } else {
                bytes.push(host.as_bytes()[index]);
                index += 1;
            }
        }
        String::from_utf8(bytes).ok()?
    } else {
        host.to_owned()
    };
    let trimmed = decoded.trim_end_matches('.');
    let host = if trimmed.is_empty() && decoded.starts_with('.') {
        ".".to_owned()
    } else {
        trimmed.to_lowercase()
    };
    if host == "." {
        return Some(host);
    }
    let units = host.encode_utf16().count();
    if units == 0 || units > 255 || host.starts_with('-') {
        return None;
    }
    for (index, label) in host.split('.').enumerate() {
        if (label.is_empty() && index != 0)
            || label.encode_utf16().count() > 63
            || label.starts_with('-')
            || label.ends_with('-')
            || !label
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_') || c as u32 > 127)
        {
            return None;
        }
    }
    Some(host)
}

fn append_email_random(result: &mut String, rng: &mut (impl Rng + CryptoRng)) {
    const ALPHABET: &[u8] = b"abcdefghijklmnopqrstuvwxyz1234567890";
    for _ in 0..8 {
        result.push(char::from(ALPHABET[rng.gen_range(0..ALPHABET.len())]));
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PasswordOptions {
    pub length: usize,
    pub uppercase: bool,
    pub lowercase: bool,
    pub numbers: bool,
    pub special: bool,
    pub min_numbers: usize,
    pub min_special: usize,
    pub avoid_ambiguous: bool,
}
impl Default for PasswordOptions {
    fn default() -> Self {
        Self {
            length: 14,
            uppercase: true,
            lowercase: true,
            numbers: true,
            special: false,
            min_numbers: 1,
            min_special: 0,
            avoid_ambiguous: false,
        }
    }
}
impl PasswordOptions {
    pub fn effective_length(&self) -> Result<usize> {
        ensure!(
            (5..=128).contains(&self.length),
            "Length must be from 5 to 128"
        );
        ensure!(
            self.min_numbers <= 9 && self.min_special <= 9,
            "Minimum numbers and special characters must be from 0 to 9"
        );
        ensure!(
            self.uppercase || self.lowercase || self.numbers || self.special,
            "Select at least one character type"
        );
        let required = usize::from(self.uppercase)
            + usize::from(self.lowercase)
            + if self.numbers {
                self.min_numbers.max(1)
            } else {
                0
            }
            + if self.special {
                self.min_special.max(1)
            } else {
                0
            };
        Ok(self.length.max(required))
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PassphraseOptions {
    pub words: usize,
    pub separator: String,
    pub capitalize: bool,
    pub include_number: bool,
}
impl Default for PassphraseOptions {
    fn default() -> Self {
        Self {
            words: 6,
            separator: "-".into(),
            capitalize: false,
            include_number: false,
        }
    }
}

impl PassphraseOptions {
    pub fn validate(&self) -> Result<()> {
        ensure!(
            (3..=20).contains(&self.words),
            "Number of words must be from 3 to 20"
        );
        ensure!(
            self.separator.chars().count() <= 1,
            "Word separator must be empty or one character"
        );
        ensure!(
            !self.separator.chars().any(char::is_control),
            "Word separator cannot be a control character"
        );
        Ok(())
    }
}

pub fn password(options: &PasswordOptions) -> Result<Zeroizing<String>> {
    password_with_rng(options, &mut OsRng)
}

pub(crate) fn password_with_rng(
    options: &PasswordOptions,
    rng: &mut (impl Rng + CryptoRng),
) -> Result<Zeroizing<String>> {
    let length = options.effective_length()?;
    let upper: &[u8] = if options.avoid_ambiguous {
        b"ABCDEFGHJKLMNPQRSTUVWXYZ"
    } else {
        b"ABCDEFGHIJKLMNOPQRSTUVWXYZ"
    };
    let lower: &[u8] = if options.avoid_ambiguous {
        b"abcdefghijkmnopqrstuvwxyz"
    } else {
        b"abcdefghijklmnopqrstuvwxyz"
    };
    let digits: &[u8] = if options.avoid_ambiguous {
        b"23456789"
    } else {
        b"0123456789"
    };
    let groups = [
        (options.uppercase, 1, upper),
        (options.lowercase, 1, lower),
        (options.numbers, options.min_numbers.max(1), digits),
        (
            options.special,
            options.min_special.max(1),
            b"!@#$%^&*".as_slice(),
        ),
    ];
    let mut alphabet = Vec::new();
    let mut result = Zeroizing::new(String::with_capacity(length));
    for (enabled, count, group) in groups {
        if enabled {
            alphabet.extend_from_slice(group);
            for _ in 0..count {
                result.push(char::from(group[rng.gen_range(0..group.len())]));
            }
        }
    }
    while result.len() < length {
        result.push(char::from(alphabet[rng.gen_range(0..alphabet.len())]));
    }
    let mut bytes = Zeroizing::new(result.as_bytes().to_vec());
    bytes.shuffle(rng);
    result.clear();
    result.extend(bytes.iter().copied().map(char::from));
    Ok(result)
}

pub fn passphrase(options: &PassphraseOptions) -> Result<Zeroizing<String>> {
    passphrase_with_rng(options, &mut OsRng)
}

pub(crate) fn passphrase_with_rng(
    options: &PassphraseOptions,
    rng: &mut (impl Rng + CryptoRng),
) -> Result<Zeroizing<String>> {
    options.validate()?;
    let words: Vec<_> = include_str!("../assets/wordlists/eff-long.txt")
        .lines()
        .collect();
    let numbered = options
        .include_number
        .then(|| rng.gen_range(0..options.words));
    let mut result = Zeroizing::new(String::new());
    for index in 0..options.words {
        if index > 0 {
            result.push_str(&options.separator);
        }
        let word = words[rng.gen_range(0..words.len())];
        if options.capitalize {
            result.push(char::from(word.as_bytes()[0]).to_ascii_uppercase());
            result.push_str(&word[1..]);
        } else {
            result.push_str(word);
        }
        if numbered == Some(index) {
            result.push(char::from(b'0' + rng.gen_range(0..10)));
        }
    }
    Ok(result)
}

/// Organization requirements for generated passwords and passphrases; the default constrains nothing.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Policy {
    pub min_length: usize,
    pub use_uppercase: bool,
    pub use_lowercase: bool,
    pub use_numbers: bool,
    pub min_numbers: usize,
    pub use_special: bool,
    pub min_special: usize,
    pub min_words: usize,
    pub capitalize: bool,
    pub include_number: bool,
    /// The only password algorithm allowed; `None` leaves both available.
    pub password_type: Option<PasswordType>,
}

/// Password controls fixed by policy: flags are locked on, numbers are lower bounds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PasswordLocks {
    pub min_length: usize,
    pub uppercase: bool,
    pub lowercase: bool,
    pub numbers: bool,
    pub special: bool,
    pub min_numbers: usize,
    pub min_special: usize,
}

/// Passphrase controls fixed by policy: flags are locked on, `min_words` is a lower bound.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PassphraseLocks {
    pub min_words: usize,
    pub capitalize: bool,
    pub include_number: bool,
}

impl Policy {
    pub fn password_locks(&self) -> PasswordLocks {
        let min_numbers = self.min_numbers.max(usize::from(self.use_numbers)).min(9);
        let min_special = self.min_special.max(usize::from(self.use_special)).min(9);
        let required = usize::from(self.use_uppercase)
            + usize::from(self.use_lowercase)
            + min_numbers
            + min_special;
        PasswordLocks {
            min_length: self.min_length.max(required).clamp(5, 128),
            uppercase: self.use_uppercase,
            lowercase: self.use_lowercase,
            numbers: min_numbers > 0,
            special: min_special > 0,
            min_numbers,
            min_special,
        }
    }

    pub fn passphrase_locks(&self) -> PassphraseLocks {
        PassphraseLocks {
            min_words: self.min_words.clamp(3, 20),
            capitalize: self.capitalize,
            include_number: self.include_number,
        }
    }

    /// Returns the nearest options that satisfy the policy.
    pub fn apply_password(&self, options: &PasswordOptions) -> PasswordOptions {
        let locks = self.password_locks();
        let mut result = *options;
        result.uppercase |= locks.uppercase;
        result.lowercase |= locks.lowercase;
        result.numbers |= self.use_numbers;
        result.special |= self.use_special;
        if !(result.uppercase || result.lowercase || result.numbers || result.special) {
            result.uppercase = true;
            result.lowercase = true;
        }
        // A minimum without its use flag also turns the class on.
        result.numbers |= locks.numbers;
        result.special |= locks.special;
        if result.numbers {
            result.min_numbers = result.min_numbers.clamp(locks.min_numbers, 9);
        }
        if result.special {
            result.min_special = result.min_special.clamp(locks.min_special, 9);
        }
        result.length = result.length.clamp(locks.min_length, 128);
        if let Ok(length) = result.effective_length() {
            result.length = length;
        }
        result
    }

    /// Returns the nearest options that satisfy the policy.
    pub fn apply_passphrase(&self, options: &PassphraseOptions) -> PassphraseOptions {
        let locks = self.passphrase_locks();
        PassphraseOptions {
            words: options.words.clamp(locks.min_words, 20),
            separator: options.separator.chars().take(1).collect(),
            capitalize: options.capitalize || locks.capitalize,
            include_number: options.include_number || locks.include_number,
        }
    }

    /// Combines one policy record, keeping the most restrictive values.
    fn merge(&mut self, data: &Value) -> Result<()> {
        ensure!(
            data.is_null() || data.is_object(),
            "Invalid generator policy data"
        );
        let number = |name: &str, current: usize| -> Result<usize> {
            let value = property(data, name);
            if value.is_null() {
                return Ok(current);
            }
            let value = value.as_i64().context("Invalid generator policy number")?;
            Ok(current.max(usize::try_from(value.max(0))?))
        };
        let flag = |name: &str, current: bool| -> Result<bool> {
            let value = property(data, name);
            if value.is_null() {
                return Ok(current);
            }
            Ok(value.as_bool().context("Invalid generator policy flag")? || current)
        };
        self.min_length = number("MinLength", self.min_length)?;
        self.use_uppercase = flag("UseUpper", self.use_uppercase)?;
        self.use_lowercase = flag("UseLower", self.use_lowercase)?;
        self.use_numbers = flag("UseNumbers", self.use_numbers)?;
        self.min_numbers = number("MinNumbers", self.min_numbers)?;
        self.use_special = flag("UseSpecial", self.use_special)?;
        self.min_special = number("MinSpecial", self.min_special)?;
        self.min_words = number("MinNumberWords", self.min_words)?;
        self.capitalize = flag("Capitalize", self.capitalize)?;
        self.include_number = flag("IncludeNumber", self.include_number)?;
        let kind = property(data, "OverridePasswordType");
        if self.password_type != Some(PasswordType::Password) && !kind.is_null() {
            self.password_type = match kind.as_str() {
                Some("password") => Some(PasswordType::Password),
                Some("passphrase") => Some(PasswordType::Passphrase),
                Some("") => None,
                _ => anyhow::bail!("Invalid generator policy password type"),
            };
        }
        Ok(())
    }
}

/// Synced policy facts retained in the encrypted account cache.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) enum PolicyState {
    Unavailable { reason: String },
    Ready(Policy),
}

impl PolicyState {
    /// Returns `None` when no policy constrains the account.
    pub(crate) fn from_sync(
        sync: &Value,
        organizations: &BTreeMap<String, Organization>,
    ) -> Option<Self> {
        match merge_policies(sync, organizations) {
            Ok(policy) => (policy != Policy::default()).then_some(Self::Ready(policy)),
            Err(error) => Some(Self::Unavailable {
                reason: format!("{error:#}"),
            }),
        }
    }
    pub(crate) fn policy(&self) -> Result<Policy> {
        match self {
            Self::Ready(policy) => Ok(*policy),
            Self::Unavailable { reason } => {
                anyhow::bail!("Sync to check generator policies: {reason}")
            }
        }
    }
}

/// Applies to every member including owners and administrators, as in the source client.
fn merge_policies(sync: &Value, organizations: &BTreeMap<String, Organization>) -> Result<Policy> {
    let mut result = Policy::default();
    for policy in crate::restrictions::policies(sync).context("Invalid policy inventory")? {
        // PolicyType::PasswordGenerator
        if property(policy, "Type").as_u64() != Some(2) {
            continue;
        }
        let id = property(policy, "OrganizationId")
            .as_str()
            .context("Missing generator policy organization")?
            .parse::<bitwarden_core::OrganizationId>()
            .context("Invalid generator policy organization")?
            .to_string();
        let applicable = organizations.get(&id).is_none_or(|org| {
            let member = matches!(org.status, Some(Status::Accepted | Status::Confirmed));
            // Invited and revoked memberships are absent from the source context, which enforces.
            (!org.is_provider_user && !member)
                || (org.enabled
                    && org.use_policies == Some(true)
                    && !org.is_provider_user
                    && member)
        });
        let enabled = property(policy, "Enabled")
            .as_bool()
            .context("Invalid generator policy enabled flag")?;
        if enabled && applicable {
            result.merge(property(policy, "Data"))?;
        }
    }
    Ok(result)
}
