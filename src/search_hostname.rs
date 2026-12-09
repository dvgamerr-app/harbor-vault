//! Adapted from tldts-core 7.6.0; its MIT license is in licenses/tldts-core.txt.
use std::net::Ipv6Addr;
use zeroize::Zeroizing;

fn slash(ch: char) -> bool {
    matches!(ch, '/' | '\\')
}
fn delimiter(ch: char) -> bool {
    matches!(ch, '/' | '\\' | '?' | '#')
}
fn scheme(value: &str) -> bool {
    value
        .as_bytes()
        .first()
        .is_some_and(u8::is_ascii_alphabetic)
        && value
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'+' | b'-' | b'.'))
}
#[derive(Clone, Copy, PartialEq, Eq)]
enum SchemeKind {
    Other,
    Special,
    File,
}
fn scheme_kind(value: &str) -> SchemeKind {
    match value.to_ascii_lowercase().as_str() {
        "http" | "https" | "ftp" | "ws" | "wss" => SchemeKind::Special,
        "file" => SchemeKind::File,
        _ => SchemeKind::Other,
    }
}
fn file_host(value: &str) -> Option<&str> {
    let mut chars = value.char_indices();
    if !slash(chars.next()?.1) || !slash(chars.next()?.1) {
        return None;
    }
    Some(&value[2..])
}
fn trim_dots(value: &str) -> &str {
    let trimmed = value.trim_end_matches('.');
    if trimmed.is_empty() && !value.is_empty() {
        "."
    } else {
        trimmed
    }
}

pub(crate) fn hostname(value: &str) -> Option<String> {
    let value = value.trim_matches(crate::search::whitespace);
    if ["data:", "about:", "file:"]
        .iter()
        .any(|prefix| value.starts_with(prefix))
    {
        return None;
    }
    let clean = Zeroizing::new(
        value
            .chars()
            .filter(|ch| !matches!(ch, '\t' | '\r' | '\n'))
            .collect::<String>(),
    );
    let mut rest = clean.trim_matches(|ch| ch <= ' ');
    let lower = Zeroizing::new(rest.to_ascii_lowercase());
    if lower.starts_with("data:") || lower.starts_with("javascript:") {
        return None;
    }
    let mut special_url = true;
    let mut protocol = false;
    if rest.chars().take(2).count() == 2 && rest.chars().take(2).all(slash) {
        rest = rest.trim_start_matches(slash);
        protocol = true;
    } else if let Some(index) = rest.find(":/") {
        let prefix = &rest[..index];
        match scheme_kind(prefix) {
            SchemeKind::Special => {
                rest = rest[index + 1..].trim_start_matches(slash);
                protocol = true;
            }
            SchemeKind::File => {
                rest = file_host(&rest[index + 1..])?;
                protocol = true;
            }
            _ if scheme(prefix) => {
                rest = rest[index + 1..].strip_prefix("//")?;
                special_url = false;
                protocol = true;
            }
            _ => {
                if prefix
                    .as_bytes()
                    .first()
                    .is_some_and(u8::is_ascii_alphabetic)
                    && let Some((index, ':')) = prefix.char_indices().find(|(_, ch)| {
                        !ch.is_ascii_alphanumeric() && !matches!(ch, '+' | '-' | '.')
                    })
                    && scheme_kind(&prefix[..index]) != SchemeKind::Special
                    && !prefix[index..].chars().any(delimiter)
                {
                    return None;
                }
            }
        }
    }
    if !protocol && !rest.starts_with('[') {
        let authority = rest.split(delimiter).next()?;
        if let Some(colon) = authority.find(':') {
            let kind = scheme_kind(&authority[..colon]);
            let tail = &authority[colon + 1..];
            let userinfo = kind != SchemeKind::File && tail.contains('@');
            let port = kind == SchemeKind::Other
                && !tail.is_empty()
                && tail.bytes().all(|b| b.is_ascii_digit());
            if !userinfo && !port {
                if kind == SchemeKind::Special {
                    rest = rest[colon + 1..].trim_start_matches(slash);
                } else if kind == SchemeKind::File {
                    rest = file_host(&rest[colon + 1..])?;
                } else if !tail.contains(':') && (scheme(&authority[..colon]) || !tail.is_empty()) {
                    return None;
                }
            }
        }
    }
    let authority = rest
        .split(|ch| matches!(ch, '/' | '?' | '#') || (special_url && ch == '\\'))
        .next()?;
    let has_upper = authority.bytes().any(|b| b.is_ascii_uppercase());
    let host = authority.rsplit('@').next()?;
    if let Some(inner) = host.strip_prefix('[') {
        let (address, suffix) = inner.split_once(']')?;
        if !suffix.is_empty() && !suffix.starts_with(':') {
            return None;
        }
        address.parse::<Ipv6Addr>().ok()?;
        return Some(address.to_ascii_lowercase());
    }
    let host = if host.bytes().filter(|b| *b == b':').count() == 1 {
        host.split_once(':')?.0
    } else {
        host
    };
    let host = trim_dots(host);
    let decoded = Zeroizing::new(if special_url && host.contains('%') {
        decode(host)?.to_lowercase()
    } else if has_upper {
        host.to_lowercase()
    } else {
        host.to_owned()
    });
    let host = trim_dots(&decoded).to_owned();
    if host.parse::<Ipv6Addr>().is_ok() {
        return Some(host);
    }
    match ip_kind(&host) {
        Some(true) => return Some(host),
        None => return None,
        Some(false) => {}
    }
    if !valid(&host) {
        return None;
    }
    Some(host)
}

