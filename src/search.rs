//! Basic vault search terms; category and folder scopes remain with their callers.
use crate::vault::Item;
use anyhow::Result;
use icu_normalizer::DecomposingNormalizerBorrowed;
use zeroize::{Zeroize, ZeroizeOnDrop, Zeroizing};

/// The source removes only this combining-mark block after canonical decomposition.
pub fn normalize(value: &str) -> String {
    let lower = Zeroizing::new(value.to_lowercase());
    DecomposingNormalizerBorrowed::new_nfd()
        .normalize_iter(lower.chars())
        .filter(|ch| !matches!(ch, '\u{300}'..='\u{36f}'))
        .collect()
}

/// ECMAScript whitespace used by source-compatible search and native form parsing.
pub fn whitespace(ch: char) -> bool {
    matches!(ch, '\u{9}'..='\u{d}' | ' ' | '\u{a0}' | '\u{1680}' |
        '\u{2000}'..='\u{200a}' | '\u{2028}' | '\u{2029}' | '\u{202f}' |
        '\u{205f}' | '\u{3000}' | '\u{feff}')
}

#[derive(Default, Zeroize, ZeroizeOnDrop)]
pub struct Query {
    terms: Vec<String>,
}
impl Query {
    pub fn new(value: &str) -> Self {
        let normalized = Zeroizing::new(normalize(value));
        let value = normalized.trim_matches(whitespace);
        static CJK: std::sync::LazyLock<regex::Regex> = std::sync::LazyLock::new(|| {
            regex::Regex::new(r"[\p{Han}\p{Hiragana}\p{Katakana}\p{Hangul}]")
                .expect("Static CJK script pattern")
        });
        if value.encode_utf16().count() < 2 && !CJK.is_match(value) {
            return Self::default();
        }
        Self {
            terms: value
                .split(whitespace)
                .filter(|term| !term.is_empty())
                .map(str::to_owned)
                .collect(),
        }
    }

    pub fn matches(
        &self,
        item: &Item,
        load_subtitle: impl FnOnce() -> Result<String>,
    ) -> Result<bool> {
        if self.terms.is_empty() {
            return Ok(true);
        }
        let mut targets = Zeroizing::new(vec![normalize(&item.name), normalize(&item.notes)]);
        if item.kind == crate::vault::Kind::Login {
            for uri in item.uri_rows() {
                if uri.match_detection != Some(4)
                    && let Some(host) = crate::search_hostname::hostname(&uri.uri)
                {
                    targets.push(normalize(&host));
                }
            }
        }
        let missing = self
            .terms
            .iter()
            .filter(|term| {
                !(term.encode_utf16().count() >= 8 && item.id.starts_with(term.as_str()))
                    && !targets.iter().any(|target| target.contains(term.as_str()))
            })
            .collect::<Vec<_>>();
        if missing.is_empty() {
            return Ok(true);
        }
        // One unreadable key or passkey must not stop the search of every other item.
        let Ok(raw) = load_subtitle().map(Zeroizing::new) else {
            return Ok(false);
        };
        let subtitle = Zeroizing::new(normalize(&raw));
        Ok(missing.iter().all(|term| subtitle.contains(term.as_str())))
    }
}
