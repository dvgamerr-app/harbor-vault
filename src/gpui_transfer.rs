//! The file choices of Import and Export; some exist only for server accounts.
use super::*;
use harbor_vault::locale::tr;
use harbor_vault::program_import::online::Service;
use harbor_vault::program_import::{PROGRAMS, Program, Source};
use harbor_vault::trf;
use std::io::Read;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) enum FileChoice {
    #[default]
    Json,
    Csv,
    Protected,
    /// Encrypted with the account key; import detects it inside plain JSON.
    AccountProtected,
    Zip,
    /// Another program, by its place in [`PROGRAMS`]; import only.
    Program(usize),
    /// Another password manager, without a file; import only.
    Online(Service),
}

impl FileChoice {
    pub(super) fn format(self) -> vault_transfer::TransferFormat {
        match self {
            Self::Csv => vault_transfer::TransferFormat::Csv,
            Self::Protected => vault_transfer::TransferFormat::PasswordProtectedJson,
            Self::Json
            | Self::AccountProtected
            | Self::Zip
            | Self::Program(_)
            | Self::Online(_) => vault_transfer::TransferFormat::Json,
        }
    }

    pub(super) fn extension(self) -> &'static str {
        match self {
            Self::Zip => "zip",
            Self::Program(index) => PROGRAMS[index].extensions,
            _ => self.format().extension(),
        }
    }

    pub(super) fn service(self) -> Option<Service> {
        match self {
            Self::Online(service) => Some(service),
            _ => None,
        }
    }

    /// The file needs a password, and can also need a key file, to be read.
    pub(super) fn keyed(self) -> bool {
        matches!(self, Self::Program(index) if PROGRAMS[index].encrypted)
    }

    pub(super) fn choices(import: bool, server: bool) -> TransferChoices {
        let mut choices = vec![Self::Json, Self::Csv, Self::Protected];
        if server {
            if !import {
                choices.push(Self::AccountProtected);
            }
            choices.push(Self::Zip);
        }
        if import {
            choices.extend(Service::ALL.map(Self::Online));
            choices.extend((0..PROGRAMS.len()).map(Self::Program));
        }
        TransferChoices::new(choices.into_iter().map(TransferChoice).collect::<Vec<_>>())
    }
}

pub(super) type TransferChoices = gpui_component::select::SearchableVec<TransferChoice>;

#[derive(Clone)]
pub(super) struct TransferChoice(FileChoice);

impl SelectItem for TransferChoice {
    type Value = FileChoice;
    fn title(&self) -> SharedString {
        match self.0 {
            FileChoice::Json => tr("Bitwarden (.json)"),
            FileChoice::Csv => tr("Bitwarden (.csv)"),
            FileChoice::Protected => tr("Bitwarden (.json) — password protected"),
            FileChoice::AccountProtected => tr("Bitwarden (.json) — this account only"),
            FileChoice::Zip => tr("Bitwarden (.zip) — with attachments"),
            FileChoice::Program(index) => PROGRAMS[index].name,
            FileChoice::Online(service) => {
                return trf!("{} — sign in to import", service.name()).into();
            }
        }
        .into()
    }
    fn value(&self) -> &Self::Value {
        &self.0
    }
}

/// The result line, including what a ZIP carried and what restrictions left out.
pub(super) fn summary_text(import: bool, summary: TransferSummary) -> String {
    let mut text = if import {
        trf!(
            "Imported {} items. Processed {} folders.",
            summary.items,
            summary.folders
        )
    } else {
        trf!(
            "Exported {} items and {} folders.",
            summary.items,
            summary.folders
        )
    };
    if summary.attachments > 0 {
        text.push_str(&format!(" Included {} attachments.", summary.attachments));
    }
    if summary.excluded > 0 {
        text.push_str(&trf!(
            " Excluded {} items that are restricted or cannot be exported.",
            summary.excluded
        ));
    }
    text
}

fn read_file(path: &std::path::Path) -> Result<Zeroizing<Vec<u8>>> {
    let info = std::fs::metadata(path).context("Cannot inspect the selected import file")?;
    anyhow::ensure!(info.is_file(), "Choose a regular import file");
    anyhow::ensure!(
        info.len() <= vault_transfer::MAX_BYTES as u64,
        "Import file exceeds 32 MiB"
    );
    let mut bytes = Zeroizing::new(Vec::new());
    std::fs::File::open(path)
        .context("Cannot open the selected import file")?
        .take(vault_transfer::MAX_BYTES as u64 + 1)
        .read_to_end(&mut bytes)?;
    Ok(bytes)
}

/// Runs on the job worker.
pub(super) fn run_transfer(
    backend: &mut DesktopVault,
    mode: TransferMode,
    choice: FileChoice,
    path: PathBuf,
    passwords: &TransferPasswords,
    control: &vault_transfer::TransferControl,
) -> Result<TransferSummary> {
    control.check()?;
    match (mode, choice) {
        (TransferMode::Import, FileChoice::Zip) => backend.import_zip_controlled(&path, control),
        (TransferMode::Import, _) => {
            let bytes = read_file(&path)?;
            if let FileChoice::Program(index) = choice {
                let program: &Program = &PROGRAMS[index];
                let key_file = passwords.key_file.as_deref().map(read_file).transpose()?;
                let source = Source {
                    bytes: &bytes,
                    password: &passwords.file,
                    key_file: key_file.as_ref().map(|bytes| bytes.as_slice()),
                };
                return backend.import_program(program, &source, control);
            }
            backend.import_password_controlled(&bytes, choice.format(), &passwords.file, control)
        }
        (TransferMode::Export, FileChoice::Zip) => {
            backend.export_zip_controlled(&path, &passwords.master, control)
        }
        (TransferMode::Export, FileChoice::AccountProtected) => {
            backend.export_account_encrypted_controlled(&path, &passwords.master, control)
        }
        (TransferMode::Export, _) => backend.export_password_controlled(
            &path,
            &passwords.master,
            choice.format(),
            &passwords.file,
            control,
        ),
    }
}