fn decode(value: &str) -> Option<String> {
    let mut out = Vec::with_capacity(value.len());
    let bytes = value.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' {
            let a = (*bytes.get(i + 1)? as char).to_digit(16)?;
            let b = (*bytes.get(i + 2)? as char).to_digit(16)?;
            out.push((a * 16 + b) as u8);
            i += 3;
        } else {
            out.push(bytes[i]);
            i += 1;
        }
    }
    let value = String::from_utf8(out).ok()?;
    if value.chars().any(|ch| {
        ch <= ' '
            || matches!(
                ch,
                '#' | '%'
                    | '/'
                    | ':'
                    | '<'
                    | '>'
                    | '?'
                    | '@'
                    | '['
                    | '\\'
                    | ']'
                    | '^'
                    | '|'
                    | '\u{7f}'
            )
    }) {
        return None;
    }
    Some(value)
}
fn valid(host: &str) -> bool {
    if host == "." {
        return true;
    }
    if host.is_empty() || host.encode_utf16().count() > 255 || host.starts_with('-') {
        return false;
    }
    host.split('.').enumerate().all(|(index, label)| {
        (index == 0 || !label.is_empty())
            && label.encode_utf16().count() <= 63
            && !label.starts_with('-')
            && !label.ends_with('-')
            && label
                .chars()
                .all(|ch| !ch.is_ascii() || ch.is_ascii_alphanumeric() || matches!(ch, '-' | '_'))
    })
}
fn ipv4(host: &str) -> bool {
    let parts = host.split('.').collect::<Vec<_>>();
    if !(1..=4).contains(&parts.len()) {
        return false;
    }
    parts.iter().enumerate().all(|(index, part)| {
        let (digits, radix) = if part.starts_with("0x") || part.starts_with("0X") {
            (&part[2..], 16)
        } else if part.len() > 1 && part.starts_with('0') {
            (*part, 8)
        } else {
            (*part, 10)
        };
        let value = if digits.is_empty() && radix == 16 {
            Some(0)
        } else {
            u64::from_str_radix(digits, radix).ok()
        };
        value.is_some_and(|value| {
            value
                <= if index + 1 == parts.len() {
                    0xffff_ffffu64 >> (8 * index)
                } else {
                    255
                }
        })
    })
}
pub(crate) fn ip_kind(host: &str) -> Option<bool> {
    if host.contains(':') {
        return Some(host.parse::<Ipv6Addr>().is_ok());
    }
    if !host.is_ascii() {
        let mut mapped = String::new();
        for ch in host.chars() {
            if ch.is_ascii() {
                mapped.push(ch);
                continue;
            }
            let cp = ch as u32;
            let entry = IP_MAPPING
                .iter()
                .find(|(first, last, _)| (*first..=*last).contains(&cp));
            if let Some(&(first, _, value)) = entry {
                if value == 0 {
                    continue;
                }
                if value < 128 {
                    mapped.push(char::from_u32(value + cp - first)?);
                } else if value < 2000 {
                    mapped.push_str(&(value - 1000 + cp - first).to_string());
                } else {
                    mapped.push(char::from_u32(value >> 8)?);
                    mapped.push(char::from_u32(value & 255)?);
                }
            } else {
                mapped.push('g');
            }
        }
        return ip_kind(mapped.trim_end_matches('.'));
    }
    let last = host.rsplit('.').next().unwrap_or_default();
    let numeric = (!last.is_empty() && last.bytes().all(|b| b.is_ascii_digit()))
        || last
            .strip_prefix("0x")
            .is_some_and(|tail| tail.bytes().all(|b| b.is_ascii_hexdigit()));
    if numeric {
        if ipv4(host) { Some(true) } else { None }
    } else {
        Some(false)
    }
}

