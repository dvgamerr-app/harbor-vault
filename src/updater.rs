//! Updates from the GitHub Releases of the repository that built this program.
//!
//! The release workflow signs every installer. Nothing runs unless that signature matches the
//! public key compiled into this program, so replacing a release file is not enough.
use anyhow::{Context, Result, ensure};
use base64::{Engine, engine::general_purpose::STANDARD};
use reqwest::blocking::{Client, Response};
use ring::signature::{ED25519, UnparsedPublicKey};
use sha2::{Digest, Sha256};
use std::{
    fs,
    io::Read,
    path::{Path, PathBuf},
    time::Duration,
};

const SETUP_LIMIT: u64 = 200 * 1024 * 1024;
const SMALL_LIMIT: u64 = 1024 * 1024;
const SETUP_FILE: &str = "harbor-vault-setup.exe";

/// Where updates come from and the key that must have signed them.
#[derive(Clone)]
pub struct Source {
    pub api: String,
    pub repository: String,
    pub key: Vec<u8>,
}
impl Source {
    /// The source set by the release workflow. Other builds and uninstalled copies have none.
    pub fn built_in() -> Option<Self> {
        let repository = option_env!("HARBOR_UPDATE_REPOSITORY")?;
        let key = STANDARD.decode(option_env!("HARBOR_UPDATE_KEY")?).ok()?;
        installation()?;
        Some(Self {
            api: "https://api.github.com".into(),
            repository: repository.into(),
            key,
        })
    }
}

#[derive(Clone, Debug)]
pub struct Release {
    pub version: String,
    setup: u64,
    signature: u64,
}

/// The folder of this program when the installer put it there.
fn installation() -> Option<PathBuf> {
    let folder = std::env::current_exe().ok()?.parent()?.to_owned();
    folder.join("uninstall.exe").is_file().then_some(folder)
}

fn numbers(version: &str) -> Option<[u64; 3]> {
    let mut parts = version.split('.').map(|part| part.parse().ok());
    let numbers = [parts.next()??, parts.next()??, parts.next()??];
    parts.next().is_none().then_some(numbers)
}

fn client() -> Result<Client> {
    // The whole download has to fit the timeout.
    Ok(Client::builder()
        .timeout(Duration::from_secs(600))
        .connect_timeout(Duration::from_secs(20))
        .user_agent("HarborVault")
        .build()?)
}

fn read(response: Response, limit: u64) -> Result<Vec<u8>> {
    let status = response.status();
    ensure!(status.is_success(), "GitHub answered {status}");
    let mut bytes = Vec::new();
    response.take(limit + 1).read_to_end(&mut bytes)?;
    ensure!(bytes.len() as u64 <= limit, "The download is too large");
    Ok(bytes)
}

/// Finds a published release newer than this program.
///
/// # Errors
/// Fails when GitHub cannot be reached or the release lacks its installer or signature.
pub fn check(source: &Source) -> Result<Option<Release>> {
    let url = format!("{}/repos/{}/releases/latest", source.api, source.repository);
    let response = client()?.get(url).send().context("Cannot reach GitHub")?;
    if response.status() == reqwest::StatusCode::NOT_FOUND {
        return Ok(None);
    }
    let release: serde_json::Value = serde_json::from_slice(&read(response, SMALL_LIMIT)?)
        .context("GitHub sent an unreadable release")?;
    let version = release["tag_name"]
        .as_str()
        .and_then(|tag| match tag {
            "0.1" => Some("0.1.0"),
            _ => tag.strip_prefix('v'),
        })
        .context("The release has no version")?;
    let latest = numbers(version).context("The release version is not valid")?;
    if Some(latest) <= numbers(env!("CARGO_PKG_VERSION")) {
        return Ok(None);
    }
    let setup = format!("harbor-vault-{version}-setup.exe");
    let asset = |name: &str| {
        release["assets"]
            .as_array()
            .and_then(|assets| assets.iter().find(|asset| asset["name"] == name))
            .and_then(|asset| asset["id"].as_u64())
            .with_context(|| format!("The release has no {name}"))
    };
    Ok(Some(Release {
        version: version.into(),
        setup: asset(&setup)?,
        signature: asset(&format!("{setup}.sig"))?,
    }))
}

/// Downloads the installer into `folder` and keeps it only when its signature is valid.
///
/// # Errors
/// Fails on a network or disk error, or when the installer was not signed for this version.
pub fn download(source: &Source, release: &Release, folder: &Path) -> Result<PathBuf> {
    let client = client()?;
    let asset = |id: u64, limit| {
        let url = format!(
            "{}/repos/{}/releases/assets/{id}",
            source.api, source.repository
        );
        let response = client
            .get(url)
            .header("Accept", "application/octet-stream")
            .send()
            .context("Cannot download the update")?;
        read(response, limit)
    };
    let signature = String::from_utf8(asset(release.signature, SMALL_LIMIT)?)
        .ok()
        .and_then(|text| STANDARD.decode(text.trim()).ok())
        .context("The update signature is unreadable")?;
    let setup = asset(release.setup, SETUP_LIMIT)?;
    // The version is signed too, so an old installer cannot pass for a new one.
    let signed = format!(
        "harbor-vault {}\n{}",
        release.version,
        STANDARD.encode(Sha256::digest(&setup))
    );
    UnparsedPublicKey::new(&ED25519, &source.key)
        .verify(signed.as_bytes(), &signature)
        .ok()
        .context("The update is not signed by the publisher and was not installed")?;
    fs::create_dir_all(folder)?;
    let path = folder.join(SETUP_FILE);
    fs::write(&path, setup).context("Cannot save the update")?;
    Ok(path)
}

/// Removes the installer of an earlier update.
pub fn clean() {
    let removed = folder().and_then(|folder| Ok(fs::remove_file(folder.join(SETUP_FILE))?));
    if let Err(error) = removed
        && error
            .downcast_ref::<std::io::Error>()
            .is_none_or(|error| error.kind() != std::io::ErrorKind::NotFound)
    {
        eprintln!("Cannot remove the used update installer: {error:#}");
    }
}

/// Folder for the downloaded installer.
pub fn folder() -> Result<PathBuf> {
    let root = std::env::var_os("LOCALAPPDATA").context("LOCALAPPDATA is unavailable")?;
    Ok(PathBuf::from(root).join("Harbor Vault").join("update"))
}

/// Starts the installer, which waits for this program to exit, replaces it and opens it again.
///
/// # Errors
/// Fails when this copy was not installed or the installer cannot start.
pub fn install(setup: &Path) -> Result<()> {
    let folder = installation().context("This copy was not installed by the installer")?;
    let mut command = std::process::Command::new(setup);
    #[cfg(target_os = "windows")]
    std::os::windows::process::CommandExt::raw_arg(
        &mut command,
        // NSIS wants /D last and unquoted.
        format!("/S /UPDATE /D={}", folder.display()),
    );
    #[cfg(not(target_os = "windows"))]
    command.arg(folder);
    command.spawn().context("Cannot start the installer")?;
    Ok(())
}
