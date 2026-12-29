//! The language of the interface. The English text in the source is the key of every translation;
//! a text without one stays English.
use std::{
    collections::HashMap,
    sync::{PoisonError, RwLock},
};

type Table = HashMap<String, String>;
static CURRENT: RwLock<Option<&'static Table>> = RwLock::new(None);

/// Uses the language with this code, or the one of the system when the code is empty.
///
/// Every language that was used stays loaded, because drawn texts borrow from it.
pub fn set(code: &str) {
    let system = code.is_empty().then(system).flatten();
    let code = system.as_deref().unwrap_or(code);
    let base = code.split('-').next().unwrap_or_default();
    let table = LANGUAGES
        .iter()
        .find(|language| language.code == code)
        .or_else(|| LANGUAGES.iter().find(|language| language.code == base))
        .or_else(|| {
            LANGUAGES
                .iter()
                .find(|language| language.code.split('-').next() == Some(base))
        })
        .filter(|language| !language.texts.is_empty())
        .map(|language| {
            let table: Table =
                serde_json::from_str(language.texts).expect("Built-in translations are valid JSON");
            &*Box::leak(Box::new(table))
        });
    *CURRENT.write().unwrap_or_else(PoisonError::into_inner) = table;
}

fn find(text: &str) -> Option<&'static str> {
    CURRENT
        .read()
        .unwrap_or_else(PoisonError::into_inner)
        .and_then(|table| table.get(text))
        .map(String::as_str)
}

