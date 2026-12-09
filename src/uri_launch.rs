//! Source-desktop Login launch projection; OS dispatch remains with the native UI.
use crate::vault::{Item, Kind};
use std::{collections::HashSet, sync::LazyLock};
use zeroize::Zeroizing;

static SUFFIXES: LazyLock<HashSet<&'static str>> = LazyLock::new(|| {
    include_str!("../assets/uri-public-suffixes.txt")
        .lines()
        .collect()
});

fn has_domain(value: &str) -> bool {
    let value = value.trim_matches(crate::search::whitespace);
    if value.starts_with("data:") || value.starts_with("about:") {
        return false;
    }
    let Some(host) = crate::search_hostname::hostname(value) else {
        return false;
    };
    if host == "localhost" || crate::search_hostname::ip_kind(&host) == Some(true) {
        return true;
    }
    let labels: Vec<_> = host.split('.').collect();
    let mut suffix_length = 1;
    for index in 0..labels.len() {
        let suffix = labels[index..].join(".");
        if SUFFIXES.contains(format!("!{suffix}").as_str()) {
            return true;
        }
        if SUFFIXES.contains(suffix.as_str()) {
            suffix_length = suffix_length.max(labels.len() - index);
        }
        if index + 1 < labels.len()
            && !labels[index].is_empty()
            && SUFFIXES.contains(format!("*.{}", labels[index + 1..].join(".")).as_str())
        {
            suffix_length = suffix_length.max(labels.len() - index);
        }
    }
    labels.len() > suffix_length && !labels[labels.len() - suffix_length - 1].is_empty()
}

pub fn project(value: &str, match_detection: Option<i64>) -> Option<Zeroizing<String>> {
    if match_detection == Some(4) {
        return None;
    }
    let uri = Zeroizing::new(if !value.contains("://") && has_domain(value) {
        format!("http://{value}")
    } else {
        value.to_owned()
    });
    let lower = Zeroizing::new(uri.to_lowercase());
    [
        "https://",
        "http://",
        "ssh://",
        "ftp://",
        "sftp://",
        "irc://",
        "vnc://",
        "rdp://",
        "ms-rd:",
        "chrome://",
        "iosapp://",
        "androidapp://",
    ]
    .iter()
    .any(|scheme| lower.starts_with(scheme))
    .then_some(uri)
}

pub fn first(item: &Item) -> Option<Zeroizing<String>> {
    if item.kind != Kind::Login || item.decryption_failure {
        return None;
    }
    if let Some(rows) = &item.uris {
        rows.iter()
            .find_map(|row| project(&row.uri, row.match_detection))
    } else {
        project(&item.uri, None)
    }
}
