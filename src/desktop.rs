//! Personal-vault operations shared with the native GPUI interface.
mod accounts;
mod passkeys;
mod row_actions;
mod row_copy;
use crate::account_page::AccountPage;
use crate::{
    server,
    vault::{self, Contents, Item, Kind, Unlocked},
};
pub use accounts::{AccountSessions, AccountSwitch, Expired, SessionActivity, SessionFocus};
/// The source desktop's limit of simultaneously signed-in server accounts.
pub const MAX_SERVER_ACCOUNTS: usize = 5;
use anyhow::{Context, Result, ensure};
use fs2::FileExt;
use std::{
    fs::{File, OpenOptions},
    path::{Path, PathBuf},
};

/// Personal-vault filters supported by the native item list.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Filter {
    #[default]
    All,
    Favorites,
    Kind(Kind),
    Trash,
    Archive,
}

pub use crate::vault_transfer::TransferSummary;
impl Filter {
    pub fn matches_category(self, item: &Item) -> bool {
        if item.trash != (self == Self::Trash) {
            return false;
        }
        if self != Self::Trash && item.archived != (self == Self::Archive) {
            return false;
        }
        match self {
            Self::All | Self::Trash | Self::Archive => true,
            Self::Favorites => item.favorite,
            Self::Kind(kind) => item.kind == kind,
        }
    }
}

enum OpenVault {
    Local(Unlocked),
    Server(Box<server::Session>),
}

#[cfg(target_os = "windows")]
#[derive(Clone, Copy, PartialEq, Eq)]
enum SharedRoute {
    Foreground,
    Background,
}

/// Export destinations are always new, owner-only files.
fn create_export(path: &Path) -> Result<File> {
    let mut options = OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    options
        .open(path)
        .context("Cannot create export; choose a new file without overwriting existing data")
}

/// Owns a personal vault and the same portable-file lock used by the egui app.
pub struct DesktopVault {
    path: PathBuf,
    opened: Option<OpenVault>,
    selected: Option<crate::account_state::ActiveAccount>,
    sessions: AccountSessions,
    #[cfg(target_os = "windows")]
    sharing: Option<crate::shared_unlock_runtime::Control>,
    online_account: Option<server::SavedAccount>,
    pending_login: Option<Box<crate::login_challenge::PendingLogin>>,
    pending_sso: Option<Box<crate::sso::Pending>>,
    pending_device: Option<Box<crate::device_login::Pending>>,
    login_request: Option<crate::auth_requests::Review>,
    pending_password_change: Option<Box<crate::password_change::Pending>>,
    account_page: Option<AccountPage>,
    signup: Option<crate::signup::Flow>,
    preference_notice: Option<String>,
    backup_error: Option<String>,
    search_cache: std::cell::RefCell<crate::advanced_search::Cache>,
    _file_lock: File,
}
impl DesktopVault {
    /// Acquires the portable vault lock without reading its encrypted contents.
    pub fn new(path: PathBuf) -> Result<Self> {
        let file = OpenOptions::new()
            .create(true)
            .truncate(false)
            .read(true)
            .write(true)
            .open(path.with_extension("lock"))?;
        file.try_lock_exclusive()
            .context("Another Harbor Vault window is already open")?;
        Ok(Self {
            path,
            opened: None,
            selected: None,
            sessions: AccountSessions::default(),
            #[cfg(target_os = "windows")]
            sharing: None,
            online_account: None,
            pending_login: None,
            pending_sso: None,
            pending_device: None,
            login_request: None,
            pending_password_change: None,
            account_page: None,
            signup: None,
            preference_notice: None,
            backup_error: None,
            search_cache: Default::default(),
            _file_lock: file,
        })
    }

    /// Returns the local encrypted vault path.
    pub fn path(&self) -> &Path {
        &self.path
    }

    /// Attaches the UI runtime's typed controller before a backend worker starts.
    #[cfg(target_os = "windows")]
    pub fn set_shared_unlock_control(
        &mut self,
        control: Option<crate::shared_unlock_runtime::Control>,
    ) {
        self.sharing = control;
    }

    /// Returns whether a local or server vault is currently open.
    pub fn is_open(&self) -> bool {
        self.opened.is_some()
    }

    /// Returns whether the current vault belongs to a server account.
    pub fn is_remote(&self) -> bool {
        matches!(self.opened, Some(OpenVault::Server(_)))
    }
    /// Captures an opaque original-key event from an actual local unlock, on an application worker.
    /// # Errors
    /// Reports protected identity or authenticated legacy-cache binding failures.
    #[cfg(target_os = "windows")]
    pub fn shared_unlock_snapshot(&self) -> Result<Option<crate::shared_unlock_runtime::Snapshot>> {
        match &self.opened {
            Some(OpenVault::Server(session)) => session.shared_snapshot(&self.path),
            _ => Ok(None),
        }
    }

    /// Identifies the open vault or an authenticated SSO account eligible for shared unlock.
    /// # Errors
    /// Rejects invalid account metadata; browser, OTP and setup routes return no account.
    #[cfg(target_os = "windows")]
    pub fn shared_unlock_account(&self) -> Result<Option<server::SavedAccount>> {
        if let Some(OpenVault::Server(session)) = &self.opened {
            return session.saved_account().map(Some);
        }
        match &self.pending_sso {
            Some(pending) if pending.shared_subject().is_some() => pending.account().map(Some),
            _ => Ok(None),
        }
    }
    /// Returns the non-secret identity that reconnects online after a connector or TDE Lock.
    pub fn online_account(&self) -> Option<&server::SavedAccount> {
        self.online_account.as_ref()
    }

    pub fn take_preference_notice(&mut self) -> Option<String> {
        self.preference_notice.take()
    }

    fn server_session_mut(&mut self) -> Result<&mut server::Session> {
        match &mut self.opened {
            Some(OpenVault::Server(session)) => Ok(session),
            _ => anyhow::bail!("Unlock a server account first"),
        }
    }

    /// Shows the phrase that identifies the open account.
    ///
    /// # Errors
    /// Rejects local or locked vaults and unavailable account keys.
    pub fn load_fingerprint(&mut self) -> Result<()> {
        let phrase = self.server_session_mut()?.fingerprint_phrase()?;
        self.account_page = Some(AccountPage::Fingerprint(phrase));
        Ok(())
    }

    /// Loads the devices that signed in to the open account.
    ///
    /// # Errors
    /// Rejects local or locked vaults, malformed lists and server failures.
    pub fn load_devices(&mut self) -> Result<()> {
        let devices = self.server_session_mut()?.devices()?;
        self.account_page = Some(AccountPage::Devices(devices));
        Ok(())
    }

    /// Checks whether the open account may be deleted, before asking for its password.
    ///
    /// # Errors
    /// Rejects accounts that an organization controls or that own a paid organization.
    pub fn prepare_account_deletion(&mut self) -> Result<()> {
        let session = self.server_session_mut()?;
        let owns_organizations = session.check_deletion()?;
        let has_password = session.has_master_password();
        self.account_page = Some(AccountPage::Delete {
            owns_organizations,
            has_password,
        });
        Ok(())
    }

    /// Emails the code that confirms deletion of an account without a master password.
    ///
    /// # Errors
    /// Reports a locked vault and server failures.
    pub fn send_deletion_code(&mut self) -> Result<()> {
        self.server_session_mut()?.send_deletion_code()
    }

    /// Deletes the open account on its server, then removes it from this device.
    ///
    /// # Errors
    /// Reports a wrong password or code, server refusal and local cleanup failures.
    pub fn delete_account(&mut self, secret: &str) -> Result<()> {
        self.server_session_mut()?.delete_account(secret)?;
        self.sign_out()
            .context("Your account was deleted, but its saved data on this device was not removed")
    }

    pub fn account_page(&self) -> Option<&AccountPage> {
        self.account_page.as_ref()
    }

    pub fn close_account_page(&mut self) {
        self.account_page = None;
    }

    /// Closes the vault and opens the form that changes its master password.
    ///
    /// # Errors
    /// Keeps the vault open when the account or its password policy cannot be read.
    pub fn start_password_change(&mut self) -> Result<()> {
        let pending = self.server_session_mut()?.change_password()?;
        self.lock();
        self.pending_password_change = Some(Box::new(pending));
        Ok(())
    }

    /// Loads the latest pending login request for the unlocked server account.
    ///
    /// # Errors
    /// Rejects local/locked vaults, malformed requests and server failures.
    pub fn load_login_request(&mut self) -> Result<()> {
        self.login_request = None;
        let Some(OpenVault::Server(session)) = &mut self.opened else {
            anyhow::bail!("Unlock a server account to review login requests");
        };
        self.login_request = session.login_request()?;
        Ok(())
    }
    /// Returns reviewed public metadata, never a bearer or vault key.
    pub fn login_request(&self) -> Option<&crate::auth_requests::Review> {
        self.is_open()
            .then_some(self.login_request.as_ref())
            .flatten()
    }
    /// Clears the review without responding to the requesting device.
    pub fn close_login_request(&mut self) {
        self.login_request = None;
    }
    /// Revalidates the reviewed request and explicitly approves or denies access.
    ///
    /// # Errors
    /// Rejects changed/expired/answered requests, cancellation and server failures.
    /// Every attempted answer consumes the review; reload before retrying an uncertain response.
    pub fn answer_login_request(
        &mut self,
        approve: bool,
        control: &crate::vault_transfer::TransferControl,
    ) -> Result<()> {
        let review = self
            .login_request
            .take()
            .context("Review a login request first")?;
        let Some(OpenVault::Server(session)) = &mut self.opened else {
            anyhow::bail!("Unlock the server account before responding");
        };
        session.answer_login_request(&review, approve, control)
    }

    fn store_active(&mut self, active: Option<crate::account_state::ActiveAccount>) {
        self.selected = active.clone();
        if let Some(crate::account_state::ActiveAccount::Saved(account)) = &active {
            let remembered = Self::account_catalog(&self.path).and_then(|catalog| {
                ensure!(
                    catalog.errors.is_empty(),
                    "Saved accounts could not be fully validated"
                );
                if catalog.accounts.contains(account) {
                    crate::account_order::remember(&self.path, account, &catalog.accounts)
                } else {
                    Ok(())
                }
            });
            if let Err(error) = remembered {
                self.add_preference_notice(&format!(
                    "Account selected, but its activity order could not be remembered: {error:#}"
                ));
            }
        }
        if let Err(error) = crate::account_state::save(&self.path, active.as_ref()) {
            let notice = self.preference_notice.get_or_insert_with(String::new);
            if !notice.is_empty() {
                notice.push('\n');
            }
            notice.push_str(&format!(
                "Vault operation completed, but startup account settings were not saved: {error:#}"
            ));
        }
    }

    fn remember_opened(&mut self) {
        self.preference_notice = None;
        if !self.is_open() {
            return;
        }
        if let Some(OpenVault::Server(session)) = &self.opened
            && let Err(error) = session.persist_shared_unlock_account(&self.path)
        {
            self.add_preference_notice(&format!(
                "Vault opened, but shared-unlock account context could not be saved: {error:#}"
            ));
        }
        if let Some(OpenVault::Server(session)) = &self.opened {
            let results = [
                crate::pin_unlock::rearm(&self.path, session),
                crate::biometric_unlock::rearm(&self.path, session),
            ];
            for error in results.into_iter().filter_map(Result::err) {
                self.add_preference_notice(&format!(
                    "Vault opened, but quick unlock could not be prepared: {error:#}"
                ));
            }
        }
        let active = self.active_account();
        match active {
            Ok(active) => self.store_active(Some(active)),
            Err(error) => self.add_preference_notice(&format!(
                "Vault opened, but its startup identity could not be remembered: {error:#}"
            )),
        }
    }

    /// Returns the current portable settings identity, never a credential.
    pub fn active_account(&self) -> Result<crate::account_state::ActiveAccount> {
        match &self.opened {
            Some(OpenVault::Local(_)) => Ok(crate::account_state::ActiveAccount::Local {}),
            Some(OpenVault::Server(session)) => session
                .saved_account()
                .map(crate::account_state::ActiveAccount::Saved),
            None => anyhow::bail!("Unlock a vault before changing account preferences"),
        }
    }
    /// Returns the selected route identity without exposing a session or credentials.
    pub fn selected_account(&self) -> Option<crate::account_state::ActiveAccount> {
        self.selected.clone()
    }

    fn generator_history_key(&self) -> Result<&[u8]> {
        match &self.opened {
            Some(OpenVault::Local(opened)) => Ok(&*opened.key),
            Some(OpenVault::Server(session)) => Ok(session.generator_history_key()),
            None => anyhow::bail!("Unlock the vault before using generator history"),
        }
    }

    pub fn generator_history(&self) -> Result<Vec<crate::generator_history::Entry>> {
        crate::generator_history::load(
            &self.path,
            &self.active_account()?,
            self.generator_history_key()?,
        )
    }

    pub fn track_generated(&self, entry: crate::generator_history::Entry) -> Result<()> {
        crate::generator_history::track(
            &self.path,
            &self.active_account()?,
            self.generator_history_key()?,
            entry,
        )
        .map(|_| ())
    }

    pub fn clear_generator_history(&self) -> Result<()> {
        crate::generator_history::clear(
            &self.path,
            &self.active_account()?,
            self.generator_history_key()?,
        )
    }

    /// Forwarding service settings of the open account.
    ///
    /// # Errors
    /// Rejects a locked vault and unreadable settings, which are left on disk.
    pub fn forwarder_settings(&self) -> Result<crate::forwarders::Saved> {
        crate::generator_preferences::load_forwarders(
            &self.path,
            &self.active_account()?,
            self.generator_history_key()?,
        )
    }

    /// Replaces the open account's forwarding service settings, encrypted with its key.
    ///
    /// # Errors
    /// Rejects a locked vault and retains previous or pending files it cannot replace.
    pub fn save_forwarder_settings(&self, settings: &crate::forwarders::Saved) -> Result<()> {
        crate::generator_preferences::save_forwarders(
            &self.path,
            &self.active_account()?,
            self.generator_history_key()?,
            settings,
        )
    }

    /// Organization requirements for the generator; a local vault has none.
    ///
    /// # Errors
    /// Rejects a locked vault and incomplete cached server policy metadata.
    pub fn generator_policy(&self) -> Result<crate::generator::Policy> {
        match &self.opened {
            Some(OpenVault::Server(session)) => session.generator_policy(),
            Some(OpenVault::Local(_)) => Ok(Default::default()),
            None => anyhow::bail!("Unlock the vault before using the generator"),
        }
    }

    /// Opens an existing vault or creates one only after password confirmation.
    pub fn open_local(&mut self, password: &str, confirmation: Option<&str>) -> Result<()> {
        self.check_inactive_account(&crate::account_state::ActiveAccount::Local {})?;
        self.cancel_login();
        ensure!(!self.is_open(), "Lock the current vault first");
        self.cancel_signup();
        self.cancel_password_change();
        let opened = if self.path.try_exists()? {
            vault::load(&self.path, password)?
        } else {
            ensure!(confirmation == Some(password), "Passwords do not match");
            let opened = vault::create(password)?;
            vault::save(&self.path, &opened)?;
            opened
        };
        let tag = opened.tag();
        self.set_opened(OpenVault::Local(opened))?;
        self.online_account = None;
        self.remember_opened();
        self.back_up(&tag);
        Ok(())
    }

    /// Requests a password hint only from a locked sign-in state, without changing vault data.
    pub fn request_password_hint(&self, address: &str, email: &str) -> Result<()> {
        ensure!(
            !self.is_open()
                && self.pending_login.is_none()
                && self.pending_password_change.is_none()
                && self.pending_sso.is_none()
                && self.pending_device.is_none(),
            "Return to sign-in before requesting a password hint"
        );
        crate::auth_help::request_password_hint(address, email)
    }

    /// Checks that a self-hosted server is reachable before asking for credentials.
    ///
    /// # Errors
    /// Returns an error for an invalid address, an unreachable host or a non-Bitwarden answer.
    pub fn probe_server(&self, address: &str) -> Result<()> {
        crate::auth_help::probe_server(address)
    }

    /// Starts the source registration service only while sign-in has no active challenge.
    ///
    /// # Errors
    /// Returns an error for an active vault/challenge, invalid input or a failed server request.
    pub fn start_registration(
        &self,
        address: &str,
        email: &str,
        name: &str,
        marketing: crate::registration::MarketingConsent,
    ) -> Result<crate::registration::StartResult> {
        self.require_registration_state()?;
        crate::registration::start(address, email, name, marketing)
    }