const IP_MAPPING: &[(u32, u32, u32)] = &[
    (170, 170, 97),
    (173, 173, 0),
    (178, 179, 50),
    (185, 185, 49),
    (739, 739, 120),
    (847, 847, 0),
    (4447, 4448, 0),
    (6068, 6069, 0),
    (6155, 6159, 0),
    (7468, 7468, 97),
    (7470, 7470, 98),
    (7472, 7473, 100),
    (7491, 7491, 97),
    (7495, 7495, 98),
    (7496, 7497, 100),
    (7580, 7580, 99),
    (7584, 7584, 102),
    (8203, 8203, 0),
    (8288, 8292, 0),
    (8298, 8303, 0),
    (8304, 8304, 48),
    (8308, 8313, 52),
    (8320, 8329, 48),
    (8336, 8336, 97),
    (8337, 8337, 101),
    (8339, 8339, 120),
    (8450, 8450, 99),
    (8492, 8493, 98),
    (8495, 8495, 101),
    (8496, 8497, 101),
    (8517, 8517, 100),
    (8518, 8519, 100),
    (8553, 8553, 120),
    (8557, 8558, 99),
    (8569, 8569, 120),
    (8573, 8574, 99),
    (9312, 9320, 49),
    (9321, 9331, 1010),
    (9398, 9403, 97),
    (9421, 9421, 120),
    (9424, 9429, 97),
    (9447, 9447, 120),
    (9450, 9450, 48),
    (12290, 12290, 46),
    (12644, 12644, 0),
    (12881, 12895, 1021),
    (12977, 12991, 1036),
    (13170, 13170, 25697),
    (13252, 13252, 25443),
    (13253, 13253, 25444),
    (13256, 13256, 25698),
    (42994, 42994, 99),
    (42995, 42995, 102),
    (64256, 64256, 26214),
    (65024, 65039, 0),
    (65279, 65279, 0),
    (65294, 65294, 46),
    (65296, 65305, 48),
    (65313, 65318, 97),
    (65336, 65336, 120),
    (65345, 65350, 97),
    (65368, 65368, 120),
    (65377, 65377, 46),
    (65440, 65440, 0),
    (113824, 113827, 0),
    (117974, 117979, 97),
    (117997, 117997, 120),
    (118000, 118009, 48),
    (119155, 119162, 0),
    (119808, 119813, 97),
    (119831, 119831, 120),
    (119834, 119839, 97),
    (119857, 119857, 120),
    (119860, 119865, 97),
    (119883, 119883, 120),
    (119886, 119891, 97),
    (119909, 119909, 120),
    (119912, 119917, 97),
    (119935, 119935, 120),
    (119938, 119943, 97),
    (119961, 119961, 120),
    (119964, 119964, 97),
    (119966, 119967, 99),
    (119987, 119987, 120),
    (119990, 119993, 97),
    (119995, 119995, 102),
    (120013, 120013, 120),
    (120016, 120021, 97),
    (120039, 120039, 120),
    (120042, 120047, 97),
    (120065, 120065, 120),
    (120068, 120069, 97),
    (120071, 120073, 100),
    (120091, 120091, 120),
    (120094, 120099, 97),
    (120117, 120117, 120),
    (120120, 120121, 97),
    (120123, 120125, 100),
    (120143, 120143, 120),
    (120146, 120151, 97),
    (120169, 120169, 120),
    (120172, 120177, 97),
    (120195, 120195, 120),
    (120198, 120203, 97),
    (120221, 120221, 120),
    (120224, 120229, 97),
    (120247, 120247, 120),
    (120250, 120255, 97),
    (120273, 120273, 120),
    (120276, 120281, 97),
    (120299, 120299, 120),
    (120302, 120307, 97),
    (120325, 120325, 120),
    (120328, 120333, 97),
    (120351, 120351, 120),
    (120354, 120359, 97),
    (120377, 120377, 120),
    (120380, 120385, 97),
    (120403, 120403, 120),
    (120406, 120411, 97),
    (120429, 120429, 120),
    (120432, 120437, 97),
    (120455, 120455, 120),
    (120458, 120463, 97),
    (120481, 120481, 120),
    (120782, 120791, 48),
    (120792, 120801, 48),
    (120802, 120811, 48),
    (120812, 120821, 48),
    (120822, 120831, 48),
    (127275, 127275, 99),
    (127277, 127277, 25444),
    (127280, 127285, 97),
    (127303, 127303, 120),
    (130032, 130041, 48),
    (917760, 917999, 0),
];
