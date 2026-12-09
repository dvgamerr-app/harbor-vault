//! Source UTF-16 input and email-context semantics for the native signup strength meter.
use anyhow::{Result, ensure};
use std::collections::HashSet;
use zeroize::Zeroizing;

const MAX_UNITS: usize = 256;
const MAX_EMAIL: usize = 1024;

/// Returns the source 0–4 score, or no score for an empty password, without changing its bytes.
///
/// # Errors
/// Rejects unbounded email context; this does not validate the password form or contact a server.
pub fn password_strength(password: &str, email: &str) -> Result<Option<u8>> {
    ensure!(
        email.len() <= MAX_EMAIL,
        "Email context exceeds its size limit"
    );
    if password.is_empty() {
        return Ok(None);
    }
    let mut inputs: Vec<Zeroizing<String>> = ["bitwarden", "bit", "warden"]
        .into_iter()
        .map(|text| Zeroizing::new(text.to_owned()))
        .collect();
    if let Some((local, _)) = email.split_once('@') {
        // ECMAScript trim includes BOM and excludes NEL, unlike Rust's Unicode whitespace.
        let local = Zeroizing::new(
            local
                .trim_matches(|ch| {
                    matches!(ch,
                        '\u{0009}'..='\u{000D}' | ' ' | '\u{00A0}' | '\u{1680}' |
                        '\u{2000}'..='\u{200A}' | '\u{2028}' | '\u{2029}' | '\u{202F}' |
                        '\u{205F}' | '\u{3000}' | '\u{FEFF}'
                    )
                })
                .to_lowercase(),
        );
        inputs.extend(
            local
                .split(|ch: char| !ch.is_ascii_alphanumeric())
                .map(|part| Zeroizing::new(part.to_owned())),
        );
    }
    let mut seen = HashSet::new();
    let inputs: Vec<_> = inputs
        .iter()
        .map(|value| value.as_str())
        .filter(|value| seen.insert(*value))
        .collect();
    // JavaScript indexes UTF-16 units; supplementary private-use scalars preserve those units injectively.
    let scored = Zeroizing::new(
        password
            .encode_utf16()
            .take(MAX_UNITS)
            .map(|unit| {
                char::from_u32(if (0xD800..=0xDFFF).contains(&unit) {
                    0xF0000 + u32::from(unit)
                } else {
                    u32::from(unit)
                })
                .expect("Mapped UTF-16 unit is a valid Unicode scalar")
            })
            .collect::<String>(),
    );
    Ok(Some(zxcvbn::zxcvbn_256(&scored, &inputs).score().into()))
}