    /// Loads the selected server's signup gate and regional consent defaults while locked.
    ///
    /// # Errors
    /// Reports an active session/challenge or invalid/unavailable server settings.
    pub fn registration_settings(&self, address: &str) -> Result<crate::registration::Settings> {
        self.require_registration_state()?;
        crate::registration::Settings::fetch(address)
    }

    /// Verifies an emailed personal signup link only against the selected environment.
    ///
    /// # Errors
    /// Rejects active sessions, foreign links, unsupported invitation flows and expired proofs.
    pub fn verify_registration_link(
        &self,
        address: &str,
        link: &str,
    ) -> Result<crate::registration::Registration> {
        self.require_registration_state()?;
        crate::registration::VerificationLink::parse(address, link)?.verify()
    }

    /// Verifies an emailed registration token without opening or changing a local vault.
    ///
    /// # Errors
    /// Returns an error for an active vault/challenge, invalid link or rejected verification.
    pub fn verify_registration_email(
        &self,
        address: &str,
        email: &str,
        token: &str,
    ) -> Result<crate::registration::Registration> {
        self.require_registration_state()?;
        crate::registration::Registration::verify_email(address, email, token)
    }

    /// Finishes remote registration; authentication remains a separate caller-owned step.
    ///
    /// # Errors
    /// Returns state, validation, key generation or identity-service errors.
    pub fn finish_registration(
        &self,
        registration: &crate::registration::Registration,
        password: &str,
        hint: Option<&str>,
    ) -> Result<()> {
        self.require_registration_state()?;
        registration.finish(password, hint)
    }

    fn require_registration_state(&self) -> Result<()> {
        ensure!(
            !self.is_open()
                && self.pending_login.is_none()
                && self.pending_password_change.is_none()
                && self.pending_sso.is_none()
                && self.pending_device.is_none(),
            "Return to sign-in before registering an account"
        );
        Ok(())
    }

    /// Returns only non-secret Signup page state.
    pub fn signup_view(&self) -> Option<crate::signup::View> {
        self.signup.as_ref().map(|flow| flow.view())
    }
    /// Drops Signup proof and pending credentials without changing an account.
    pub fn cancel_signup(&mut self) {
        self.signup = None;
    }
    /// Loads source signup settings for the selected locked environment.
    ///
    /// # Errors
    /// Returns session-state, configuration, or transport errors.
    pub fn open_signup(&mut self, address: &str) -> Result<()> {
        self.require_registration_state()?;
        self.check_account_capacity(None)?;
        self.signup = None;
        self.signup = Some(crate::signup::Flow::load(address)?);
        Ok(())
    }
    /// Opens a parsed personal handoff and verifies its proof on its selected server.
    ///
    /// # Errors
    /// Returns session-state, configuration, verification, expiration or transport errors.
    pub fn open_signup_link(&mut self, link: crate::registration::VerificationLink) -> Result<()> {
        self.open_signup(link.address())?;
        self.signup
            .as_mut()
            .context("Signup is unavailable")?
            .verify_link(link)
    }
    /// Starts registration; a disabled server never receives a start request.
    ///
    /// # Errors
    /// Returns session-state, form, configuration, or registration service errors.
    pub fn signup_start(
        &mut self,
        address: &str,
        email: &str,
        name: &str,
        marketing: crate::registration::MarketingConsent,
    ) -> Result<()> {
        self.require_registration_state()?;
        self.check_account_capacity(None)?;
        if self
            .signup_view()
            .is_none_or(|view| view.address != address)
        {
            self.open_signup(address)?;
        }
        self.signup
            .as_mut()
            .context("Signup is unavailable")?
            .start(email, name, marketing)
    }
    /// Verifies a personal email link against the flow's selected environment.
    ///
    /// # Errors
    /// Returns session-state, link-validation, expiration, or transport errors.
    pub fn signup_verify(&mut self, link: &str) -> Result<()> {
        self.require_registration_state()?;
        self.signup
            .as_mut()
            .context("Start signup first")?
            .verify(link)
    }
    /// Returns from a warning to password entry, or from verification to Start.
    ///
    /// # Errors
    /// Returns an error if Signup is unavailable or the account was already created.
    pub fn signup_back(&mut self) -> Result<()> {
        self.require_registration_state()?;
        self.signup
            .as_mut()
            .context("Signup is unavailable")?
            .back()
    }
    /// Assesses a captured form, then creates/logs in immediately only if no warning is needed.
    ///
    /// # Errors
    /// Returns validation, assessment, cancellation, registration, or sign-in errors.
    pub fn signup_submit(
        &mut self,
        form: crate::signup::PasswordForm,
        control: std::sync::Arc<crate::login_challenge::LoginControl>,
    ) -> Result<()> {
        self.require_registration_state()?;
        let warning = self
            .signup
            .as_mut()
            .context("Signup is unavailable")?
            .prepare(form, &control)?;
        if warning {
            Ok(())
        } else {
            self.signup_confirm(control)
        }
    }
    /// Completes the assessed request once, then starts the existing controlled Login flow.
    ///
    /// # Errors
    /// Returns state, cancellation, registration, or sign-in errors; Created prevents a second finish.
    pub fn signup_confirm(
        &mut self,
        control: std::sync::Arc<crate::login_challenge::LoginControl>,
    ) -> Result<()> {
        self.require_registration_state()?;
        self.check_account_capacity(None)?;
        let credentials = self
            .signup
            .as_mut()
            .context("Signup is unavailable")?
            .finish(&control)?;
        let created = self.signup.take();
        match self.start_login_controlled(
            &credentials.address,
            &credentials.email,
            &credentials.password,
            "",
            control,
        ) {
            Ok(()) => Ok(()),
            Err(error) => {
                self.signup = created;
                Err(error.context(
                    "Account created. Sign in to continue; do not create the account again",
                ))
            }
        }
    }

    /// Opens a personal server account using the existing HTTPS authentication flow.
    pub fn connect(&mut self, address: &str, email: &str, password: &str, otp: &str) -> Result<()> {
        ensure!(!self.is_open(), "End the current session first");
        self.select_saved_account(server::SavedAccount::from_endpoints(
            &server::Endpoints::new(address)?,
            email,
        )?)?;
        self.cancel_signup();
        self.cancel_password_change();
        self.cancel_login();
        let mut session =
            server::Session::login(address, email, password, otp, &server::device_id()?)?;
        session.enable_cache(&self.path)?;
        self.set_opened(OpenVault::Server(Box::new(session)))?;
        self.online_account = None;
        self.remember_opened();
        Ok(())
    }

    /// Starts native sign-in, keeping verification state in memory until completion or cancellation.
    pub fn start_login(
        &mut self,
        address: &str,
        email: &str,
        password: &str,
        otp: &str,
    ) -> Result<()> {
        self.start_login_controlled(address, email, password, otp, std::sync::Arc::default())
    }

    /// Starts sign-in with a cancellation handle owned by the native window.
    pub fn start_login_controlled(
        &mut self,
        address: &str,
        email: &str,
        password: &str,
        otp: &str,
        control: std::sync::Arc<crate::login_challenge::LoginControl>,
    ) -> Result<()> {
        ensure!(!self.is_open(), "End the current session first");
        let endpoints = server::Endpoints::new(address)?;
        self.select_saved_account(server::SavedAccount::from_endpoints(&endpoints, email)?)?;
        self.cancel_signup();
        self.cancel_password_change();
        self.cancel_login();
        let device = server::device_id()?;
        let mut store = crate::remember_device::Store::new(&self.path, &endpoints, email, &device)?;
        let notice=store.load().err().map(|error|format!("Remembered device could not be read; continuing with online verification: {error:#}"));
        let result = crate::login_challenge::PendingLogin::begin_stored(
            endpoints,
            email,
            password,
            otp,
            &device,
            control.clone(),
            store,
        );
        let result = match result {
            Ok(crate::login_challenge::LoginAttempt::Authenticated(session)) => {
                self.finish_login(session, &control)
            }
            Ok(crate::login_challenge::LoginAttempt::Verification(pending)) => {
                self.pending_login = Some(pending);
                self.activate_login()
            }
            Ok(crate::login_challenge::LoginAttempt::PasswordChange(pending)) => {
                self.accept_password_change(pending)
            }
            Err(error) => Err(error),
        };
        if let Some(notice) = notice {
            self.add_preference_notice(&notice);
        }
        result
    }

    fn add_preference_notice(&mut self, notice: &str) {
        let text = self.preference_notice.get_or_insert_with(String::new);
        if !text.is_empty() {
            text.push('\n');
        }
        text.push_str(notice);
    }

    fn accept_password_change(
        &mut self,
        pending: Box<crate::password_change::Pending>,
    ) -> Result<()> {
        ensure!(
            !pending.expired(),
            "Password-change session expired. Sign in again"
        );
        crate::server_cache::require_password_change(
            &self.path,
            pending.endpoints(),
            &pending.account().email,
        )?;
        self.cancel_signup();
        self.pending_password_change = Some(pending);
        Ok(())
    }

    /// Starts the source development SSO handoff without opening or caching a vault.
    ///
    /// # Errors
    /// Rejects active vaults, invalid fields, unavailable callback ports or canceled attempts.
    pub fn start_sso(
        &mut self,
        address: &str,
        email: &str,
        organization: &str,
        control: std::sync::Arc<crate::login_challenge::LoginControl>,
    ) -> Result<()> {
        ensure!(!self.is_open(), "Lock the current vault first");
        let endpoints = server::Endpoints::new(address)?;
        self.select_saved_account(server::SavedAccount::from_endpoints(&endpoints, email)?)?;
        self.cancel_login();
        self.cancel_password_change();
        self.cancel_signup();
        let device = server::device_id()?;
        let mut store = crate::remember_device::Store::new(&self.path, &endpoints, email, &device)?;
        if let Err(error) = store.load() {
            self.add_preference_notice(&format!("Remembered device could not be read; continuing with online verification: {error:#}"));
        }
        let pending =
            crate::sso::Pending::start(address, email, organization, &device, control, store)?;
        self.pending_sso = Some(Box::new(pending));
        Ok(())
    }
    /// Signs in with an account passkey. A passkey that holds the vault key also opens the vault;
    /// otherwise the account waits locked for its usual unlock method.
    ///
    /// # Errors
    /// Reports cancellation, servers without passkey sign-in and rejected passkeys.
    pub fn login_with_passkey(
        &mut self,
        address: &str,
        control: std::sync::Arc<crate::login_challenge::LoginControl>,
        commit: &crate::vault_transfer::TransferControl,
    ) -> Result<()> {
        ensure!(!self.is_open(), "Lock the current vault first");
        self.cancel_login();
        self.cancel_password_change();
        self.cancel_signup();
        let device = server::device_id()?;
        let pending = crate::sso::Pending::sign_in_with_passkey(address, &device, control)?;
        self.select_saved_account(pending.account()?)?;
        self.pending_sso = Some(Box::new(pending));
        self.checkpoint_sso()?;
        let mut pending = self.pending_sso.take().context("No login is pending")?;
        match pending.unlock_with_passkey(&self.path, commit) {
            Ok(None) => {
                self.pending_sso = Some(pending);
                self.open_trusted_sso(commit)
            }
            result => self.accept_sso_unlock(pending, result),
        }
    }
    /// Returns SSO browser, verification or authenticated-but-locked state.
    pub fn sso_view(&self) -> Option<crate::sso::View> {
        self.pending_sso
            .as_ref()
            .filter(|pending| !pending.expired())
            .map(|pending| pending.view())
    }
    /// Closes the localhost listener and drops all in-memory SSO credentials.
    pub fn cancel_sso(&mut self) {
        if let Some(pending) = self.pending_sso.take() {
            self.online_account = None;
            pending.control().cancel();
            if let Err(error) = pending.forget_checkpoint(&self.path) {
                eprintln!("Cannot forget authenticated SSO account: {error:#}");
                self.add_preference_notice(&format!(
                    "Cannot forget authenticated SSO account: {error:#}"
                ));
            }
        }
    }
    /// Lists locked authenticated identities alongside existing offline caches.
    ///
    /// # Errors
    /// Returns directory/metadata errors without opening a vault or unsealing credentials.
    pub fn known_accounts(base: &Path) -> Result<server::SavedAccounts> {
        let mut catalog = Self::account_catalog(base)?;
        if let Err(error) = crate::account_order::sort(base, &mut catalog.accounts) {
            catalog
                .errors
                .push(format!("Cannot restore account activity order: {error:#}"));
        }
        Ok(catalog)
    }
    fn account_catalog(base: &Path) -> Result<server::SavedAccounts> {
        let mut catalog = server::saved_accounts(base)?;
        if let Err(error) = crate::authenticated_account::merge_catalog(base, &mut catalog) {
            catalog
                .errors
                .push(format!("Cannot discover authenticated accounts: {error:#}"));
        }
        #[cfg(target_os = "windows")]
        if base.with_extension("account-contexts").try_exists()? {
            match server::device_id()
                .and_then(|device| crate::shared_unlock_account::accounts(base, &device))
            {
                Ok((accounts, errors)) => {
                    catalog.errors.extend(errors);
                    for context in accounts {
                        if !catalog.accounts.contains(context.account()) {
                            catalog.accounts.push(context.account().clone());
                        }
                    }
                }
                Err(error) => catalog
                    .errors
                    .push(format!("Cannot discover protected accounts: {error:#}")),
            }
        }
        Ok(catalog)
    }
    /// Revalidates a persisted SSO identity and restores only its locked route.
    ///
    /// # Errors
    /// Rejects invalid bindings, expired/tampered grants, changed profiles or cancellation.
    pub fn resume_sso(
        &mut self,
        address: &str,
        email: &str,
        control: std::sync::Arc<crate::login_challenge::LoginControl>,
    ) -> Result<()> {
        self.resume_sso_controlled(
            address,
            email,
            control,
            &crate::vault_transfer::TransferControl::default(),
        )
    }
    /// Restores SSO with a caller-owned device-trust commit guard.
    /// # Errors
    /// Returns the same profile/storage/proof errors as `resume_sso`.
    pub fn resume_sso_controlled(
        &mut self,
        address: &str,
        email: &str,
        control: std::sync::Arc<crate::login_challenge::LoginControl>,
        commit: &crate::vault_transfer::TransferControl,
    ) -> Result<()> {
        ensure!(!self.is_open(), "Lock the current vault first");
        let account =
            server::SavedAccount::from_endpoints(&server::Endpoints::new(address)?, email)?;
        self.select_saved_account(account.clone())?;
        self.cancel_login();
        self.cancel_password_change();
        self.cancel_signup();
        if !crate::authenticated_account::exists(&self.path, &account)? {
            if self.online_account.as_ref() == Some(&account) {
                self.online_account = None;
                anyhow::bail!("Sign in again to reconnect this account");
            }
            return Ok(());
        }
        let result = crate::sso::Pending::resume(
            &self.path,
            address,
            email,
            &server::device_id()?,
            control.clone(),
        );
        if result
            .as_ref()
            .err()
            .is_some_and(|error| error.is::<crate::sso::SessionExpired>())
        {
            self.expire_sso_account(account.clone())?;
        }
        if control.check().is_err() {
            self.online_account = None;
            crate::authenticated_account::forget(&self.path, &account)?;
        }
        let pending = result?;
        self.pending_sso = pending.map(Box::new);
        self.open_trusted_sso(commit)
    }
    fn expire_sso_account(&mut self, account: server::SavedAccount) -> Result<()> {
        crate::shared_unlock_state::forget(&self.path, &account)?;
        crate::server_cache::forget_account(
            &self.path,
            &server::Endpoints::new(&account.address)?,
            &account.email,
        )
        .context("SSO session expired, but its saved vault could not be removed")?;
        crate::authenticated_account::forget(&self.path, &account)?;
        self.remember_signed_out(account);
        Ok(())
    }
    fn checkpoint_sso(&mut self) -> Result<()> {
        if let Some(pending) = &mut self.pending_sso
            && let Some(account) = pending
                .checkpoint(&self.path)
                .context("Authenticated, but cannot remember this locked SSO account")?
        {
            self.store_active(Some(crate::account_state::ActiveAccount::Saved(account)));
        }
        Ok(())
    }
    /// Polls only this attempt's localhost callback; token and profile IO run in the caller's worker.
    ///
    /// # Errors
    /// Rejects invalid callbacks or server responses; terminal errors close the callback listener.
    pub fn poll_sso(&mut self) -> Result<()> {
        self.poll_sso_controlled(&crate::vault_transfer::TransferControl::default())
    }
    fn poll_sso_controlled(
        &mut self,
        commit: &crate::vault_transfer::TransferControl,
    ) -> Result<()> {
        let mut pending = self.pending_sso.take().context("No SSO login is pending")?;
        let result = pending.poll();
        if pending.can_continue() {
            self.pending_sso = Some(pending);
        }
        result?;
        self.checkpoint_sso()?;
        self.open_trusted_sso(commit)
    }
    /// Waits in a background worker until this browser attempt transitions or is canceled.
    ///
    /// # Errors
    /// Returns callback, token, profile, cancellation or expiry errors without opening a vault.
    pub fn wait_sso(&mut self) -> Result<()> {
        self.wait_sso_controlled(&crate::vault_transfer::TransferControl::default())
    }
    /// Waits for SSO while exposing any automatic admin-approval trust commit to the caller.
    /// # Errors
    /// Returns callback/token/profile/proof errors and respects cancellation.
    pub fn wait_sso_controlled(
        &mut self,
        commit: &crate::vault_transfer::TransferControl,
    ) -> Result<()> {
        ensure!(self.pending_sso.is_some(), "No SSO login is pending");
        if self
            .pending_sso
            .as_ref()
            .is_some_and(|pending| pending.expired())
        {
            self.cancel_sso();
            anyhow::bail!("SSO session expired. Sign in again");
        }
        while self
            .sso_view()
            .is_some_and(|view| view.step == crate::sso::Step::Browser)
        {
            self.poll_sso_controlled(commit)?;
            if self
                .sso_view()
                .is_some_and(|view| view.step == crate::sso::Step::Browser)
            {
                std::thread::sleep(std::time::Duration::from_millis(20));
            }
        }
        Ok(())
    }
    /// Completes a supported SSO OTP without extending the original verification deadline.
    ///
    /// # Errors
    /// Returns missing, expired, invalid-code, transport or server challenge errors.
    pub fn complete_sso(
        &mut self,
        code: &str,
        remember: crate::login_challenge::RememberChoice,
    ) -> Result<()> {
        self.complete_sso_controlled(
            code,
            remember,
            &crate::vault_transfer::TransferControl::default(),
        )
    }
    /// Completes OTP with a caller-owned guard for automatic admin-approval device trust.
    /// # Errors
    /// Returns verification, account validation, protected storage and trust failures.
    pub fn complete_sso_controlled(
        &mut self,
        code: &str,
        remember: crate::login_challenge::RememberChoice,
        commit: &crate::vault_transfer::TransferControl,
    ) -> Result<()> {
        self.pending_sso
            .as_mut()
            .context("No SSO verification is pending")?
            .complete(code, remember)?;
        self.checkpoint_sso()?;
        self.open_trusted_sso(commit)
    }
    /// Selects a server-advertised SSO verification method and sends Email once when needed.
    ///
    /// # Errors
    /// Rejects unavailable methods and email request failures.
    pub fn select_sso_method(&mut self, method: crate::login_challenge::LoginStep) -> Result<()> {
        self.pending_sso
            .as_mut()
            .context("No SSO verification is pending")?
            .select(method)
    }
    /// Resends the SSO email code using its server-provided session proof.
    ///
    /// # Errors
    /// Rejects non-email states, missing proof, expired grants and server errors.
    pub fn resend_sso(&mut self) -> Result<()> {
        self.pending_sso
            .as_mut()
            .context("No SSO verification is pending")?
            .resend()
    }
    /// Chooses the source TDE password alternative without unlocking or extending the grant.
    ///
    /// # Errors
    /// Rejects invalid grants/routes and reports sharing-state writes before leaving approval.
    pub fn use_sso_master_password(&mut self) -> Result<()> {
        self.pending_sso
            .as_mut()
            .context("Authenticate with SSO first")?
            .use_master_password(&self.path)
    }
    /// Verifies master-password decryption after SSO, then uses normal Session/Sync/cache commit.
    ///
    /// # Errors
    /// Returns password, unsupported unlock method, key/Sync/cache or cancellation failures.
    pub fn unlock_sso(&mut self, password: &str) -> Result<()> {
        self.unlock_sso_controlled(password, &crate::vault_transfer::TransferControl::default())
    }
    /// Unlocks SSO with a separate commit gate for the chosen device-trust update.
    ///
    /// # Errors
    /// Returns password, trust, server, storage or cancellation failures without exposing a partial session.
    pub fn unlock_sso_controlled(
        &mut self,
        password: &str,
        commit: &crate::vault_transfer::TransferControl,
    ) -> Result<()> {
        ensure!(!self.is_open(), "Lock the current vault first");
        let mut pending = self
            .pending_sso
            .take()
            .context("Authenticate with SSO first")?;
        let result = pending.unlock(password, &self.path, commit).map(Some);
        self.accept_sso_unlock(pending, result)
    }
    fn accept_sso_unlock(
        &mut self,
        mut pending: Box<crate::sso::Pending>,
        result: Result<Option<crate::login_challenge::LoginGrant>>,
    ) -> Result<()> {
        let result = result.and_then(|grant| match grant {
            Some(crate::login_challenge::LoginGrant::Vault(session)) => pending
                .stage_initial_password(session, &self.path)
                .and_then(|session| match session {
                    Some(session) => pending.stage_connector_migration(session),
                    None => Ok(None),
                })
                .map(|session| session.map(crate::login_challenge::LoginGrant::Vault)),
            other => Ok(other),
        });
        let control = pending.control();
        if control.check().is_err() {
            self.online_account = None;
        }
        let notice = pending.view().device_notice;
        let result = match result {
            Ok(None) => {
                self.pending_sso = Some(pending);
                return Ok(());
            }
            Ok(Some(crate::login_challenge::LoginGrant::Vault(session))) => {
                if pending.retains_online_unlock() {
                    self.finish_authenticated_login(session, &control, Some(&mut pending))
                } else {
                    self.finish_login(session, &control)
                }
            }
            Ok(Some(crate::login_challenge::LoginGrant::PasswordChange(change))) => {
                self.accept_password_change(change)
            }
            Err(error) => Err(error),
        };
        if result
            .as_ref()
            .err()
            .is_some_and(|error| error.is::<crate::sso::SessionExpired>())
        {
            self.expire_sso_account(pending.account()?)?;
        } else if result.is_err() && !control.is_committed() && pending.can_continue() {
            self.pending_sso = Some(pending);
        }
        if result.is_ok()
            && self.is_open()
            && let Some(notice) = notice
        {
            self.add_preference_notice(&notice);
        }
        result
    }

