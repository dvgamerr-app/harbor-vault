//! Recent events of this run for a diagnostic report. They stay in memory until the user saves them.
use crate::atomic_file;
use anyhow::{Context, Result};
use chrono::{DateTime, SecondsFormat, Utc};
use regex::Regex;
use std::{
    collections::VecDeque,
    path::Path,
    sync::{LazyLock, Mutex},
};

const CAPACITY: usize = 1000;
const MAX_MESSAGE: usize = 2000;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Level {
    Info,
    Error,
}

struct Event {
    time: DateTime<Utc>,
    level: Level,
    target: &'static str,
    message: String,
}

static EVENTS: Mutex<VecDeque<Event>> = Mutex::new(VecDeque::new());

/// Remembers an event; the oldest one makes room when the list is full.
pub fn record(level: Level, target: &'static str, message: &str) {
    let event = Event {
        time: Utc::now(),
        level,
        target,
        message: without_personal_data(message),
    };
    let mut events = EVENTS.lock().expect("Diagnostic events poisoned");
    if events.len() == CAPACITY {
        events.pop_front();
    }
    events.push_back(event);
}

/// Email addresses, quoted names, server names and the user folder say who the user is.
fn without_personal_data(message: &str) -> String {
    static PERSONAL: LazyLock<[(Regex, &str); 4]> = LazyLock::new(|| {
        [
            (r"[^\s@<>()]+@[^\s@<>()]+", "<email>"),
            (r#"(?i)\b(https?|wss?)://[^\s"')]+"#, "<address>"),
            (
                // A Windows user name can contain spaces.
                r"(?i)[a-z]:\\users\\[^\\/:]+|(/home/|/users/)[^/\s:]+",
                "<home>",
            ),
            (r#""[^"]*"|“[^”]*”"#, "<name>"),
        ]
        .map(|(pattern, name)| (Regex::new(pattern).expect("Valid pattern"), name))
    });
    let message: String = message.chars().take(MAX_MESSAGE).collect();
    PERSONAL.iter().fold(message, |text, (pattern, name)| {
        pattern.replace_all(&text, *name).into_owned()
    })
}

fn cell(text: &str) -> String {
    // A spreadsheet must not run a message as a formula.
    let guard = if text.starts_with(['=', '+', '-', '@']) {
        "'"
    } else {
        ""
    };
    format!("\"{guard}{}\"", text.replace('"', "\"\""))
}

/// The file name that Bitwarden uses, with this app's name.
pub fn file_name() -> String {
    format!(
        "Harbor-Vault-diagnostic-report-{}.csv",
        chrono::Local::now().format("%Y-%m-%d")
    )
}

/// Writes the remembered events with Bitwarden's columns.
///
/// # Errors
/// Fails when the file cannot be written.
pub fn save(path: &Path) -> Result<()> {
    let mut report = String::from("timestamp,level,target,message,fields\r\n");
    let about = format!(
        "Harbor Vault {} on {} {}",
        env!("CARGO_PKG_VERSION"),
        std::env::consts::OS,
        std::env::consts::ARCH
    );
    let mut line = |time: DateTime<Utc>, level: Level, target: &str, message: &str| {
        let level = match level {
            Level::Info => "Info",
            Level::Error => "Error",
        };
        report.push_str(&format!(
            "{},{level},{target},{},{{}}\r\n",
            time.to_rfc3339_opts(SecondsFormat::Millis, true),
            cell(message)
        ));
    };
    line(Utc::now(), Level::Info, "report", &about);
    for event in EVENTS.lock().expect("Diagnostic events poisoned").iter() {
        line(event.time, event.level, event.target, &event.message);
    }
    let mut pending = path.as_os_str().to_owned();
    pending.push(".pending");
    atomic_file::replace(Path::new(&pending), path, report.as_bytes())
        .context("Cannot save the diagnostic report")
}
