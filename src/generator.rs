//! Personal credential generation; no persistence, alias-service or clipboard IO.
use anyhow::{Result, ensure};
use rand::{CryptoRng, Rng, rngs::OsRng, seq::SliceRandom};
use serde::{Deserialize, Serialize};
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