    /// Opens or dismisses the source organization-leave warning without making a request.
    ///
    /// # Errors
    /// Rejects missing/expired migration state or a departure already awaiting Sync.
    pub fn set_sso_migration_leave(&mut self, show: bool) -> Result<()> {
        self.pending_sso
            .as_mut()
            .context("No SSO migration is pending")?
            .set_migration_leave(show)
    }

    /// Migrates existing account keys only after explicit native domain confirmation.
    ///
    /// # Errors
    /// Rejects changed account/organization/domain, cancellation, server or checkpoint failures.
    pub fn migrate_sso_key_connector(
        &mut self,
        commit: &crate::vault_transfer::TransferControl,
    ) -> Result<()> {
        let mut pending = self
            .pending_sso
            .take()
            .context("No SSO migration is pending")?;
        let result = pending.migrate_connector(&self.path, commit).map(Some);
        self.accept_sso_unlock(pending, result)
    }

    /// Leaves the displayed organization after its separate Leave now confirmation.
    ///
    /// # Errors
    /// Rejects missing confirmation, changed membership, cancellation and leave/Sync errors.
    pub fn leave_sso_key_connector_organization(
        &mut self,
        commit: &crate::vault_transfer::TransferControl,
    ) -> Result<()> {
        let mut pending = self
            .pending_sso
            .take()
            .context("No SSO migration is pending")?;
        let result = pending.leave_connector_organization(commit).map(Some);
        self.accept_sso_unlock(pending, result)
    }

    fn open_trusted_sso(&mut self, commit: &crate::vault_transfer::TransferControl) -> Result<()> {
        let Some(mut pending) = self.pending_sso.take() else {
            return Ok(());
        };
        let result = pending
            .prepare_initial_password(&self.path)
            .and_then(|()| {
                if pending.prepare_tde_registration(&self.path)? {
                    Ok(None)
                } else {
                    pending.try_key_connector(&self.path, commit)
                }
            })
            .and_then(|result| {
                if result.is_some() || pending.view().tde_registration.is_some() {
                    Ok(result)
                } else {
                    pending
                        .try_admin_approval(&self.path, commit)
                        .and_then(|result| {
                            if result.is_some() {
                                Ok(result)
                            } else {
                                pending.try_trusted_device(&self.path, commit)
                            }
                        })
                }
            });
        self.accept_sso_unlock(pending, result)
    }
    /// Loads or retries the organization for a new TDE account.
    /// # Errors
    /// Rejects existing keys, changed identity, expired grants and unavailable organization data.
    pub fn load_sso_tde_registration(&mut self) -> Result<()> {
        ensure!(
            self.pending_sso
                .as_mut()
                .context("Authenticate with SSO first")?
                .prepare_tde_registration(&self.path)?,
            "TDE setup is unavailable"
        );
        Ok(())
    }
    /// Creates new TDE account keys only after explicit Continue.
    /// # Errors
    /// Retains restricted setup on identity, server, partial-write or protected-storage failure.
    pub fn register_sso_tde(
        &mut self,
        commit: &crate::vault_transfer::TransferControl,
    ) -> Result<()> {
        ensure!(!self.is_open(), "Lock the current vault first");
        let mut pending = self
            .pending_sso
            .take()
            .context("Authenticate with SSO first")?;
        let result = pending.register_tde(&self.path, commit).map(Some);
        self.accept_sso_unlock(pending, result)
    }
    /// Loads or retries the restricted initial-password requirements after SSO.
    /// # Errors
    /// Rejects account, organization, policy, expiry and protected-grant failures.
    pub fn load_sso_initial_password(&mut self) -> Result<()> {
        self.pending_sso
            .as_mut()
            .context("Authenticate with SSO first")?
            .prepare_initial_password(&self.path)
    }
    /// Assesses an initial password and submits only when no risk confirmation is needed.
    /// # Errors
    /// Returns source form, policy, identity, cancellation and server errors without opening a vault.
    pub fn submit_sso_initial_password(
        &mut self,
        form: crate::signup::PasswordForm,
        commit: &crate::vault_transfer::TransferControl,
    ) -> Result<()> {
        ensure!(!self.is_open(), "Lock the current vault first");
        let mut pending = self
            .pending_sso
            .take()
            .context("Authenticate with SSO first")?;
        let result = pending
            .prepare_initial_form(&self.path, form, commit)
            .and_then(|warning| {
                if warning {
                    Ok(None)
                } else {
                    pending.finish_initial_password(&self.path, commit)
                }
            });
        let logout = pending.initial_logout_required() && result.is_ok();
        self.accept_sso_unlock(pending, result)?;
        if logout {
            self.logout_sso_setup()?;
        }
        Ok(())
    }
    /// Confirms the captured password after the source weak/breach warning.
    /// # Errors
    /// Rejects missing review, changed identity/keys/policy, cancellation and partial server failure.
    pub fn confirm_sso_initial_password(
        &mut self,
        commit: &crate::vault_transfer::TransferControl,
    ) -> Result<()> {
        let mut pending = self
            .pending_sso
            .take()
            .context("Authenticate with SSO first")?;
        let result = pending.finish_initial_password(&self.path, commit);
        let logout = pending.initial_logout_required() && result.is_ok();
        self.accept_sso_unlock(pending, result)?;
        if logout {
            self.logout_sso_setup()?;
        }
        Ok(())
    }
    /// Discards captured form secrets and returns to the initial-password form.
    /// # Errors
    /// Rejects missing setup or an already accepted password.
    pub fn edit_sso_initial_password(&mut self) -> Result<()> {
        self.pending_sso
            .as_mut()
            .context("No initial-password form is active")?
            .edit_initial_password()
    }
    /// Signs out a restricted setup account, including after successful TDE offboarding.
    /// # Errors
    /// Retains the restricted route on account-scoped cache/checkpoint cleanup failure.
    pub fn logout_sso_setup(&mut self) -> Result<()> {
        let pending = self
            .pending_sso
            .as_ref()
            .context("No initial-password account is active")?;
        ensure!(
            pending.initial_password_view().is_some() || pending.view().tde_registration.is_some(),
            "No initial-password account is active"
        );
        let account = pending.account()?;
        crate::shared_unlock_state::forget(&self.path, &account)?;
        crate::server_cache::forget_account(
            &self.path,
            &server::Endpoints::new(&account.address)?,
            &account.email,
        )?;
        crate::authenticated_account::forget(&self.path, &account)?;
        self.cancel_sso();
        self.remember_signed_out(account);
        Ok(())
    }
    /// Retries an enrolled account's Key Connector retrieval with the authenticated SSO grant.
    /// # Errors
    /// Reports missing enrollment, network/identity/proof errors and protected checkpoint failure.
    pub fn unlock_sso_key_connector(
        &mut self,
        commit: &crate::vault_transfer::TransferControl,
    ) -> Result<()> {
        ensure!(!self.is_open(), "Lock the current vault first");
        let mut pending = self
            .pending_sso
            .take()
            .context("Authenticate with SSO first")?;
        let result = pending.unlock_key_connector(&self.path, commit).map(Some);
        self.accept_sso_unlock(pending, result)
    }
    /// Enrolls a new SSO account after the native domain confirmation was accepted.
    /// # Errors
    /// Rejects changed accounts/domains, existing encryption keys, cancellation or server failures.
    pub fn confirm_sso_key_connector(
        &mut self,
        commit: &crate::vault_transfer::TransferControl,
    ) -> Result<()> {
        ensure!(!self.is_open(), "Lock the current vault first");
        let mut pending = self
            .pending_sso
            .take()
            .context("Authenticate with SSO first")?;
        let result = pending.enroll_key_connector(&self.path, commit).map(Some);
        self.accept_sso_unlock(pending, result)
    }
    /// Persists the source Remember this device choice for this authenticated account.
    ///
    /// # Errors
    /// Rejects non-approval routes and reports protected preference-storage failures.
    pub fn set_sso_device_trust(&mut self, choice: crate::sso::DeviceTrustChoice) -> Result<()> {
        self.pending_sso
            .as_mut()
            .context("Authenticate with SSO first")?
            .set_device_trust_choice(choice, &self.path)
    }
    /// Creates the source type-0 request for an already authenticated SSO account.
    ///
    /// # Errors
    /// Rejects missing capabilities, stale profiles, expired credentials and server failures.
    pub fn start_sso_device_approval(&mut self) -> Result<()> {
        let mut pending = self
            .pending_sso
            .take()
            .context("Authenticate with SSO first")?;
        let result = pending.start_device_approval(&self.path).map(|()| None);
        self.accept_sso_unlock(pending, result)
    }
    /// Creates or restores a long-lived source type-2 request using the authenticated SSO account.
    ///
    /// # Errors
    /// Reports missing capabilities, protected storage, revoked credentials and invalid approval proofs.
    pub fn start_sso_admin_approval(
        &mut self,
        commit: &crate::vault_transfer::TransferControl,
    ) -> Result<()> {
        let mut pending = self
            .pending_sso
            .take()
            .context("Authenticate with SSO first")?;
        let result = pending.start_admin_approval(&self.path, commit);
        self.accept_sso_unlock(pending, result)
    }
    /// Drops request secrets and returns to the authenticated decryption-options screen.
    ///
    /// # Errors
    /// Rejects non-approval routes and canceled attempts.
    pub fn back_sso_device_approval(&mut self) -> Result<()> {
        self.pending_sso
            .as_mut()
            .context("Authenticate with SSO first")?
            .back_from_device_approval()
    }
    /// Drains only the bounded notification mailbox; performs no network IO.
    pub fn sso_device_approval_ready(&mut self) -> bool {
        self.pending_sso
            .as_mut()
            .is_some_and(|pending| pending.device_approval_ready())
    }
    /// Re-fetches matching approval with the SSO bearer and opens the original vault key.
    ///
    /// # Errors
    /// Rejects foreign/expired requests, revoked grants, invalid keys, trust and Sync failures.
    pub fn poll_sso_device_approval(
        &mut self,
        commit: &crate::vault_transfer::TransferControl,
    ) -> Result<()> {
        let mut pending = self
            .pending_sso
            .take()
            .context("Authenticate with SSO first")?;
        let result = pending.poll_device_approval(&self.path, commit);
        self.accept_sso_unlock(pending, result)
    }
    /// Replaces the request's key/code/phrase after twelve seconds.
    ///
    /// # Errors
    /// Rejects premature resends, already-approved requests, stale credentials and server failures.
    pub fn resend_sso_device_approval(&mut self) -> Result<()> {
        let mut pending = self
            .pending_sso
            .take()
            .context("Authenticate with SSO first")?;
        let result = pending.resend_device_approval(&self.path).map(|()| None);
        self.accept_sso_unlock(pending, result)
    }