/// The translation of an interface text.
pub fn tr(text: &'static str) -> &'static str {
    find(text).unwrap_or(text)
}

/// The translation of a message that code made, with its own values in the place of `{1}`.
///
/// Messages stay English until they are shown, because the app also reads them.
pub fn tr_message(text: &str) -> String {
    if let Some(translation) = find(text) {
        return translation.to_owned();
    }
    CURRENT
        .read()
        .unwrap_or_else(PoisonError::into_inner)
        .iter()
        .flat_map(|table| table.iter())
        .filter(|(key, _)| is_message(key))
        .filter_map(|(key, translation)| Some((key.len(), fill(key, translation, text)?)))
        // The most specific message wins.
        .max_by_key(|(length, _)| *length)
        .map_or_else(|| text.to_owned(), |(_, text)| text)
}

/// Whether a template is specific enough to recognize a message by; a label such as "{1} item"
/// would match the end of unrelated messages.
fn is_message(key: &str) -> bool {
    key.contains("{1}")
        && (key.contains([':', ';'])
            || key.ends_with('.')
            || key
                .split_whitespace()
                .filter(|word| word.starts_with(char::is_alphabetic))
                .count()
                >= 3)
}

/// Translates a text that was made by `format!` from `template`; use [`crate::trf`].
pub fn translate_format(template: &str, text: String) -> String {
    // `{name}` and `{}` are numbered in the key: "Delete {1} folders?"
    let key: String = split(template)
        .into_iter()
        .enumerate()
        .map(|(index, piece)| match index {
            0 => piece.to_owned(),
            _ => format!("{{{index}}}{piece}"),
        })
        .collect();
    find(&key)
        .and_then(|translation| fill(&key, translation, &text))
        .unwrap_or(text)
}

/// The fixed pieces around the placeholders of a template.
fn split(template: &str) -> Vec<&str> {
    let mut parts = template.split('{');
    let mut pieces = vec![parts.next().unwrap_or_default()];
    pieces.extend(parts.map(|part| part.split_once('}').map_or(part, |(_, piece)| piece)));
    pieces
}

/// Takes the values out of `text`, which has the form of `key`, and puts them into `translation`.
fn fill(key: &str, translation: &str, text: &str) -> Option<String> {
    let pieces = split(key);
    let (first, rest) = pieces.split_first()?;
    let (last, middle) = rest.split_last()?;
    let mut values = text.strip_prefix(first)?.strip_suffix(last)?;
    let mut found = Vec::new();
    for piece in middle {
        let (value, after) = values.split_once(piece)?;
        found.push(value);
        values = after;
    }
    found.push(values);
    let mut out = String::new();
    let mut parts = translation.split('{');
    out.push_str(parts.next()?);
    for part in parts {
        let (number, piece) = part.split_once('}')?;
        out.push_str(found.get(number.parse::<usize>().ok()?.checked_sub(1)?)?);
        out.push_str(piece);
    }
    Some(out)
}

/// Like `format!`, in the language of the interface.
#[macro_export]
macro_rules! trf {
    ($template:literal $($arguments:tt)*) => {
        $crate::locale::translate_format($template, format!($template $($arguments)*))
    };
}

#[cfg(target_os = "windows")]
fn system() -> Option<String> {
    use windows_sys::Win32::Globalization::GetUserPreferredUILanguages;
    use windows_sys::Win32::Globalization::MUI_LANGUAGE_NAME;
    let (mut count, mut text, mut length) = (0, [0u16; 512], 512);
    // SAFETY: `length` is the size of the buffer.
    let found = unsafe {
        GetUserPreferredUILanguages(
            MUI_LANGUAGE_NAME,
            &mut count,
            text.as_mut_ptr(),
            &mut length,
        )
    };
    // The names are separated by zeros, the preferred one first.
    let end = text.iter().position(|unit| *unit == 0)?;
    (found != 0 && end > 0).then(|| String::from_utf16_lossy(&text[..end]))
}

#[cfg(not(target_os = "windows"))]
fn system() -> Option<String> {
    let name = std::env::var("LANG").ok()?;
    Some(name.split('.').next()?.replace('_', "-"))
}

pub struct Language {
    pub code: &'static str,
    /// The language in its own words.
    pub name: &'static str,
    texts: &'static str,
}

macro_rules! languages {
    ($($code:literal $name:literal)*) => {
        pub const LANGUAGES: &[Language] = &[
            Language { code: "en", name: "English", texts: "" },
            $(Language {
                code: $code,
                name: $name,
                texts: include_str!(concat!("../assets/locales/", $code, ".json")),
            },)*
        ];
    };
}
languages! {
    "af" "Afrikaans"
    "ar" "العربية الفصحى"
    "az" "Azərbaycanca"
    "be" "Беларуская"
    "bg" "български"
    "bn" "বাংলা"
    "bs" "bosanski jezik"
    "ca" "català"
    "cs" "čeština"
    "cy" "Cymraeg, y Gymraeg"
    "da" "dansk"
    "de" "Deutsch"
    "el" "Ελληνικά"
    "en-GB" "English (British)"
    "en-IN" "English (India)"
    "eo" "Esperanto"
    "es" "español"
    "et" "eesti"
    "eu" "euskara"
    "fa" "فارسی"
    "fi" "suomi"
    "fil" "Wikang Filipino"
    "fr" "français"
    "gl" "galego"
    "he" "עברית"
    "hi" "हिन्दी"
    "hr" "hrvatski"
    "hu" "magyar"
    "id" "Bahasa Indonesia"
    "it" "italiano"
    "ja" "日本語"
    "ka" "ქართული"
    "km" "ខ្មែរ, ខេមរភាសា, ភាសាខ្មែរ"
    "kn" "ಕನ್ನಡ"
    "ko" "한국어"
    "lt" "lietuvių kalba"
    "lv" "Latvietis"
    "me" "црногорски"
    "ml" "മലയാളം"
    "mr" "मराठी"
    "my" "ဗမာစကား"
    "nb" "norsk (bokmål)"
    "ne" "नेपाली"
    "nl" "Nederlands"
    "nn" "Norsk Nynorsk"
    "pl" "polski"
    "or" "ଓଡ଼ିଆ"
    "pt-BR" "português do Brasil"
    "pt-PT" "português"
    "ro" "română"
    "ru" "русский"
    "si" "සිංහල"
    "sk" "slovenčina"
    "sl" "Slovenski jezik, Slovenščina"
    "sr" "Српски"
    "sv" "svenska"
    "ta" "தமிழ்"
    "te" "తెలుగు"
    "th" "ไทย"
    "tr" "Türkçe"
    "uk" "українська"
    "vi" "Tiếng Việt"
    "zh-CN" "中文（中国大陆）"
    "zh-TW" "中文（台灣）"
}
