//! Public personal generator configuration, scoped to a portable account.
use crate::{
    account_state::{self, ActiveAccount},
    generator::{PassphraseOptions, PasswordOptions},
};
use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize};
use std::{
    fs,
    io::{Read, Write},
    path::Path,
};

const MAX_BYTES: usize = 65536;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum PasswordType {
    #[default]
    Password,
    Passphrase,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum GeneratorType {
    #[default]
    Password,
    Username,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum UsernameType {
    #[default]
    Word,
    #[serde(rename = "subaddress")]
    PlusAddress,
    Catchall,
}
impl UsernameType {
    pub fn ui_value(self) -> &'static str {
        match self {
            Self::Word => "word",
            Self::PlusAddress => "plus",
            Self::Catchall => "catchall",
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct UsernameOptions {
    pub kind: UsernameType,
    pub word_capitalize: bool,
    pub word_include_number: bool,
    pub email: String,
    pub domain: String,
    pub catchall_website: bool,
}
impl UsernameOptions {
    fn apply_account_defaults(&mut self, account: &ActiveAccount) {
        let email = match account {
            ActiveAccount::Saved(account) => account.email.as_str(),
            ActiveAccount::Local {} => "",
        };
        if self
            .email
            .trim_matches(crate::search::whitespace)
            .is_empty()
        {
            self.email = email.to_owned();
        }
        if self
            .domain
            .trim_matches(crate::search::whitespace)
            .is_empty()
        {
            static PARSER: std::sync::OnceLock<regex::Regex> = std::sync::OnceLock::new();
            let parser = PARSER.get_or_init(|| {
                regex::Regex::new(r"[^@]+@(?<domain>[^\r\n\x{2028}\x{2029}]+)")
                    .expect("Static source account-domain pattern")
            });
            self.domain = parser
                .captures(email)
                .map(|capture| capture["domain"].to_owned())
                .unwrap_or_default();
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Options {
    pub kind: PasswordType,
    pub password: PasswordOptions,
    pub passphrase: PassphraseOptions,
    #[serde(default)]
    pub selected: GeneratorType,
    #[serde(default)]
    pub username: UsernameOptions,
}
impl Options {
    pub fn validate(&self) -> Result<()> {
        ensure!(
            self.password.effective_length()? == self.password.length,
            "Saved password length is below the required character counts"
        );
        self.passphrase.validate()
    }
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Entry {
    account: ActiveAccount,
    options: Options,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Preferences {
    version: u32,
    accounts: Vec<Entry>,
}

fn read(base: &Path) -> Result<Preferences> {
    let file = match fs::File::open(base.with_extension("generator-settings")) {
        Ok(file) => file,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            return Ok(Preferences {
                version: 2,
                accounts: Vec::new(),
            });
        }
        Err(error) => return Err(error.into()),
    };
    let mut bytes = Vec::new();
    file.take(MAX_BYTES as u64 + 1).read_to_end(&mut bytes)?;
    ensure!(
        bytes.len() <= MAX_BYTES,
        "Generator settings exceed their size limit"
    );
    let mut preferences: Preferences =
        serde_json::from_slice(&bytes).context("Invalid generator settings")?;
    ensure!(
        matches!(preferences.version, 1 | 2),
        "Unsupported generator settings version"
    );
    for (index, entry) in preferences.accounts.iter().enumerate() {
        ensure!(
            account_state::normalize(&entry.account)? == entry.account,
            "Generator account identity is not canonical"
        );
        ensure!(
            !preferences.accounts[..index]
                .iter()
                .any(|other| other.account == entry.account),
            "Duplicate generator account settings"
        );
        entry.options.validate()?;
    }
    preferences.version = 2;
    Ok(preferences)
}

pub fn load(base: &Path, account: &ActiveAccount) -> Result<Options> {
    let account = account_state::normalize(account)?;
    let mut options = read(base)?
        .accounts
        .into_iter()
        .find(|entry| entry.account == account)
        .map_or_else(Options::default, |entry| entry.options);
    options.username.apply_account_defaults(&account);
    Ok(options)
}

pub fn save(base: &Path, account: &ActiveAccount, options: &Options) -> Result<()> {
    options.validate()?;
    let account = account_state::normalize(account)?;
    let mut preferences = read(base).context("Previous generator settings retained")?;
    match preferences
        .accounts
        .iter_mut()
        .find(|entry| entry.account == account)
    {
        Some(entry) => entry.options = options.clone(),
        None => preferences.accounts.push(Entry {
            account,
            options: options.clone(),
        }),
    }
    write(base, &preferences)
}

/// Removes only this account's options on logout; Lock keeps them on disk.
pub fn remove(base: &Path, account: &ActiveAccount) -> Result<()> {
    let account = account_state::normalize(account)?;
    let mut preferences = read(base).context("Previous generator settings retained")?;
    let count = preferences.accounts.len();
    preferences
        .accounts
        .retain(|entry| entry.account != account);
    if preferences.accounts.len() != count {
        write(base, &preferences)?;
    }
    Ok(())
}

fn write(base: &Path, preferences: &Preferences) -> Result<()> {
    let bytes = serde_json::to_vec(preferences)?;
    ensure!(
        bytes.len() <= MAX_BYTES,
        "Generator settings exceed their size limit"
    );
    let pending = base.with_extension("generator-settings.pending");
    let mut options = fs::OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    let mut file = options
        .open(&pending)
        .context("Cannot save generator settings; previous pending file retained")?;
    file.write_all(&bytes)?;
    file.sync_all()?;
    drop(file);
    fs::rename(&pending, base.with_extension("generator-settings"))
        .context("Cannot replace generator settings; previous and pending files retained")
}