    /// Returns non-secret state for the restricted password-change route.
    pub fn password_change_view(&self) -> Option<crate::password_change::View> {
        self.pending_password_change
            .as_ref()
            .filter(|pending| !pending.expired())
            .map(|pending| pending.view())
    }

    /// Drops the restricted in-memory grant while retaining the saved-vault barrier.
    pub fn cancel_password_change(&mut self) {
        self.pending_password_change = None;
    }

    /// Assesses the source form and updates immediately only when no warning is needed.
    ///
    /// # Errors
    /// Returns validation, assessment, cancellation, update or sign-out cleanup errors.
    pub fn password_change_submit(
        &mut self,
        form: crate::password_change::Form,
        control: std::sync::Arc<crate::vault_transfer::TransferControl>,
    ) -> Result<()> {
        ensure!(!self.is_open(), "Lock the current vault first");
        let warning = self
            .pending_password_change
            .as_mut()
            .context("Sign in to update your master password")?
            .prepare(form, &control)?;
        if warning {
            Ok(())
        } else {
            self.password_change_confirm(control)
        }
    }

    /// Returns from a warning to the unchanged password form, dropping captured secrets.
    ///
    /// # Errors
    /// Returns an error if the grant is missing or its password was already updated.
    pub fn password_change_back(&mut self) -> Result<()> {
        self.pending_password_change
            .as_mut()
            .context("Password-change session is unavailable")?
            .back()
    }

    /// Updates the existing account key wrapping once, then signs out locally.
    ///
    /// # Errors
    /// Returns current-password, policy, transport or cleanup errors; cleanup retry never resends HTTP.
    pub fn password_change_confirm(
        &mut self,
        control: std::sync::Arc<crate::vault_transfer::TransferControl>,
    ) -> Result<()> {
        ensure!(!self.is_open(), "Lock the current vault first");
        self.pending_password_change
            .as_mut()
            .context("Password-change session is unavailable")?
            .finish(&control)?;
        self.logout_password_change().context("Password updated. Finish signing out before continuing; do not submit the password again")
    }

    /// Signs out the restricted account and removes its old cache and update barrier.
    ///
    /// # Errors
    /// Returns missing-grant or account-scoped cache cleanup errors and retains state for retry.
    pub fn logout_password_change(&mut self) -> Result<()> {
        let pending = self
            .pending_password_change
            .as_ref()
            .context("No password-change account is active")?;
        crate::server_cache::forget_account(
            &self.path,
            pending.endpoints(),
            &pending.account().email,
        )?;
        let account = pending.account().clone();
        crate::shared_unlock_state::forget(&self.path, &account)?;
        crate::authenticated_account::forget(&self.path, &account)?;
        self.pending_password_change = None;
        match crate::account_state::load(&self.path) {
            Ok(Some(crate::account_state::ActiveAccount::Saved(active))) if active == account => {
                self.store_active(None)
            }
            Err(error) => self.add_preference_notice(&format!(
                "Account signed out, but startup preferences could not be read: {error:#}"
            )),
            _ => {}
        }
        Ok(())
    }

    fn finish_login(
        &mut self,
        session: Box<server::Session>,
        control: &crate::login_challenge::LoginControl,
    ) -> Result<()> {
        self.finish_authenticated_login(session, control, None)
    }
    fn finish_authenticated_login(
        &mut self,
        mut session: Box<server::Session>,
        control: &crate::login_challenge::LoginControl,
        authenticated: Option<&mut crate::sso::Pending>,
    ) -> Result<()> {
        self.check_inactive_account(&crate::account_state::ActiveAccount::Saved(
            session.saved_account()?,
        ))?;
        let retained = authenticated.is_some();
        if let Some(pending) = authenticated {
            pending.checkpoint(&self.path)?;
        }
        control.begin_commit()?;
        let offline = session.has_offline_cache();
        session.enable_cache(&self.path)?;
        let account = session.saved_account()?;
        let checkpoint_notice = if retained {
            None
        } else {
            crate::authenticated_account::forget(&self.path, &account)
                .err()
                .map(|error| {
                    format!("Vault opened, but authenticated-account cleanup failed: {error:#}")
                })
        };
        let notice = if offline || retained {
            session.save_remembered_device().err().map(|error| {
                format!("Vault opened, but this device could not be remembered: {error:#}")
            })
        } else {
            Some("This login is online-only. Sign in again after locking; offline unlock and remembered verification are unavailable.".into())
        };
        self.set_opened(OpenVault::Server(session))?;
        self.online_account = retained.then_some(account);
        self.remember_opened();
        if let Some(notice) = notice {
            self.add_preference_notice(&notice);
        }
        if let Some(notice) = checkpoint_notice {
            self.add_preference_notice(&notice);
        }
        if retained {
            self.add_preference_notice("Key Connector unlock requires network access. This authenticated account can reconnect after Lock; no offline master-password cache was created.");
        }
        Ok(())
    }

    /// Starts a new memory-only standard device approval request.
    ///
    /// # Errors
    /// Rejects unknown devices, active vaults, invalid approval data or server failures.
    pub fn start_device_login(
        &mut self,
        address: &str,
        email: &str,
        control: std::sync::Arc<crate::login_challenge::LoginControl>,
    ) -> Result<()> {
        ensure!(!self.is_open(), "Lock the current vault first");
        let endpoints = server::Endpoints::new(address)?;
        self.select_saved_account(server::SavedAccount::from_endpoints(&endpoints, email)?)?;
        self.cancel_login();
        self.cancel_signup();
        self.cancel_password_change();
        let device = server::device_id()?;
        let mut store = crate::remember_device::Store::new(&self.path, &endpoints, email, &device)?;
        if let Err(error) = store.load() {
            self.add_preference_notice(&format!("Remembered device could not be read; continuing with online verification: {error:#}"));
        }
        self.pending_device = Some(Box::new(crate::device_login::Pending::begin(
            endpoints, email, &device, control, store,
        )?));
        Ok(())
    }
    /// Returns public waiting metadata without private keys or access codes.
    pub fn device_login_view(&self) -> Option<crate::device_login::View> {
        self.pending_device
            .as_ref()
            .and_then(|pending| pending.view())
    }
    /// Checks the bounded push mailbox; no HTTP request runs on the native render thread.
    pub fn device_login_ready(&mut self) -> bool {
        self.pending_device
            .as_mut()
            .is_some_and(|pending| pending.ready())
    }
    /// Fetches the matching approval after a push, then authenticates and opens the existing vault.
    ///
    /// # Errors
    /// Rejects stale/foreign keys, invalid identity, token errors, expiry and cancellation.
    pub fn poll_device_login(&mut self) -> Result<()> {
        let mut pending = self
            .pending_device
            .take()
            .context("No device login is pending")?;
        let result = pending.check_approval();
        self.accept_device_result(pending, result)
    }
    /// Retires the previous request and creates a fresh key, phrase and access code after twelve seconds.
    ///
    /// # Errors
    /// Rejects early resends, expired requests and server failures.
    pub fn resend_device_notification(&mut self) -> Result<()> {
        self.pending_device
            .as_mut()
            .context("No device login is pending")?
            .resend_notification()
    }
    fn accept_device_result(
        &mut self,
        mut pending: Box<crate::device_login::Pending>,
        result: Result<Option<crate::login_challenge::LoginGrant>>,
    ) -> Result<()> {
        match result {
            Ok(Some(crate::login_challenge::LoginGrant::Vault(session))) => {
                self.finish_login(session, &pending.control())
            }
            Ok(Some(crate::login_challenge::LoginGrant::PasswordChange(change))) => {
                self.accept_password_change(change)
            }
            Ok(None) => {
                let result = pending.activate();
                self.pending_device = Some(pending);
                result
            }
            Err(error) => {
                if crate::login_challenge::retryable(&error) && !pending.expired() {
                    self.pending_device = Some(pending);
                }
                Err(error)
            }
        }
    }

    /// Returns the pending public route, never an authentication grant.
    pub fn login_step(&self) -> Option<crate::login_challenge::LoginStep> {
        if let Some(pending) = &self.pending_device {
            return (!pending.expired()).then(|| pending.step()).flatten();
        }
        self.pending_login
            .as_ref()
            .filter(|pending| !pending.expired())
            .map(|pending| pending.step())
    }

    /// Lists available native two-step methods for the current pending attempt.
    pub fn login_methods(&self) -> &[crate::login_challenge::LoginStep] {
        if let Some(pending) = &self.pending_device {
            return if pending.expired() {
                &[]
            } else {
                pending.methods()
            };
        }
        self.pending_login
            .as_ref()
            .filter(|pending| !pending.expired())
            .map_or(&[], |pending| pending.methods())
    }

    /// Returns the optional server-provided masked email destination.
    pub fn login_email_hint(&self) -> Option<&str> {
        if let Some(pending) = &self.pending_device {
            return (!pending.expired()).then(|| pending.email_hint()).flatten();
        }
        self.pending_login
            .as_ref()
            .filter(|pending| !pending.expired())
            .and_then(|pending| pending.email_hint())
    }

    fn activate_login(&mut self) -> Result<()> {
        let result = self
            .pending_login
            .as_mut()
            .context("Login session expired. Sign in again")?
            .activate();
        self.expire_login();
        result
    }

    /// Switches to an advertised method, clears its previous code and sends email when needed.
    pub fn select_login_method(&mut self, method: crate::login_challenge::LoginStep) -> Result<()> {
        if let Some(pending) = &mut self.pending_device {
            return pending.select(method);
        }
        let result = self
            .pending_login
            .as_mut()
            .context("Login session expired. Sign in again")?
            .select_method(method);
        self.expire_login();
        result
    }

    /// Returns the original monotonic verification deadline for the native timer.
    pub fn login_deadline(&self) -> Option<std::time::Instant> {
        if let Some(pending) = &self.pending_device {
            return Some(pending.deadline());
        }
        self.pending_login
            .as_ref()
            .map(|pending| pending.deadline())
    }

    /// Completes one verification step; server rejections allow retry within the original deadline.
    pub fn complete_login(&mut self, code: &str) -> Result<()> {
        self.complete_login_with(code, crate::login_challenge::RememberChoice::No)
    }

    /// Completes verification with an explicit, server-controlled remembered-device choice.
    pub fn complete_login_with(
        &mut self,
        code: &str,
        remember: crate::login_challenge::RememberChoice,
    ) -> Result<()> {
        if let Some(mut pending) = self.pending_device.take() {
            let result = pending.complete(code, remember);
            return self.accept_device_result(pending, result);
        }
        let mut pending = self
            .pending_login
            .take()
            .context("Login session expired. Sign in again")?;
        let control = pending.control();
        match pending.complete(code, remember) {
            Ok(Some(crate::login_challenge::LoginGrant::Vault(session))) => {
                self.finish_login(session, &control)
            }
            Ok(Some(crate::login_challenge::LoginGrant::PasswordChange(pending))) => {
                self.accept_password_change(pending)
            }
            Ok(None) => {
                self.pending_login = Some(pending);
                self.activate_login()
            }
            Err(error) => {
                if crate::login_challenge::retryable(&error) && !pending.expired() {
                    self.pending_login = Some(pending);
                }
                Err(error)
            }
        }
    }

    /// Requests an email verification code without extending or persisting the login attempt.
    pub fn resend_login_code(&mut self) -> Result<()> {
        if let Some(pending) = &mut self.pending_device {
            return pending.resend_code();
        }
        let result = self
            .pending_login
            .as_mut()
            .context("Login session expired. Sign in again")?
            .resend();
        self.expire_login();
        result
    }

    /// Drops all pending derived credentials when a login is abandoned.
    pub fn cancel_login(&mut self) {
        self.cancel_sso();
        if let Some(pending) = self.pending_device.take() {
            pending.control().cancel();
        }
        if let Some(pending) = self.pending_login.take() {
            pending.control().cancel();
        }
    }

    /// Clears an expired login continuation; returns whether it removed one.
    pub fn expire_login(&mut self) -> bool {
        let expired = self
            .pending_device
            .as_ref()
            .is_some_and(|pending| pending.expired())
            || self
                .pending_login
                .as_ref()
                .is_some_and(|pending| pending.expired())
            || self
                .pending_password_change
                .as_ref()
                .is_some_and(|pending| pending.expired())
            || self
                .pending_sso
                .as_ref()
                .is_some_and(|pending| pending.expired());
        if expired {
            self.cancel_login();
            self.cancel_password_change();
        }
        expired
    }

    /// Unlocks this account's encrypted cache locally; it never bypasses online challenges.
    pub fn unlock_saved(&mut self, address: &str, email: &str, password: &str) -> Result<()> {
        self.open_saved(address, email, |base| {
            server::Session::unlock_saved(base, address, email, password)
        })
    }

    /// The single route from a locked app to a saved vault, whatever proves the user.
    pub(crate) fn open_saved(
        &mut self,
        address: &str,
        email: &str,
        open: impl FnOnce(&Path) -> Result<server::Session>,
    ) -> Result<()> {
        ensure!(!self.is_open(), "Lock the current vault first");
        self.select_saved_account(server::SavedAccount::from_endpoints(
            &server::Endpoints::new(address)?,
            email,
        )?)?;
        self.cancel_signup();
        self.cancel_password_change();
        self.cancel_login();
        let session = open(&self.path)?;
        self.set_opened(OpenVault::Server(Box::new(session)))?;
        self.online_account = None;
        self.remember_opened();
        Ok(())
    }

    pub(crate) fn server_session(&self) -> Result<&server::Session> {
        match &self.opened {
            Some(OpenVault::Server(session)) => Ok(session),
            _ => anyhow::bail!("Unlock a server account first"),
        }
    }

    /// The open session, if PIN or Windows Hello has a saved vault to reopen.
    pub(crate) fn quick_unlock_session(&self) -> Result<&server::Session> {
        let session = self.server_session()?;
        ensure!(
            session.has_offline_cache(),
            "This account has no offline vault, so it cannot use PIN or Windows Hello unlock"
        );
        Ok(session)
    }

    /// Forgets the active server account's disk cache and drops its in-memory secrets.
    pub fn sign_out(&mut self) -> Result<()> {
        let Some(OpenVault::Server(session)) = &self.opened else {
            anyhow::bail!("No server account is open")
        };
        let previous = session.saved_account()?;
        let result = (|| -> Result<()> {
            #[cfg(target_os = "windows")]
            if let Some(control) = &self.sharing {
                control.forget_account(&previous)?;
            }
            crate::shared_unlock_state::forget(&self.path, &previous)?;
            crate::authenticated_account::forget(&self.path, &previous)?;
            session.forget_cache()
        })();
        self.lock();
        result?;
        self.remember_signed_out(previous);
        Ok(())
    }

    fn remove_account_preferences(&mut self, previous: &server::SavedAccount) {
        if let Err(error) = crate::generator_preferences::remove(
            &self.path,
            &crate::account_state::ActiveAccount::Saved(previous.clone()),
        ) {
            self.preference_notice = Some(format!(
                "Signed out, but generator settings could not be removed: {error:#}"
            ));
        }
        if let Err(error) = crate::generator_preferences::remove_forwarders(
            &self.path,
            &crate::account_state::ActiveAccount::Saved(previous.clone()),
        ) {
            self.preference_notice
                .get_or_insert_with(String::new)
                .push_str(&format!(
                    "\nSigned out, but forwarder settings could not be removed: {error:#}"
                ));
        }
        if let Err(error) = crate::generator_history::remove(
            &self.path,
            &crate::account_state::ActiveAccount::Saved(previous.clone()),
        ) {
            self.preference_notice
                .get_or_insert_with(String::new)
                .push_str(&format!(
                    "\nSigned out, but generator history could not be removed: {error:#}"
                ));
        }
    }

    fn remember_signed_out(&mut self, previous: server::SavedAccount) {
        if self.online_account.as_ref() == Some(&previous) {
            self.online_account = None;
        }
        self.preference_notice = None;
        self.remove_account_preferences(&previous);
        let next = match Self::known_accounts(&self.path) {
            Ok(catalog) => crate::account_state::resolve(
                Some(crate::account_state::ActiveAccount::Saved(previous)),
                &catalog.accounts,
                self.path.exists(),
            ),
            Err(error) => {
                self.preference_notice
                    .get_or_insert_with(String::new)
                    .push_str(&format!(
                        "\nSigned out, but the next account could not be listed: {error:#}"
                    ));
                None
            }
        };
        self.store_active(next);
    }

