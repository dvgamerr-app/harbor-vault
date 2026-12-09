//! Windows browser discovery for the existing native messaging proxy.
mod windows;
use anyhow::{Context, Result, ensure};
use fs2::FileExt;
use serde_json::{Value, json};
use std::{
    fs,
    io::{Read, Write},
    path::{Path, PathBuf},
};

const NAME: &str = "com.8bit.bitwarden";
const DESCRIPTION: &str = "Harbor Vault desktop <-> browser bridge";
const PROXY: &str = "harbor-vault-proxy.exe";
const MAX_MANIFEST: usize = 16 * 1024;
const CHROME_ORIGINS: [&str; 4] = [
    "chrome-extension://nngceckbapebfimnlniiiahkandclblb/",
    "chrome-extension://hccnnhgbibccigepcmlgppchkpfdophk/",
    "chrome-extension://jbkfoedolllekgbhcbcoahefnbanhhlh/",
    "chrome-extension://ccnckbpmaceehanjmeomladnmlffdjgn/",
];
const FIREFOX_EXTENSION: &str = "{446900e4-71c2-419f-a6a7-df9c091e268b}";
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Hive {
    User,
    Machine,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum View {
    Bits32,
    Bits64,
}
const VIEWS: [View; 2] = [View::Bits32, View::Bits64];
#[derive(Clone, Copy, Debug)]
struct Browser {
    name: &'static str,
    key: &'static str,
    firefox: bool,
}
const BROWSERS: [Browser; 6] = [
    Browser {
        name: "Microsoft Edge",
        key: r"SOFTWARE\Microsoft\Edge\NativeMessagingHosts\com.8bit.bitwarden",
        firefox: false,
    },
    Browser {
        name: "Chrome",
        key: r"SOFTWARE\Google\Chrome\NativeMessagingHosts\com.8bit.bitwarden",
        firefox: false,
    },
    Browser {
        name: "Firefox",
        key: r"SOFTWARE\Mozilla\NativeMessagingHosts\com.8bit.bitwarden",
        firefox: true,
    },
    Browser {
        name: "Brave",
        key: r"SOFTWARE\BraveSoftware\Brave-Browser\NativeMessagingHosts\com.8bit.bitwarden",
        firefox: false,
    },
    Browser {
        name: "Chromium",
        key: r"SOFTWARE\Chromium\NativeMessagingHosts\com.8bit.bitwarden",
        firefox: false,
    },
    Browser {
        name: "Vivaldi",
        key: r"SOFTWARE\Vivaldi\NativeMessagingHosts\com.8bit.bitwarden",
        firefox: false,
    },
];
trait Registry {
    fn read(&self, hive: Hive, view: View, browser: Browser) -> Result<Option<String>>;
    fn write_user(&mut self, view: View, browser: Browser, manifest: &str) -> Result<()>;
}

/// Result of startup registration; a conflict never replaces another app's host.
#[derive(Debug)]
pub enum Outcome {
    Ready,
    Conflict(Vec<String>),
}
struct Plan {
    directory: PathBuf,
    chrome: Value,
    firefox: Value,
}
impl Plan {
    fn new(proxy: &Path, directory: PathBuf) -> Result<Self> {
        ensure!(
            proxy.is_absolute() && directory.is_absolute(),
            "Browser host paths must be absolute"
        );
        ensure!(
            proxy.is_file(),
            "The browser connection proxy is missing beside the app"
        );
        ensure!(
            proxy.file_name().is_some_and(|name| name == PROXY),
            "Unexpected browser proxy filename"
        );
        ensure!(
            !proxy
                .components()
                .chain(directory.components())
                .any(|c| matches!(c, std::path::Component::ParentDir)),
            "Browser host paths must not contain parent components"
        );
        let proxy = proxy
            .to_str()
            .context("Browser proxy path must be Unicode")?;
        windows::wide_path(proxy)?;
        windows::wide_path(
            directory
                .to_str()
                .context("Browser manifest directory must be Unicode")?,
        )?;
        let mut chrome = json!({"name":NAME,"description":DESCRIPTION,"path":proxy,"type":"stdio"});
        let mut firefox = chrome.clone();
        chrome["allowed_origins"] = json!(CHROME_ORIGINS);
        firefox["allowed_extensions"] = json!([FIREFOX_EXTENSION]);
        let plan = Self {
            directory,
            chrome,
            firefox,
        };
        for browser in [BROWSERS[0], BROWSERS[2]] {
            windows::wide_path(
                plan.path(browser)
                    .to_str()
                    .context("Invalid browser manifest path")?,
            )?;
            ensure!(
                serde_json::to_vec_pretty(plan.manifest(browser))?.len() <= MAX_MANIFEST,
                "Browser host manifest exceeds its size limit"
            );
        }
        Ok(plan)
    }
    fn path(&self, browser: Browser) -> PathBuf {
        self.directory.join(if browser.firefox {
            "firefox.json"
        } else {
            "chrome.json"
        })
    }
    fn manifest(&self, browser: Browser) -> &Value {
        if browser.firefox {
            &self.firefox
        } else {
            &self.chrome
        }
    }
}

/// Registers the source host name without taking over another desktop installation.
/// # Errors
/// Reports missing proxy, invalid/pending files, unavailable registry and partial-write failures.
pub fn register_current() -> Result<Outcome> {
    let executable = std::env::current_exe()?;
    let proxy = executable
        .parent()
        .context("No application directory")?
        .join(PROXY);
    let scope = crate::native_messaging::default_scope()?;
    let directory = scope
        .parent()
        .context("No native host directory")?
        .join("browsers");
    let plan = Plan::new(&proxy, directory)?;
    register(&plan, &mut windows::WindowsRegistry)
}

fn conflicting_browsers(plan: &Plan, registry: &impl Registry) -> Result<Vec<String>> {
    let mut conflicts = Vec::new();
    for browser in BROWSERS {
        let expected = plan.path(browser);
        let expected = expected
            .to_str()
            .context("Browser manifest path must be Unicode")?;
        let mut conflict = false;
        for hive in [Hive::User, Hive::Machine] {
            for view in VIEWS {
                if let Some(current) = registry.read(hive, view, browser).with_context(|| {
                    format!("Cannot inspect {} browser connection", browser.name)
                })? && !windows::same_path(&current, expected)?
                {
                    conflict = true;
                }
            }
        }
        if conflict {
            conflicts.push(browser.name.to_owned());
        }
    }
    Ok(conflicts)
}

fn register(plan: &Plan, registry: &mut impl Registry) -> Result<Outcome> {
    let conflicts = conflicting_browsers(plan, registry)?;
    if !conflicts.is_empty() {
        return Ok(Outcome::Conflict(conflicts));
    }
    fs::create_dir_all(&plan.directory).context("Cannot create browser connection directory")?;
    reject_link(&plan.directory)?;
    let lock_path = plan.directory.join("registration.lock");
    reject_link(&lock_path)?;
    let lock = fs::OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .open(lock_path)?;
    lock.lock_exclusive()
        .context("Cannot serialize browser host registration")?;
    for browser in [BROWSERS[0], BROWSERS[2]] {
        validate_manifest(&plan.path(browser), plan.manifest(browser))?;
    }
    for browser in [BROWSERS[0], BROWSERS[2]] {
        write_manifest(&plan.path(browser), plan.manifest(browser))?;
    }
    let conflicts = conflicting_browsers(plan, registry)?;
    if !conflicts.is_empty() {
        return Ok(Outcome::Conflict(conflicts));
    }
    for browser in BROWSERS {
        for view in VIEWS {
            registry.write_user(view,browser,plan.path(browser).to_str().context("Invalid browser manifest path")?)
            .with_context(||format!("Cannot finish {} browser connection; existing valid manifests were retained",browser.name))?;
        }
    }
    Ok(Outcome::Ready)
}

fn reject_link(path: &Path) -> Result<()> {
    match fs::symlink_metadata(path) {
        Ok(metadata) => {
            use std::os::windows::fs::MetadataExt;
            ensure!(
                metadata.file_attributes() & 0x400 == 0,
                "Browser connection path is a reparse point"
            );
            Ok(())
        }
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(error) => Err(error.into()),
    }
}
fn read_manifest(path: &Path) -> Result<Option<Value>> {
    reject_link(path)?;
    let file = match fs::File::open(path) {
        Ok(file) => file,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(error.into()),
    };
    let mut bytes = Vec::new();
    file.take(MAX_MANIFEST as u64 + 1).read_to_end(&mut bytes)?;
    ensure!(
        bytes.len() <= MAX_MANIFEST,
        "Browser host manifest exceeds its size limit"
    );
    serde_json::from_slice(&bytes)
        .context("Invalid existing browser host manifest")
        .map(Some)
}
fn validate_manifest(path: &Path, desired: &Value) -> Result<()> {
    ensure!(
        !path.with_extension("pending").try_exists()?,
        "Browser host manifest has a pending write; existing files were retained"
    );
    if let Some(current) = read_manifest(path)? {
        let old_path = current["path"]
            .as_str()
            .context("Invalid existing browser proxy path")?;
        ensure!(
            Path::new(old_path).is_absolute()
                && Path::new(old_path)
                    .file_name()
                    .is_some_and(|name| name == PROXY),
            "Existing browser manifest belongs to another app"
        );
        let mut owned = desired.clone();
        owned["path"] = old_path.into();
        ensure!(
            current == owned,
            "Existing browser host manifest was modified; it was retained"
        );
    }
    Ok(())
}
fn write_manifest(path: &Path, desired: &Value) -> Result<()> {
    validate_manifest(path, desired)?;
    if read_manifest(path)?.as_ref() == Some(desired) {
        return Ok(());
    }
    let pending = path.with_extension("pending");
    let bytes = serde_json::to_vec_pretty(desired)?;
    let mut file = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&pending)
        .context("Cannot stage browser host manifest; existing data was retained")?;
    file.write_all(&bytes)?;
    file.sync_all()?;
    drop(file);
    fs::rename(&pending, path)
        .context("Cannot replace browser host manifest; previous and pending data were retained")
}
