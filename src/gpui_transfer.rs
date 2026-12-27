//! The file choices of Import and Export; some exist only for server accounts.
use super::*;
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
}

impl FileChoice {
    pub(super) fn format(self) -> vault_transfer::TransferFormat {
        match self {
            Self::Csv => vault_transfer::TransferFormat::Csv,
            Self::Protected => vault_transfer::TransferFormat::PasswordProtectedJson,
            Self::Json | Self::AccountProtected | Self::Zip => vault_transfer::TransferFormat::Json,
        }
    }

    pub(super) fn extension(self) -> &'static str {
        match self {
            Self::Zip => "zip",
            _ => self.format().extension(),
        }
    }

    pub(super) fn choices(import: bool, server: bool) -> Vec<TransferChoice> {
        let mut choices = vec![Self::Json, Self::Csv, Self::Protected];
        if server {
            if !import {
                choices.push(Self::AccountProtected);
            }
            choices.push(Self::Zip);
        }
        choices.into_iter().map(TransferChoice).collect()
    }
}

#[derive(Clone)]
pub(super) struct TransferChoice(FileChoice);

impl SelectItem for TransferChoice {
    type Value = FileChoice;
    fn title(&self) -> SharedString {
        match self.0 {
            FileChoice::Json => "Bitwarden (.json)",
            FileChoice::Csv => "Bitwarden (.csv)",
            FileChoice::Protected => "Bitwarden (.json) — password protected",
            FileChoice::AccountProtected => "Bitwarden (.json) — this account only",
            FileChoice::Zip => "Bitwarden (.zip) — with attachments",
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
        format!(
            "Imported {} items. Processed {} folders.",
            summary.items, summary.folders
        )
    } else {
        format!(
            "Exported {} items and {} folders.",
            summary.items, summary.folders
        )
    };
    if summary.attachments > 0 {
        text.push_str(&format!(" Included {} attachments.", summary.attachments));
    }
    if summary.excluded > 0 {
        text.push_str(&format!(
            " Excluded {} items that are restricted or cannot be exported.",
            summary.excluded
        ));
    }
    text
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
            let info =
                std::fs::metadata(&path).context("Cannot inspect the selected import file")?;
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