    /// Copies display data, withholding values that require unsupported verification.
    pub fn contents(&self) -> Contents {
        let mut data = match &self.opened {
            Some(OpenVault::Local(vault)) => vault.data.clone(),
            Some(OpenVault::Server(session)) => session.display_contents(),
            None => Contents::default(),
        };
        for item in &mut data.items {
            zeroize::Zeroize::zeroize(&mut item.transfer_metadata);
            item.transfer_metadata = None;
        }
        data
    }

    /// Lists server organizations; local and locked vaults have no organization directory.
    pub fn organizations(&self) -> Vec<crate::organizations::Organization> {
        match &self.opened {
            Some(OpenVault::Server(session)) => session.organizations(),
            _ => Vec::new(),
        }
    }

    /// Lists server collections with their source permissions and name-decryption state.
    pub fn collections(&self) -> Vec<crate::organizations::CollectionView> {
        match &self.opened {
            Some(OpenVault::Server(session)) => session.collections(),
            _ => Vec::new(),
        }
    }

    /// Navigation membership for the open account; does not grant item permissions.
    pub fn scope_directory(&self) -> crate::organizations::ScopeDirectory {
        match &self.opened {
            Some(OpenVault::Server(session)) => session.scope_directory(),
            Some(OpenVault::Local(vault)) => {
                crate::organizations::ScopeDirectory::personal(&vault.data.items)
            }
            None => Default::default(),
        }
    }

    /// Current Send policy metadata for the unlocked server account.
    ///
    /// # Errors
    /// Rejects local or locked vaults and incomplete cached server policy metadata.
    pub fn send_policy_options(&self) -> Result<crate::send_policy::Options> {
        match &self.opened {
            Some(OpenVault::Server(session)) => session.send_policy_options(),
            _ => anyhow::bail!("Unlock a server account to use Send"),
        }
    }

    /// Reads Send rows for the currently unlocked server account.
    ///
    /// # Errors
    /// Rejects local/locked vaults and incomplete inventories.
    pub fn send_rows(&self) -> Result<Vec<crate::send::Row>> {
        match &self.opened {
            Some(OpenVault::Server(session)) => session.send_rows(),
            _ => anyhow::bail!("Unlock a server account to use Send"),
        }
    }

    /// Decrypts a Send belonging to the currently unlocked server account.
    ///
    /// # Errors
    /// Rejects local/locked vaults, missing IDs and unreadable records.
    pub fn send_view(&self, id: &str) -> Result<crate::send::View> {
        match &self.opened {
            Some(OpenVault::Server(session)) => session.send_view(id),
            _ => anyhow::bail!("Unlock a server account to use Send"),
        }
    }

    /// Resolves a recipient link for the currently unlocked server account.
    ///
    /// # Errors
    /// Rejects local/locked accounts, missing Send identities and corrupt content.
    pub fn send_link(&self, id: &str) -> Result<zeroize::Zeroizing<String>> {
        match &self.opened {
            Some(OpenVault::Server(session)) => session.send_link(id),
            _ => anyhow::bail!("Unlock a server account to use Send"),
        }
    }

    /// Submits a new Text Send for the unlocked server account.
    ///
    /// # Errors
    /// Requires an unlocked server account, valid policy/input and uncancelled submission.
    pub fn create_text_send(
        &mut self,
        draft: &crate::send::Draft,
        auth: &crate::send::Authentication,
        control: &crate::vault_transfer::TransferControl,
    ) -> Result<crate::send::Mutation> {
        match &mut self.opened {
            Some(OpenVault::Server(session)) => session.create_text_send(draft, auth, control),
            _ => anyhow::bail!("Unlock a server account to use Send"),
        }
    }

    /// Creates and uploads a File Send for the unlocked server account.
    ///
    /// # Errors
    /// Requires current policy/Premium, valid file data and a new uncancelled operation.
    pub fn create_file_send(
        &mut self,
        draft: &crate::send::Draft,
        auth: &crate::send::Authentication,
        bytes: &[u8],
        control: &crate::vault_transfer::TransferControl,
    ) -> Result<crate::send::Mutation> {
        match &mut self.opened {
            Some(OpenVault::Server(session)) => {
                session.create_file_send(draft, auth, bytes, control)
            }
            _ => anyhow::bail!("Unlock a server account to use Send"),
        }
    }

    /// Submits edits for a Send belonging to the unlocked server account.
    ///
    /// # Errors
    /// Rejects local/locked vaults, changed identity, invalid policy/input and failed requests.
    pub fn edit_send(
        &mut self,
        id: &str,
        draft: &crate::send::Draft,
        auth: &crate::send::EditAuthentication,
        control: &crate::vault_transfer::TransferControl,
    ) -> Result<crate::send::Mutation> {
        match &mut self.opened {
            Some(OpenVault::Server(session)) => session.edit_send(id, draft, auth, control),
            _ => anyhow::bail!("Unlock a server account to use Send"),
        }
    }

    /// Permanently deletes a Send after explicit confirmation.
    ///
    /// # Errors
    /// Requires the matching unlocked server account and a current confirmed operation.
    pub fn delete_send(
        &mut self,
        id: &str,
        confirmed: bool,
        control: &crate::vault_transfer::TransferControl,
    ) -> Result<crate::send::Mutation> {
        match &mut self.opened {
            Some(OpenVault::Server(session)) => session.delete_send(id, confirmed, control),
            _ => anyhow::bail!("Unlock a server account to use Send"),
        }
    }

    /// Removes Send recipient authentication after explicit confirmation.
    ///
    /// # Errors
    /// Requires an unlocked server account, removable authentication and current policy.
    pub fn remove_send_auth(
        &mut self,
        id: &str,
        confirmed: bool,
        control: &crate::vault_transfer::TransferControl,
    ) -> Result<crate::send::Mutation> {
        match &mut self.opened {
            Some(OpenVault::Server(session)) => session.remove_send_auth(id, confirmed, control),
            _ => anyhow::bail!("Unlock a server account to use Send"),
        }
    }

    /// New-item owner choices for the open account, without granting write authority.
    pub fn creation_options(&self) -> crate::creation::Options {
        match &self.opened {
            Some(OpenVault::Server(session)) => session.creation_options(),
            Some(OpenVault::Local(_)) => crate::creation::Options::local(),
            None => crate::creation::Options {
                notice: Some("Unlock your vault first."),
                ..Default::default()
            },
        }
    }

    /// Read-only server ownership-enforcement context for the active account.
    ///
    /// # Errors
    /// Reports unavailable or outdated server policy metadata.
    pub fn ownership_migration(&self) -> Result<Option<crate::creation::MigrationInfo>> {
        match &self.opened {
            Some(OpenVault::Server(session)) => session.ownership_migration(),
            _ => Ok(None),
        }
    }

    /// Revalidates a server migration confirmation and any required master-password proof.
    ///
    /// # Errors
    /// Requires an unlocked server account and unchanged enforcement context.
    pub fn validate_ownership_migration(
        &mut self,
        expected: &crate::creation::MigrationInfo,
        password: &str,
    ) -> Result<()> {
        let Some(OpenVault::Server(session)) = &mut self.opened else {
            anyhow::bail!("Organization transfer requires an unlocked server account");
        };
        session.validate_ownership_migration(expected, password)
    }

    /// Transfers confirmed personal server items, including legacy file upgrades.
    ///
    /// # Errors
    /// Reports stale confirmation, cancellation, server/Sync and partial-work failures.
    pub fn transfer_ownership(
        &mut self,
        expected: &crate::creation::MigrationInfo,
        password: &str,
        control: &crate::vault_transfer::TransferControl,
    ) -> Result<()> {
        let Some(OpenVault::Server(session)) = &mut self.opened else {
            anyhow::bail!("Organization transfer requires an unlocked server account");
        };
        session.transfer_ownership(expected, password, control)
    }

    /// Leaves the enforcing organization after the caller's explicit current confirmation.
    ///
    /// # Errors
    /// Requires an unlocked server account; reports stale scope, cancellation and server/Sync failures.
    pub fn leave_ownership_organization(
        &mut self,
        expected: &crate::creation::MigrationInfo,
        control: &crate::vault_transfer::TransferControl,
    ) -> Result<()> {
        let Some(OpenVault::Server(session)) = &mut self.opened else {
            anyhow::bail!("Organization Leave requires an unlocked server account");
        };
        session.leave_ownership_organization(expected, control)
    }

    pub fn create_item_with_destination(
        &mut self,
        mut item: Item,
        folder: crate::folders::FolderChoice,
        destination: crate::creation::Destination,
    ) -> Result<()> {
        self.assign_folder(&mut item, &folder)?;
        if let Some(OpenVault::Server(session)) = &mut self.opened {
            return session.save_created(item, &folder, &destination);
        }
        ensure!(
            destination == crate::creation::Destination::Personal,
            "The local vault cannot save organization items"
        );
        ensure!(
            !self.data()?.items.iter().any(|old| old.id == item.id),
            "Creation requires a new item identifier"
        );
        self.save_item(item)
    }

    /// Stages all records before the existing atomic local-vault commit.
    /// Server accounts import into the personal vault and confirm the result through Sync.
    /// # Errors
    /// Rejects invalid files and policy restrictions; an unconfirmed server result must be reviewed
    /// before any retry.
    pub fn import_json(&mut self, bytes: &[u8]) -> Result<TransferSummary> {
        self.import_json_controlled(bytes, &crate::vault_transfer::TransferControl::default())
    }

    pub fn import_json_controlled(
        &mut self,
        bytes: &[u8],
        control: &crate::vault_transfer::TransferControl,
    ) -> Result<TransferSummary> {
        self.import_controlled(bytes, crate::vault_transfer::TransferFormat::Json, control)
    }

    pub fn import_controlled(
        &mut self,
        bytes: &[u8],
        format: crate::vault_transfer::TransferFormat,
        control: &crate::vault_transfer::TransferControl,
    ) -> Result<TransferSummary> {
        self.import_password_controlled(bytes, format, "", control)
    }

    pub fn import_password_controlled(
        &mut self,
        bytes: &[u8],
        format: crate::vault_transfer::TransferFormat,
        file_password: &str,
        control: &crate::vault_transfer::TransferControl,
    ) -> Result<TransferSummary> {
        control.check()?;
        if let Some(OpenVault::Server(session)) = &mut self.opened {
            return session.import_file(bytes, format, file_password, control);
        }
        ensure!(self.opened.is_some(), "Unlock your vault before importing");
        let existing = self.data()?;
        let mut imported = match format {
            crate::vault_transfer::TransferFormat::Json => crate::vault_transfer::parse(bytes)?,
            crate::vault_transfer::TransferFormat::Csv => crate::vault_transfer::parse_csv(bytes)?,
            crate::vault_transfer::TransferFormat::PasswordProtectedJson => {
                let plain = crate::protected_transfer::unprotect(bytes, file_password)?;
                control.check()?;
                crate::vault_transfer::parse(&plain)?
            }
        };
        let summary = TransferSummary {
            items: imported.items.len(),
            folders: imported.folders.len(),
            excluded: 0,
            attachments: 0,
        };
        for item in &mut imported.items {
            item.id = vault::random_id();
        }
        let merged = crate::vault_transfer::merge(&existing, imported)?;
        control.begin_commit()?;
        self.commit(merged)?;
        Ok(summary)
    }

    /// Adds the items of another program's export to the personal vault.
    pub fn import_program(
        &mut self,
        program: &crate::program_import::Program,
        source: &crate::program_import::Source,
        control: &crate::vault_transfer::TransferControl,
    ) -> Result<TransferSummary> {
        let server = matches!(self.opened, Some(OpenVault::Server(_)));
        let bytes = program.convert(source, server)?;
        self.import_password_controlled(
            &bytes,
            crate::vault_transfer::TransferFormat::Json,
            "",
            control,
        )
    }

    /// Checks whether the unlocked account allows personal vault export.
    pub fn can_export_personal(&self) -> Result<()> {
        match &self.opened {
            Some(OpenVault::Local(_)) => Ok(()),
            Some(OpenVault::Server(session)) => session.can_export_personal(),
            None => anyhow::bail!("Unlock your vault before exporting"),
        }
    }

    /// Counts personal rows omitted by server export restrictions.
    pub fn export_excluded_count(&self) -> usize {
        match &self.opened {
            Some(OpenVault::Server(session)) => session.export_excluded_count(),
            _ => 0,
        }
    }

    /// Confirms the active session password before creating a plaintext file.
    pub fn export_json(&self, path: &Path, password: &str) -> Result<TransferSummary> {
        self.export_json_controlled(
            path,
            password,
            &crate::vault_transfer::TransferControl::default(),
        )
    }

    pub fn export_json_controlled(
        &self,
        path: &Path,
        password: &str,
        control: &crate::vault_transfer::TransferControl,
    ) -> Result<TransferSummary> {
        self.export_controlled(
            path,
            password,
            crate::vault_transfer::ExportFormat::Json,
            control,
        )
    }

    pub fn export_controlled(
        &self,
        path: &Path,
        password: &str,
        format: crate::vault_transfer::ExportFormat,
        control: &crate::vault_transfer::TransferControl,
    ) -> Result<TransferSummary> {
        self.export_password_controlled(path, password, format, "", control)
    }

    pub fn export_password_controlled(
        &self,
        path: &Path,
        password: &str,
        format: crate::vault_transfer::TransferFormat,
        file_password: &str,
        control: &crate::vault_transfer::TransferControl,
    ) -> Result<TransferSummary> {
        control.check()?;
        let exported = match &self.opened {
            Some(OpenVault::Server(session)) => {
                session.export_data(password, format, file_password)?
            }
            Some(OpenVault::Local(opened)) => {
                vault::verify_password(opened, password)?;
                let bytes = match format {
                    crate::vault_transfer::ExportFormat::Json => {
                        crate::vault_transfer::export(&opened.data)?
                    }
                    crate::vault_transfer::ExportFormat::Csv => {
                        crate::vault_transfer::export_csv(&opened.data)?
                    }
                    crate::vault_transfer::ExportFormat::PasswordProtectedJson => {
                        crate::protected_transfer::protect(
                            &crate::vault_transfer::export(&opened.data)?,
                            file_password,
                        )?
                    }
                };
                let names: std::collections::BTreeSet<_> = opened
                    .data
                    .folders
                    .iter()
                    .filter(|_| format != crate::vault_transfer::ExportFormat::Csv)
                    .chain(
                        opened
                            .data
                            .items
                            .iter()
                            .filter(|item| {
                                format != crate::vault_transfer::ExportFormat::Csv
                                    || format.includes(item)
                            })
                            .map(|item| &item.folder),
                    )
                    .filter(|name| !name.is_empty())
                    .collect();
                crate::vault_transfer::ExportData {
                    bytes,
                    summary: TransferSummary {
                        items: opened
                            .data
                            .items
                            .iter()
                            .filter(|item| format.includes(item))
                            .count(),
                        folders: names.len(),
                        excluded: opened
                            .data
                            .items
                            .iter()
                            .filter(|item| {
                                !item.trash
                                    && item.kind == Kind::Passkey
                                    && format != crate::vault_transfer::ExportFormat::Csv
                            })
                            .count(),
                        attachments: 0,
                    },
                }
            }
            None => anyhow::bail!("Unlock your vault before exporting"),
        };
        control.begin_commit()?;
        let mut file = create_export(path)?;
        use std::io::Write;
        if let Err(error) = file
            .write_all(&exported.bytes)
            .and_then(|()| file.sync_all())
        {
            drop(file);
            return Err(match std::fs::remove_file(path) {
                Ok(()) => anyhow::Error::from(error).context("Export failed; no file was kept"),
                Err(_) => anyhow::Error::from(error)
                    .context("Export failed; delete the partial file at the selected path"),
            });
        }
        Ok(exported.summary)
    }

    /// Writes JSON that only the same account, with the same account key, can import.
    /// # Errors
    /// Requires a server account, its master password, export permission and a new destination.
    pub fn export_account_encrypted_controlled(
        &self,
        path: &Path,
        password: &str,
        control: &crate::vault_transfer::TransferControl,
    ) -> Result<TransferSummary> {
        control.check()?;
        let Some(OpenVault::Server(session)) = &self.opened else {
            anyhow::bail!("Account-restricted export requires an unlocked server account");
        };
        let exported = session.export_account_data(password)?;
        control.begin_commit()?;
        let mut file = create_export(path)?;
        use std::io::Write;
        file.write_all(&exported.bytes)
            .and_then(|()| file.sync_all())
            .context("Export failed; a partial encrypted file may remain at the selected path")?;
        Ok(exported.summary)
    }

    /// Writes a plaintext ZIP holding `data.json` and the exported items' attachments.
    /// # Errors
    /// Any attachment failure or cancellation removes the incomplete archive.
    pub fn export_zip_controlled(
        &mut self,
        path: &Path,
        password: &str,
        control: &crate::vault_transfer::TransferControl,
    ) -> Result<TransferSummary> {
        control.check()?;
        let Some(OpenVault::Server(session)) = &mut self.opened else {
            anyhow::bail!("ZIP export requires an unlocked server account");
        };
        let mut file = create_export(path)?;
        let written = crate::server_export::zip(session, password, &mut file, control)
            .and_then(|summary| control.begin_commit().map(|()| summary));
        drop(file);
        written.map_err(|error| {
            session.clear_item_verification();
            match std::fs::remove_file(path) {
                Ok(()) => error,
                Err(cleanup) => error.context(format!(
                    "A partial plaintext file remains at the selected path: {cleanup}"
                )),
            }
        })
    }

    /// Imports a ZIP made by ZIP export, including its attachments, into the personal vault.
    /// # Errors
    /// Rejects unsafe or unlinked entries before any change; later failures report partial results.
    pub fn import_zip_controlled(
        &mut self,
        path: &Path,
        control: &crate::vault_transfer::TransferControl,
    ) -> Result<TransferSummary> {
        control.check()?;
        let Some(OpenVault::Server(session)) = &mut self.opened else {
            anyhow::bail!("ZIP import requires an unlocked server account");
        };
        session.import_zip(path, control)
    }

    /// Uses server identities rather than potentially duplicated display names.
    pub fn folder_scope(&self) -> crate::folders::FolderScope {
        match &self.opened {
            Some(OpenVault::Server(session)) => session.folder_scope(),
            Some(OpenVault::Local(vault)) => {
                let mut names: std::collections::BTreeSet<_> = vault
                    .data
                    .items
                    .iter()
                    .filter(|item| !item.folder.is_empty())
                    .map(|item| item.folder.clone())
                    .collect();
                names.extend(vault.data.folders.iter().cloned());
                crate::folders::FolderScope::new(
                    names.into_iter().map(|name| (name.clone(), name)),
                    vault.data.items.iter().map(|item| {
                        (
                            item.id.clone(),
                            (!item.folder.is_empty()).then(|| item.folder.clone()),
                        )
                    }),
                )
            }
            None => Default::default(),
        }
    }

    /// Exports only active signing keys; a drawer's reprompt grant is never sufficient.
    pub fn agent_contents(&self) -> Option<Contents> {
        let data = match &self.opened {
            Some(OpenVault::Local(opened)) => &opened.data,
            Some(OpenVault::Server(session)) => &session.data,
            None => return None,
        };
        Some(Contents {
            items: data
                .items
                .iter()
                .filter(|item| {
                    item.kind == Kind::Ssh
                        && !item.trash
                        && !item.archived
                        && match &self.opened {
                            Some(OpenVault::Server(session)) => {
                                session.permits_unprompted_access(&item.id)
                            }
                            _ => true,
                        }
                        && crate::agent::public_blob(&item.secret).is_ok()
                })
                .map(Item::without_transfer_metadata)
                .collect(),
            folders: Vec::new(),
        })
    }

    /// Derives public metadata without returning the private key to the renderer.
    pub fn ssh_public_key(&self, id: &str) -> Result<String> {
        Ok(self.ssh_public_metadata(id)?.public_key)
    }

    pub fn ssh_public_metadata(&self, id: &str) -> Result<crate::agent::PublicMetadata> {
        self.ensure_access(id)?;
        let data = match &self.opened {
            Some(OpenVault::Local(opened)) => &opened.data,
            Some(OpenVault::Server(session)) => &session.data,
            None => anyhow::bail!("Unlock the vault first"),
        };
        let item = data
            .items
            .iter()
            .find(|item| item.id == id)
            .context("Item no longer exists")?;
        ensure!(item.kind == Kind::Ssh, "This item is not an SSH key");
        crate::agent::public_metadata(&item.secret, &item.name)
    }

    /// Refuses item actions until their verification policy is satisfied.
    pub fn ensure_access(&self, id: &str) -> Result<()> {
        ensure!(self.is_open(), "Unlock the vault first");
        if let Some(OpenVault::Server(session)) = &self.opened {
            ensure!(
                session.item_access(id) == server::ItemAccess::Allowed,
                "Verify your master password before using this item"
            );
        }
        Ok(())
    }

    pub fn item_access(&self, id: &str) -> server::ItemAccess {
        match &self.opened {
            Some(OpenVault::Server(session)) => session.item_access(id),
            Some(OpenVault::Local(opened))
                if opened.data.items.iter().any(|item| item.id == id) =>
            {
                server::ItemAccess::Allowed
            }
            _ => server::ItemAccess::Denied,
        }
    }

    pub fn can_reveal(&self, id: &str) -> bool {
        match &self.opened {
            Some(OpenVault::Server(session)) => session.permits_sensitive_access(id),
            _ => self.item_access(id) == server::ItemAccess::Allowed,
        }
    }

    /// Reads history only after the same sensitive-access check used for current secrets.
    pub fn password_history(&self, id: &str) -> Result<Vec<crate::password_history::Entry>> {
        ensure!(self.can_reveal(id), "Password history access is restricted");
        match &self.opened {
            Some(OpenVault::Local(opened)) => crate::vault_transfer::password_history(
                opened
                    .data
                    .items
                    .iter()
                    .find(|item| item.id == id)
                    .context("Item no longer exists")?,
            ),
            Some(OpenVault::Server(session)) => session.password_history(id),
            None => anyhow::bail!("Unlock the vault first"),
        }
    }

    pub fn item_dates(&self, id: &str) -> Result<crate::item_dates::ItemDates> {
        match &self.opened {
            Some(OpenVault::Local(opened)) => crate::vault_transfer::dates(
                opened
                    .data
                    .items
                    .iter()
                    .find(|item| item.id == id)
                    .context("Item no longer exists")?,
            ),
            Some(OpenVault::Server(session)) => session.item_dates(id),
            None => anyhow::bail!("Unlock the vault first"),
        }
    }

    pub fn login_subtitle(&self, id: &str) -> Result<String> {
        ensure!(self.can_reveal(id), "Login subtitle access is restricted");
        match &self.opened {
            Some(OpenVault::Server(session)) => session.login_subtitle(id),
            Some(OpenVault::Local(opened)) => {
                let item = opened
                    .data
                    .items
                    .iter()
                    .find(|item| item.id == id)
                    .context("Login item no longer exists")?;
                ensure!(item.kind == Kind::Login, "Item is not a Login");
                item.table_subtitle()
            }
            None => anyhow::bail!("Unlock the vault first"),
        }
    }

    /// Projects the current authoritative record; normal rendering uses the backend search cache.
    pub fn search_document(&self, id: &str) -> Result<crate::advanced_search::Document> {
        match &self.opened {
            Some(OpenVault::Server(session)) => session.search_document(id),
            Some(OpenVault::Local(opened)) => {
                let item = opened
                    .data
                    .items
                    .iter()
                    .find(|item| item.id == id)
                    .context("Search item no longer exists")?;
                crate::advanced_search::Document::local(item)
            }
            None => anyhow::bail!("Unlock the vault first"),
        }
    }

    pub fn search(&self, input: &str, ids: &[&str]) -> Result<Option<Vec<usize>>> {
        match &self.opened {
            Some(OpenVault::Server(session)) => session.search(input, ids),
            Some(OpenVault::Local(_)) => self
                .search_cache
                .borrow_mut()
                .search(input, ids, |id| self.search_document(id)),
            None => anyhow::bail!("Unlock the vault first"),
        }
    }

    /// Workers clear indexes before ownership leaves the UI thread.
    pub fn clear_search_cache(&self) {
        self.search_cache.borrow_mut().clear();
        if let Some(OpenVault::Server(session)) = &self.opened {
            session.clear_search_cache();
        }
    }

    /// Reads custom fields from the authoritative encrypted server record.
    pub fn custom_fields(&self, id: &str) -> Result<Vec<crate::custom_fields::Field>> {
        self.ensure_access(id)?;
        match &self.opened {
            Some(OpenVault::Server(session)) => session.custom_fields(id),
            Some(OpenVault::Local(opened)) => {
                ensure!(
                    opened.data.items.iter().any(|item| item.id == id),
                    "Item no longer exists"
                );
                Ok(opened
                    .data
                    .items
                    .iter()
                    .find(|item| item.id == id)
                    .and_then(|item| item.custom_fields.clone())
                    .unwrap_or_default())
            }
            None => anyhow::bail!("Unlock the vault first"),
        }
    }

    /// Loads fields only into an explicit editor draft, keeping metadata-only callers unchanged.
    pub fn populate_custom_fields(&self, item: &mut Item, source: &str) -> Result<()> {
        if self.item_access(source) == server::ItemAccess::Allowed {
            if let Some(OpenVault::Server(session)) = &self.opened {
                session.populate_custom_fields(item, source)?;
            }
        } else if self.data()?.items.iter().any(|old| old.id == source) {
            self.ensure_access(source)?;
        }
        Ok(())
    }

    pub fn can_generate_totp(&self, id: &str) -> bool {
        match &self.opened {
            Some(OpenVault::Local(_)) => self.can_reveal(id),
            Some(OpenVault::Server(session)) => session.can_generate_totp(id),
            None => false,
        }
    }

    /// Rechecks access and computes the current code instead of copying stale UI text.
    pub fn verification_code(&self, id: &str, unix_seconds: u64) -> Result<crate::totp::Code> {
        self.ensure_access(id)?;
        ensure!(
            self.can_reveal(id),
            "Password access is restricted by the server"
        );
        ensure!(
            self.can_generate_totp(id),
            "A premium account is required for verification codes"
        );
        let data = match self.opened.as_ref().context("Vault is locked")? {
            OpenVault::Local(opened) => &opened.data,
            OpenVault::Server(session) => &session.data,
        };
        let item = data
            .items
            .iter()
            .find(|item| item.id == id)
            .context("Item no longer exists")?;
        ensure!(
            item.kind == Kind::Login && !item.trash,
            "Verification codes require an active Login item"
        );
        let seed = item
            .totp
            .as_deref()
            .filter(|seed| !seed.is_empty())
            .context("No authenticator key is available; sync older server caches first")?;
        crate::totp::generate(seed, unix_seconds)
    }

    pub fn can_edit(&self, id: &str) -> bool {
        match &self.opened {
            Some(OpenVault::Server(session)) => session.permits_edit(id),
            _ => self.item_access(id) == server::ItemAccess::Allowed,
        }
    }

    pub fn can_clone(&self, id: &str) -> bool {
        match &self.opened {
            Some(OpenVault::Server(session)) => session.permits_clone(id),
            Some(OpenVault::Local(opened)) => opened
                .data
                .items
                .iter()
                .any(|item| item.id == id && !item.trash && item.kind != Kind::Passkey),
            None => false,
        }
    }

    /// Returns source-based ownership defaults without granting submission authority.
    pub fn clone_creation_options(&self, id: &str) -> Result<crate::creation::CloneOptions> {
        ensure!(self.can_clone(id), "This item cannot be cloned");
        match &self.opened {
            Some(OpenVault::Server(session)) => session.clone_creation_options(id),
            Some(OpenVault::Local(_)) => Ok(crate::creation::CloneOptions {
                options: crate::creation::Options::local(),
                initial: crate::creation::Destination::Personal,
            }),
            None => anyhow::bail!("Unlock your vault first"),
        }
    }

    /// Opens an independent draft; no vault write occurs until Save.
    pub fn clone_draft(&self, id: &str) -> Result<Item> {
        self.ensure_access(id)?;
        ensure!(self.can_clone(id), "This item cannot be cloned");
        let data = self.data()?;
        let mut item = data
            .items
            .iter()
            .find(|item| item.id == id)
            .context("Item no longer exists")?
            .clone();
        item.id = vault::random_id();
        item.name.push_str(" - Clone");
        item.credential_id.clear();
        item.user_handle.clear();
        item.counter = 0;
        item.archived &= self.is_remote();
        zeroize::Zeroize::zeroize(&mut item.transfer_metadata);
        item.transfer_metadata = None;
        Ok(item)
    }

    /// Rechecks the source at save time and persists a new item only.
    pub fn save_clone_with_destination(
        &mut self,
        source: &str,
        mut item: Item,
        folder: crate::folders::FolderChoice,
        destination: crate::creation::Destination,
    ) -> Result<()> {
        self.assign_folder(&mut item, &folder)?;
        if let Some(OpenVault::Server(session)) = &mut self.opened {
            return session.save_clone_with_destination(source, item, &folder, &destination);
        }
        ensure!(
            destination == crate::creation::Destination::Personal,
            "Local vault items require personal ownership"
        );
        self.save_clone(source, item)
    }

    /// Rechecks the source at save time and persists a new personal item only.
    pub fn save_clone_with_folder(
        &mut self,
        source: &str,
        mut item: Item,
        folder: crate::folders::FolderChoice,
    ) -> Result<()> {
        self.assign_folder(&mut item, &folder)?;
        if let Some(OpenVault::Server(session)) = &mut self.opened {
            return session.save_clone_with_folder(source, item, &folder);
        }
        self.save_clone(source, item)
    }

    pub fn save_clone(&mut self, source: &str, mut item: Item) -> Result<()> {
        item.update_primary_uri();
        self.ensure_access(source)?;
        ensure!(self.can_clone(source), "This item cannot be cloned");
        let mut data = self.data()?;
        let original = data
            .items
            .iter()
            .find(|old| old.id == source)
            .context("Clone source no longer exists")?;
        ensure!(
            item.kind == original.kind && !item.trash && !item.archived,
            "Clone type or lifecycle state changed"
        );
        ensure!(
            !data.items.iter().any(|old| old.id == item.id),
            "Clone must have a new identifier"
        );
        ensure!(
            item.credential_id.is_empty() && item.user_handle.is_empty() && item.counter == 0,
            "Provider credentials cannot be cloned"
        );
        if let Some(OpenVault::Server(session)) = &mut self.opened {
            return session.save_clone(source, item);
        }
        zeroize::Zeroize::zeroize(&mut item.transfer_metadata);
        item.transfer_metadata = original.transfer_metadata.clone();
        crate::vault_transfer::clone_metadata(&mut item, chrono::Utc::now())?;
        vault::validate(&item)?;
        data.items.push(item);
        self.commit(data)
    }

    pub fn verify_item(&mut self, id: &str, password: &str) -> Result<()> {
        match &mut self.opened {
            Some(OpenVault::Server(session)) => session.verify_item(id, password),
            _ => anyhow::bail!("No server item requires verification"),
        }
    }

    pub fn select_item(&mut self, id: Option<&str>) {
        if let Some(OpenVault::Server(session)) = &mut self.opened {
            session.select_item(id);
        }
    }

    /// Refreshes the personal server vault, retaining its previous contents on failure.
    pub fn sync(&mut self) -> Result<()> {
        match self.opened.as_mut() {
            Some(OpenVault::Server(session)) => session.sync(),
            _ => anyhow::bail!("No server session is open"),
        }
    }

    /// Records a client action only for the active unlocked server account.
    ///
    /// # Errors
    /// Reports invalid items, stale event permissions or durable queue failures.
    pub fn collect_cipher_event(&mut self, kind: server::CipherEventKind, id: &str) -> Result<()> {
        match &mut self.opened {
            Some(OpenVault::Server(session)) => session.collect_cipher_event(kind, id),
            _ => Ok(()),
        }
    }

    /// Unsent acceptance and cipher events for the active unlocked server account.
    pub fn pending_ownership_event_count(&self) -> usize {
        match &self.opened {
            Some(OpenVault::Server(session)) => session.pending_ownership_event_count(),
            _ => 0,
        }
    }
    /// Uploads active-account ownership events; locked/local accounts do no work.
    ///
    /// # Errors
    /// Reports account, transport or durable queue update failures without dropping records.
    pub fn upload_ownership_events(&mut self) -> Result<()> {
        match &mut self.opened {
            Some(OpenVault::Server(session)) => session.upload_ownership_events(),
            _ => Ok(()),
        }
    }
    /// Starts push notifications for the unlocked server account. Poll the returned handle from
    /// the UI thread; it never borrows the vault. Lock and Sign out stop it.
    ///
    /// # Errors
    /// Reports that no server account is open, or why the listener cannot be started.
    pub fn start_notifications(&mut self) -> Result<crate::notifications::Listener> {
        match self.opened.as_mut() {
            Some(OpenVault::Server(session)) => session.start_notifications(),
            _ => anyhow::bail!("No server session is open"),
        }
    }

    pub fn background_sync_due(&self, now: i64) -> bool {
        matches!(&self.opened, Some(OpenVault::Server(session)) if session.background_sync_due(now))
    }

    /// Runs a revision-aware sync and signs out only the account deleted by the server.
    pub fn background_sync(&mut self) -> Result<()> {
        let Some(OpenVault::Server(session)) = self.opened.as_mut() else {
            anyhow::bail!("No server session is open");
        };
        if session.background_sync()? == crate::background_sync::Revision::AccountDeleted {
            let result = self.sign_out();
            self.lock();
            result?;
        }
        Ok(())
    }

    /// Folder identity is a server ID or an exact local full name.
    pub fn save_folder(
        &mut self,
        id: Option<&str>,
        expected: Option<&str>,
        name: &str,
    ) -> Result<()> {
        crate::folders::validate_path(name)?;
        if let Some(OpenVault::Server(session)) = &mut self.opened {
            return session.save_folder(id, expected, name);
        }
        let mut data = self.data()?;
        let options = self.folder_scope().options;
        if let Some(id) = id {
            ensure!(
                expected == Some(id) && options.iter().any(|o| o.id.as_deref() == Some(id)),
                "Folder changed; open it again"
            );
        }
        ensure!(
            !options
                .iter()
                .any(|o| o.id.as_deref() != id && o.id.is_some() && o.name == name),
            "A local folder with this full name already exists"
        );
        if let Some(id) = id {
            data.folders.retain(|old| old != id);
            for item in &mut data.items {
                if item.folder == id {
                    item.folder = name.to_owned();
                }
            }
        }
        if !data.folders.iter().any(|old| old == name) {
            data.folders.push(name.to_owned());
        }
        self.commit(data)
    }

    /// Deletes only the folder; all contained items keep their lifecycle and secrets.
    pub fn delete_folder(&mut self, id: &str, expected: &str) -> Result<()> {
        self.delete_folders(&[(id.to_owned(), expected.to_owned())])
    }

    /// Validates the full confirmation snapshot before one atomic local save.
    pub fn delete_folders(&mut self, folders: &[(String, String)]) -> Result<()> {
        if let Some(OpenVault::Server(session)) = &mut self.opened {
            return session.delete_folders(folders);
        }
        let mut data = self.data()?;
        ensure!(!folders.is_empty(), "Select at least one folder");
        let options = self.folder_scope().options;
        let mut ids = std::collections::HashSet::new();
        for (id, expected) in folders {
            ensure!(
                ids.insert(id.as_str()),
                "A folder was selected more than once"
            );
            ensure!(
                expected == id && options.iter().any(|o| o.id.as_ref() == Some(id)),
                "Folder changed; open it again"
            );
        }
        data.folders.retain(|old| !ids.contains(old.as_str()));
        for item in &mut data.items {
            if ids.contains(item.folder.as_str()) {
                item.folder.clear();
            }
        }
        self.commit(data)
    }

    fn data(&self) -> Result<Contents> {
        Ok(match &self.opened {
            Some(OpenVault::Local(vault)) => vault.data.clone(),
            Some(OpenVault::Server(session)) => session.data.clone(),
            None => anyhow::bail!("Unlock the vault first"),
        })
    }

    fn commit(&mut self, mut contents: Contents) -> Result<()> {
        self.clear_search_cache();
        match self.opened.as_mut().context("Unlock the vault first")? {
            OpenVault::Server(session) => {
                let changed = contents
                    .items
                    .iter()
                    .filter(|item| {
                        session
                            .data
                            .items
                            .iter()
                            .find(|old| old.id == item.id)
                            .is_none_or(|old| old != *item)
                    })
                    .collect::<Vec<_>>();
                ensure!(changed.len() == 1, "Save one server item at a time");
                session.save(changed[0].clone())
            }
            OpenVault::Local(opened) => {
                crate::vault_transfer::prepare_update(
                    &opened.data,
                    &mut contents,
                    chrono::Utc::now(),
                )?;
                Self::store_local(&self.path, opened, contents)?;
                let tag = opened.tag();
                self.back_up(&tag);
                Ok(())
            }
        }
    }

    /// Copies the local vault file. The vault itself is fine when this fails, so it only warns.
    fn back_up(&mut self, tag: &str) {
        self.backup_error = crate::local_backup::write(&self.path, tag)
            .err()
            .map(|error| format!("The local vault was not backed up: {error:#}"));
    }

    /// Why the last backup of the open local vault failed.
    pub fn backup_error(&self) -> Option<&str> {
        self.backup_error
            .as_deref()
            .filter(|_| matches!(self.opened, Some(OpenVault::Local(_))))
    }

    /// Makes a backup in another folder and keeps later ones there.
    ///
    /// # Errors
    /// Rejects a server account or locked vault and a folder that cannot take the backup; the
    /// folder in use then stays.
    pub fn set_backup_folder(&mut self, folder: PathBuf) -> Result<()> {
        let Some(OpenVault::Local(opened)) = &self.opened else {
            anyhow::bail!("Unlock the local vault first");
        };
        let tag = opened.tag();
        crate::local_backup::set_folder(&self.path, &tag, &folder)
            .context("The backup folder was not changed")?;
        // The new folder is in use now, so a leftover copy only warns.
        self.backup_error = crate::local_backup::remove_old(&folder, &tag)
            .err()
            .map(|error| format!("{error:#}"));
        Ok(())
    }

    /// Writes the contents as they are; a failed write keeps the old ones.
    fn store_local(path: &Path, opened: &mut Unlocked, contents: Contents) -> Result<()> {
        let old = std::mem::replace(&mut opened.data, contents);
        if let Err(error) = vault::save(path, opened) {
            opened.data = old;
            return Err(error);
        }
        Ok(())
    }

    /// Validates and persists an item before reporting success.
    pub fn save_item_with_folder(
        &mut self,
        mut item: Item,
        folder: crate::folders::FolderChoice,
    ) -> Result<()> {
        self.assign_folder(&mut item, &folder)?;
        if let Some(OpenVault::Server(session)) = &mut self.opened {
            return session.save_edited_with_folder(item, &folder);
        }
        self.save_item(item)
    }

    fn assign_folder(&self, item: &mut Item, choice: &crate::folders::FolderChoice) -> Result<()> {
        match choice {
            crate::folders::FolderChoice::Keep => {}
            crate::folders::FolderChoice::Unfiled => item.folder.clear(),
            crate::folders::FolderChoice::Existing(id) => {
                item.folder = self
                    .folder_scope()
                    .options
                    .into_iter()
                    .find(|folder| folder.id.as_ref() == Some(id))
                    .context("The selected folder no longer exists; reopen the item form")?
                    .name;
            }
        }
        Ok(())
    }

    pub fn save_item(&mut self, mut item: Item) -> Result<()> {
        item.update_primary_uri();
        if let Some(OpenVault::Server(session)) = &mut self.opened {
            return session.save_edited(item);
        }
        vault::validate(&item)?;
        let mut data = self.data()?;
        if let Some(existing) = data.items.iter_mut().find(|old| old.id == item.id) {
            self.ensure_access(&item.id)?;
            if crate::vault_transfer::is_imported(existing)? {
                ensure!(
                    item.kind == existing.kind,
                    "Imported item type cannot change without converting its retained metadata"
                );
            }
            zeroize::Zeroize::zeroize(&mut item.transfer_metadata);
            item.transfer_metadata = existing.transfer_metadata.clone();
            *existing = item;
        } else {
            data.items.push(item);
        }
        self.commit(data)
    }

    /// Favorite is a user field and does not require item-edit permission.
    pub fn can_toggle_favorite(&self, id: &str) -> bool {
        match &self.opened {
            Some(OpenVault::Server(session)) => session.permits_favorite(id),
            Some(OpenVault::Local(opened)) => opened
                .data
                .items
                .iter()
                .any(|item| item.id == id && !item.decryption_failure),
            None => false,
        }
    }

    /// Persists a user-owned favorite flag independently of secret-field proof.
    pub fn toggle_favorite(&mut self, id: &str) -> Result<()> {
        if let Some(OpenVault::Server(session)) = &mut self.opened {
            return session.toggle_favorite(id);
        }
        ensure!(
            self.can_toggle_favorite(id),
            "Favorite is unavailable for this item"
        );
        self.ensure_access(id)?;
        let mut data = self.data()?;
        let item = data
            .items
            .iter_mut()
            .find(|item| item.id == id)
            .context("Item no longer exists")?;
        item.favorite = !item.favorite;
        self.commit(data)
    }

    pub fn can_change_trash(&self, id: &str) -> bool {
        match &self.opened {
            Some(OpenVault::Server(session)) => session.permits_trash_change(id),
            _ => self.item_access(id) == server::ItemAccess::Allowed,
        }
    }

    pub fn has_archive_entitlement(&self) -> bool {
        match &self.opened {
            Some(OpenVault::Local(_)) => true,
            Some(OpenVault::Server(session)) => session.has_archive_entitlement(),
            None => false,
        }
    }

    pub fn can_change_archive(&self, id: &str) -> bool {
        match &self.opened {
            Some(OpenVault::Server(session)) => session.permits_archive_change(id),
            Some(OpenVault::Local(opened)) => opened
                .data
                .items
                .iter()
                .any(|item| item.id == id && !item.trash),
            None => false,
        }
    }

    pub fn set_archived(&mut self, id: &str, value: bool) -> Result<()> {
        self.ensure_access(id)?;
        ensure!(
            self.can_change_archive(id),
            "Archive is unavailable; check item verification, Trash and premium status"
        );
        if let Some(OpenVault::Server(session)) = &mut self.opened {
            return session.set_archived(id, value);
        }
        let mut data = self.data()?;
        let item = data
            .items
            .iter_mut()
            .find(|item| item.id == id)
            .context("Item no longer exists")?;
        ensure!(
            item.archived != value,
            "Archive state changed; open the item again"
        );
        item.archived = value;
        self.commit(data)
    }

    pub fn batch_requires_password(&self, ids: &[String]) -> bool {
        matches!(&self.opened, Some(OpenVault::Server(session)) if session.batch_requires_password(ids))
    }

    pub fn can_select_batch_item(&self, id: &str) -> bool {
        match &self.opened {
            Some(OpenVault::Server(session)) => session.can_select_batch_item(id),
            Some(OpenVault::Local(opened)) => opened.data.items.iter().any(|item| item.id == id),
            None => false,
        }
    }

    pub fn can_archive_batch(&self, ids: &[String], value: bool) -> bool {
        match &self.opened {
            Some(OpenVault::Server(session)) => session.can_archive_batch(ids, value),
            Some(OpenVault::Local(opened)) => {
                !ids.is_empty()
                    && ids.len() <= server::MAX_BATCH_ITEMS
                    && ids.iter().collect::<std::collections::HashSet<_>>().len() == ids.len()
                    && ids.iter().all(|id| {
                        opened
                            .data
                            .items
                            .iter()
                            .any(|item| &item.id == id && !item.trash && item.archived != value)
                    })
            }
            None => false,
        }
    }

    pub fn validate_archive_batch(
        &mut self,
        ids: &[String],
        value: bool,
        password: &str,
    ) -> Result<()> {
        if let Some(OpenVault::Server(session)) = &mut self.opened {
            return session.validate_archive_batch(ids, value, password);
        }
        ensure!(
            self.can_archive_batch(ids, value),
            "Selected items or archive availability changed; reopen the selection"
        );
        Ok(())
    }

    pub fn set_archived_many(&mut self, ids: &[String], value: bool, password: &str) -> Result<()> {
        if let Some(OpenVault::Server(session)) = &mut self.opened {
            return session.set_archived_many(ids, value, password);
        }
        self.validate_archive_batch(ids, value, password)?;
        let mut data = self.data()?;
        for item in &mut data.items {
            if ids.contains(&item.id) {
                item.archived = value;
            }
        }
        self.commit(data)
    }

    /// Returns current collection choices for a server account selection.
    ///
    /// # Errors
    /// Rejects local/locked vaults and selections unavailable for assignment.
    pub fn assignment_options(
        &self,
        ids: &[String],
        origin: &crate::assignment::Origin,
    ) -> Result<crate::assignment::Options> {
        let Some(OpenVault::Server(session)) = &self.opened else {
            anyhow::bail!("Collection assignment requires an unlocked server account");
        };
        session.assignment_options(ids, origin)
    }

    /// Lists attachment metadata for the current verified server item.
    /// # Errors
    /// Reports unavailable or restricted server attachments.
    pub fn attachments(&self, id: &str) -> Result<Vec<server::Attachment>> {
        match &self.opened {
            Some(OpenVault::Server(session)) => session.attachments(id),
            Some(OpenVault::Local(_)) => Ok(Vec::new()),
            None => anyhow::bail!("Unlock the vault first"),
        }
    }

    /// Checks whether the selected server item can receive a new attachment.
    /// # Errors
    /// Reports locked/local vaults, missing item proof, edit access and storage requirements.
    pub fn attachment_upload_access(&self, id: &str) -> Result<()> {
        let Some(OpenVault::Server(session)) = &self.opened else {
            anyhow::bail!("Attachment upload requires an unlocked server account");
        };
        session.attachment_upload_access(id)
    }

    /// Reads a selected regular file within the source size limit and uploads encrypted bytes.
    /// # Errors
    /// Reports invalid paths, local read failures, cancellation, stale access and partial server changes.
    pub fn upload_attachment(
        &mut self,
        id: &str,
        path: &Path,
        control: &crate::vault_transfer::TransferControl,
    ) -> Result<()> {
        use std::io::Read;
        control.check()?;
        self.attachment_upload_access(id)?;
        ensure!(path.is_absolute(), "Choose an absolute attachment path");
        let name = path
            .file_name()
            .and_then(|name| name.to_str())
            .context("Attachment file name is unavailable")?;
        let mut file = File::open(path).context("Cannot open the selected attachment file")?;
        let metadata = file
            .metadata()
            .context("Cannot inspect the selected attachment file")?;
        ensure!(metadata.is_file(), "Choose a regular attachment file");
        ensure!(
            metadata.len() <= server::MAX_ATTACHMENT_BYTES as u64,
            "Attachment exceeds 500 MiB"
        );
        // Growing the buffer would leave unwiped copies of the file in freed memory.
        let mut plain = zeroize::Zeroizing::new(Vec::with_capacity(metadata.len() as usize));
        let mut chunk = zeroize::Zeroizing::new([0; 64 * 1024]);
        loop {
            control.check()?;
            let count = file
                .read(chunk.as_mut())
                .context("Cannot read the selected attachment file")?;
            if count == 0 {
                break;
            }
            ensure!(
                plain
                    .len()
                    .checked_add(count)
                    .is_some_and(|length| length <= server::MAX_ATTACHMENT_BYTES),
                "Attachment exceeds 500 MiB"
            );
            plain.extend_from_slice(&chunk[..count]);
        }
        let Some(OpenVault::Server(session)) = &mut self.opened else {
            anyhow::bail!("Unlock the server vault before uploading");
        };
        session.upload_attachment(id, name, &plain, control)
    }

    /// Whether the current server item permits this attachment deletion.
    pub fn can_delete_attachment(&self, id: &str, attachment_id: &str) -> bool {
        matches!(&self.opened, Some(OpenVault::Server(session)) if session.can_delete_attachment(id, attachment_id))
    }

    /// Deletes one server attachment after explicit confirmation by the caller.
    /// # Errors
    /// Reports stale access, cancellation and unconfirmed server changes.
    pub fn delete_attachment(
        &mut self,
        id: &str,
        attachment_id: &str,
        control: &crate::vault_transfer::TransferControl,
    ) -> Result<()> {
        let Some(OpenVault::Server(session)) = &mut self.opened else {
            anyhow::bail!("Attachment deletion requires an unlocked server account");
        };
        session.delete_attachment(id, attachment_id, control)
    }

    /// Repairs one old server attachment through its existing item authorization.
    /// # Errors
    /// Reports cancellation, stale access, upload/cleanup and unconfirmed server changes.
    pub fn upgrade_attachment(
        &mut self,
        id: &str,
        attachment_id: &str,
        control: &crate::vault_transfer::TransferControl,
    ) -> Result<()> {
        let Some(OpenVault::Server(session)) = &mut self.opened else {
            anyhow::bail!("Attachment repair requires an unlocked server account");
        };
        session.upgrade_attachment(id, attachment_id, control)
    }

    /// Saves an authenticated server attachment to an explicitly chosen new file.
    /// # Errors
    /// Rejects stale access, cancellation, corrupt ciphertext and existing destinations.
    /// A filesystem write failure can leave a partial plaintext file at the chosen path.
    pub fn save_attachment(
        &mut self,
        id: &str,
        attachment_id: &str,
        path: &Path,
        control: &crate::vault_transfer::TransferControl,
    ) -> Result<()> {
        control.check()?;
        ensure!(
            path.is_absolute(),
            "Choose an absolute attachment destination"
        );
        ensure!(
            !path.try_exists()?,
            "Choose a new file; existing files are not overwritten"
        );
        let Some(OpenVault::Server(session)) = &mut self.opened else {
            anyhow::bail!("Attachment download requires an unlocked server account");
        };
        let bytes = session.attachment_bytes(id, attachment_id, control)?;
        control.begin_commit()?;
        let mut options = OpenOptions::new();
        options.write(true).create_new(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            options.mode(0o600);
        }
        let mut file = options.open(path).context("Cannot create attachment file; choose a new destination without overwriting existing data")?;
        use std::io::Write;
        file.write_all(&bytes)
            .and_then(|()| file.sync_all())
            .context(
                "Attachment save failed; a partial plaintext file may remain at the selected path",
            )
    }

    /// Verifies current assignment eligibility and a fresh password proof when needed.
    ///
    /// # Errors
    /// Rejects changed access or incorrect verification credentials.
    pub fn validate_assignment(
        &mut self,
        ids: &[String],
        origin: &crate::assignment::Origin,
        password: &str,
    ) -> Result<()> {
        let Some(OpenVault::Server(session)) = &mut self.opened else {
            anyhow::bail!("Collection assignment requires an unlocked server account");
        };
        session.validate_assignment(ids, origin, password)
    }

    /// Applies an explicit collection assignment through the active server account.
    ///
    /// # Errors
    /// Reports preflight, verification, server or Sync failures without promising rollback.
    pub fn assign_collections(
        &mut self,
        ids: &[String],
        origin: &crate::assignment::Origin,
        target: &crate::assignment::Target,
        password: &str,
    ) -> Result<()> {
        let Some(OpenVault::Server(session)) = &mut self.opened else {
            anyhow::bail!("Collection assignment requires an unlocked server account");
        };
        session.assign_collections(ids, origin, target, password)
    }

    pub fn can_move_batch(&self, ids: &[String]) -> bool {
        match &self.opened {
            Some(OpenVault::Server(session)) => session.can_move_batch(ids),
            Some(OpenVault::Local(opened)) => {
                !ids.is_empty()
                    && ids.len() <= server::MAX_BATCH_ITEMS
                    && ids.iter().collect::<std::collections::HashSet<_>>().len() == ids.len()
                    && ids.iter().all(|id| {
                        opened
                            .data
                            .items
                            .iter()
                            .any(|item| &item.id == id && !item.trash)
                    })
            }
            None => false,
        }
    }

    pub fn validate_move_batch(&mut self, ids: &[String], password: &str) -> Result<()> {
        if let Some(OpenVault::Server(session)) = &mut self.opened {
            return session.validate_move_batch(ids, password);
        }
        ensure!(
            self.can_move_batch(ids),
            "Selected items or folder-move availability changed"
        );
        Ok(())
    }

    pub fn move_items(
        &mut self,
        ids: &[String],
        folder: &crate::folders::FolderChoice,
        password: &str,
    ) -> Result<()> {
        if let Some(OpenVault::Server(session)) = &mut self.opened {
            return session.move_items(ids, folder, password);
        }
        self.validate_move_batch(ids, password)?;
        ensure!(
            *folder != crate::folders::FolderChoice::Keep,
            "Select a destination folder or No folder"
        );
        let mut data = self.data()?;
        for item in &mut data.items {
            if ids.contains(&item.id) {
                self.assign_folder(item, folder)?;
            }
        }
        self.commit(data)
    }

    pub fn can_lifecycle_batch(&self, ids: &[String], action: server::BatchLifecycle) -> bool {
        match &self.opened {
            Some(OpenVault::Server(session)) => session.can_lifecycle_batch(ids, action),
            Some(OpenVault::Local(opened)) => {
                !ids.is_empty()
                    && ids.len() <= server::MAX_BATCH_ITEMS
                    && ids.iter().collect::<std::collections::HashSet<_>>().len() == ids.len()
                    && ids.iter().all(|id| {
                        opened.data.items.iter().any(|item| {
                            &item.id == id
                                && item.trash == (action != server::BatchLifecycle::Trash)
                        })
                    })
            }
            None => false,
        }
    }

    pub fn validate_lifecycle_batch(
        &mut self,
        ids: &[String],
        action: server::BatchLifecycle,
        password: &str,
    ) -> Result<()> {
        if let Some(OpenVault::Server(session)) = &mut self.opened {
            return session.validate_lifecycle_batch(ids, action, password);
        }
        ensure!(
            self.can_lifecycle_batch(ids, action),
            "Selected items or lifecycle changed; reopen the selection"
        );
        Ok(())
    }

    pub fn change_lifecycle_many(
        &mut self,
        ids: &[String],
        action: server::BatchLifecycle,
        password: &str,
    ) -> Result<()> {
        if let Some(OpenVault::Server(session)) = &mut self.opened {
            return session.change_lifecycle_many(ids, action, password);
        }
        self.validate_lifecycle_batch(ids, action, password)?;
        let mut data = self.data()?;
        if action == server::BatchLifecycle::Delete {
            data.items.retain(|item| !ids.contains(&item.id));
        } else {
            for item in &mut data.items {
                if ids.contains(&item.id) {
                    item.trash = action == server::BatchLifecycle::Trash;
                }
            }
        }
        self.commit(data)
    }

    pub fn can_delete_permanently(&self, id: &str) -> bool {
        match &self.opened {
            Some(OpenVault::Server(session)) => session.permits_permanent_delete(id),
            Some(OpenVault::Local(opened)) => opened
                .data
                .items
                .iter()
                .any(|item| item.id == id && item.trash),
            None => false,
        }
    }

    /// Removes one trashed item; the UI must obtain explicit confirmation first.
    pub fn delete_item(&mut self, id: &str) -> Result<()> {
        self.ensure_access(id)?;
        ensure!(
            self.can_delete_permanently(id),
            "Only a trashed item with delete permission can be permanently deleted"
        );
        if let Some(OpenVault::Server(session)) = &mut self.opened {
            return session.delete_item(id);
        }
        let mut data = self.data()?;
        data.items.retain(|item| item.id != id);
        self.commit(data)
    }

    /// Reports whether Trash includes server items needing a fresh batch password proof.
    pub fn trash_requires_password(&self) -> bool {
        match &self.opened {
            Some(OpenVault::Server(session)) => session.trash_requires_password(),
            _ => false,
        }
    }

    pub fn trash_ids(&self) -> Result<Vec<String>> {
        let data = match self.opened.as_ref().context("Unlock the vault first")? {
            OpenVault::Local(opened) => &opened.data,
            OpenVault::Server(session) => &session.data,
        };
        Ok(data
            .items
            .iter()
            .filter(|item| item.trash)
            .map(|item| item.id.clone())
            .collect())
    }

    /// Deletes exactly the confirmed Trash snapshot with one local save or bulk request.
    pub fn empty_trash(&mut self, expected: &[String], password: &str) -> Result<()> {
        let actual = self.trash_ids()?;
        ensure!(!expected.is_empty(), "Trash is empty");
        let confirmed: std::collections::HashSet<_> = expected.iter().collect();
        ensure!(
            confirmed.len() == expected.len()
                && actual.len() == expected.len()
                && actual.iter().all(|id| confirmed.contains(id)),
            "Trash changed; review all items and confirm again"
        );
        if let Some(OpenVault::Server(session)) = &mut self.opened {
            return session.delete_items(expected, password);
        }
        let mut data = self.data()?;
        data.items.retain(|item| !confirmed.contains(&item.id));
        self.commit(data)
    }

    /// Soft-deletes or restores an item after checking the corresponding permission.
    pub fn toggle_trash(&mut self, id: &str) -> Result<()> {
        self.ensure_access(id)?;
        ensure!(
            self.can_change_trash(id),
            "This item's delete or restore permission is restricted"
        );
        let hide_secret = self.is_remote() && !self.can_reveal(id);
        let mut data = self.data()?;
        let item = data
            .items
            .iter_mut()
            .find(|item| item.id == id)
            .context("Item no longer exists")?;
        if hide_secret {
            zeroize::Zeroize::zeroize(&mut item.secret);
            zeroize::Zeroize::zeroize(&mut item.totp);
            item.totp = None;
            item.details = None;
        }
        item.trash = !item.trash;
        self.commit(data)
    }

    #[cfg(target_os = "windows")]
    fn check_shared_route(
        &self,
        request: &crate::shared_unlock_driver::Request,
    ) -> Result<SharedRoute> {
        request.validate(&self.path)?;
        if self
            .sessions
            .check_remote_identity(request.account().account(), request.account().subject())?
        {
            return Ok(SharedRoute::Background);
        }
        let target =
            crate::account_state::ActiveAccount::Saved(request.account().account().clone());
        match &self.opened {
            Some(OpenVault::Server(session))
                if &session.saved_account()? == request.account().account() =>
            {
                ensure!(
                    session
                        .shared_subject()
                        .is_none_or(|subject| subject == request.account().subject()),
                    "Shared action belongs to another account UUID"
                );
            }
            Some(_) => return Ok(SharedRoute::Background),
            None if self.selected.as_ref() != Some(&target) => return Ok(SharedRoute::Background),
            None => {}
        }
        ensure!(
            self.pending_login.is_none()
                && self.pending_device.is_none()
                && self.pending_password_change.is_none()
                && self.signup.is_none(),
            "Finish the current sign-in/setup before shared unlock"
        );
        if let Some(pending) = &self.pending_sso {
            ensure!(
                pending.shared_subject() == Some(request.account().subject())
                    && &pending.account()? == request.account().account(),
                "Shared action differs from the authenticated SSO route"
            );
        }
        Ok(SharedRoute::Foreground)
    }
    #[cfg(target_os = "windows")]
    pub(crate) fn receive_shared_unlock(
        &mut self,
        request: &crate::shared_unlock_driver::Request,
        key: &bitwarden_crypto::SymmetricCryptoKey,
    ) -> Result<crate::shared_unlock_driver::Effect> {
        use crate::shared_unlock_driver::Effect;
        let route = self.check_shared_route(request)?;
        let encoded = key.to_encoded();
        if self
            .sessions
            .matches_remote_key(request.account().account(), encoded.as_ref())?
        {
            return request.commit(|| -> Result<Effect> {
                ensure!(
                    self.sessions
                        .matches_remote_key(request.account().account(), encoded.as_ref())?,
                    "Inactive session expired; retry shared unlock"
                );
                Ok(Effect::Unchanged)
            })?;
        }
        if route == SharedRoute::Foreground
            && let Some(OpenVault::Server(current)) = &self.opened
        {
            ensure!(
                current.matches_shared_key(encoded.as_ref()),
                "Shared key differs from the open session; lock first"
            );
            return request.commit(|| Effect::Unchanged);
        }
        let account = request.account();
        self.check_inactive_account(&crate::account_state::ActiveAccount::Saved(
            account.account().clone(),
        ))?;
        let cached = (route == SharedRoute::Background || self.pending_sso.is_none())
            && crate::server_cache::has_shared_account(
                &self.path,
                &server::Endpoints::new(&account.account().address)?,
                &account.account().email,
            )?;
        let mut session = if cached {
            Box::new(server::Session::unlock_shared_cache(
                &self.path,
                &account.account().address,
                &account.account().email,
                account.subject(),
                encoded.as_ref(),
            )?)
        } else if let Some(pending) = self
            .pending_sso
            .as_mut()
            .filter(|_| route == SharedRoute::Foreground)
        {
            pending.shared_session(
                &self.path,
                account.subject(),
                zeroize::Zeroizing::new(encoded.as_ref().to_vec()),
            )?
        } else {
            let mut pending = crate::sso::Pending::resume(
                &self.path,
                &account.account().address,
                &account.account().email,
                &server::device_id()?,
                std::sync::Arc::default(),
            )?
            .context("Shared unlock needs a verified snapshot or authenticated SSO grant")?;
            pending.shared_session(
                &self.path,
                account.subject(),
                zeroize::Zeroizing::new(encoded.as_ref().to_vec()),
            )?
        };
        if !cached {
            self.check_shared_route(request)?;
            session.enable_cache(&self.path)?;
        }
        self.check_shared_route(request)?;
        // A retained SSO grant does not make a password-backed vault online-only.
        let online_account = (!session.has_offline_cache()).then(|| account.account().clone());
        let context = if route == SharedRoute::Background {
            session.shared_context().cloned()
        } else {
            None
        };
        let effect = request.commit(|| -> Result<Effect> {
            if route == SharedRoute::Background {
                self.sessions
                    .insert_remote(session, online_account, &self.path)?;
                return Ok(Effect::BackgroundChanged);
            }
            if self.is_open() {
                return Ok(Effect::Unchanged);
            }
            self.opened = Some(OpenVault::Server(session));
            if !cached {
                self.pending_sso = None;
                self.online_account = online_account;
            } else if self.online_account.as_ref() != Some(account.account()) {
                self.online_account = None;
            }
            Ok(Effect::Unlocked)
        })??;
        if matches!(effect, Effect::Unlocked) {
            self.remember_opened();
        } else if let Some(context) = context {
            let saved = server::device_id().and_then(|device| {
                crate::shared_unlock_account::save(
                    &self.path,
                    account.account(),
                    account.subject(),
                    &device,
                    &context,
                )
            });
            if let Err(error) = saved {
                self.add_preference_notice(&format!("Background account opened, but its sharing context could not be saved: {error:#}"));
            }
        }
        Ok(effect)
    }
    #[cfg(target_os = "windows")]
    pub(crate) fn receive_shared_lock(
        &mut self,
        request: &crate::shared_unlock_driver::Request,
    ) -> Result<crate::shared_unlock_driver::Effect> {
        use crate::shared_unlock_driver::Effect;
        if self.check_shared_route(request)? == SharedRoute::Background {
            return request.commit(|| {
                if self.sessions.lock_remote(request.account().account()) {
                    Effect::BackgroundChanged
                } else {
                    Effect::Unchanged
                }
            });
        }
        request.commit(|| {
            if !self.is_open() {
                return Effect::Unchanged;
            }
            self.lock();
            Effect::Locked
        })
    }
    /// Locks a session older than the account's persisted shared Lock, whose request was lost.
    #[cfg(target_os = "windows")]
    pub(crate) fn receive_shared_relock(
        &mut self,
        request: &crate::shared_unlock_driver::Request,
    ) -> Result<crate::shared_unlock_driver::Effect> {
        use crate::shared_unlock_driver::Effect;
        let account = request.account();
        let Some(at) = crate::shared_unlock_state::Store::new(
            &self.path,
            account.account(),
            account.subject(),
        )?
        .complete_state()?
        .last_manual_lock
        else {
            return Ok(Effect::Unchanged);
        };
        if self.sessions.opened_before(account.account(), at) {
            self.sessions.lock_remote(account.account());
            return Ok(Effect::BackgroundChanged);
        }
        if let Some(OpenVault::Server(session)) = &self.opened
            && &session.saved_account()? == account.account()
            && session.opened_at() < at
        {
            self.lock();
            return Ok(Effect::Locked);
        }
        Ok(Effect::Unchanged)
    }
    #[cfg(target_os = "windows")]
    pub(crate) fn receive_shared_suppression(
        &self,
        request: &crate::shared_unlock_driver::Request,
        duration: std::time::Duration,
    ) -> Result<crate::shared_unlock_driver::Effect> {
        if self.check_shared_route(request)? == SharedRoute::Background {
            let until = std::time::Instant::now()
                .checked_add(duration)
                .context("Invalid shared timeout suppression duration")?;
            return request.commit(|| {
                if self
                    .sessions
                    .suppress_remote(request.account().account(), until)
                {
                    crate::shared_unlock_driver::Effect::BackgroundChanged
                } else {
                    crate::shared_unlock_driver::Effect::Unchanged
                }
            });
        }
        ensure!(
            self.is_remote(),
            "Shared timeout suppression requires the matching open account"
        );
        std::time::Instant::now()
            .checked_add(duration)
            .context("Invalid shared timeout suppression duration")?;
        request.commit(|| crate::shared_unlock_driver::Effect::SuppressTimeout(duration))
    }
    /// Drops decrypted contents and tokens while retaining the local file lock.
    pub fn lock(&mut self) {
        self.close_login_request();
        self.close_account_page();
        self.cancel_signup();
        self.cancel_login();
        self.cancel_password_change();
        self.clear_search_cache();
        self.opened = None;
    }
}
