//! The UI-owned native runtime; only its controller crosses into application workers.
use crate::{
    ipc::{Host, LocalEndpoint},
    server::{self, SavedAccount},
    shared_unlock_driver::{AccountDriver, Driver, Failure, FeatureGate, REPAIR, Request},
};
use anyhow::{Context, Result, ensure};
use bitwarden_core::UserId;
use bitwarden_crypto::SymmetricCryptoKey;
use bitwarden_ipc::{
    IpcClient, IpcClientExt,
    discover::{DiscoverHandler, DiscoverResponse},
};
use bitwarden_shared_unlock::{DeviceEvent, SharedUnlockClient, SharedUnlockPeer};
use std::{
    fmt,
    path::{Path, PathBuf},
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
    },
    time::Duration,
};
use tokio::sync::{mpsc, watch};

const FEATURE: &str = "innovation-sprint-shared-unlock-part-2";
// The source desktop caps simultaneously logged-in accounts at five.
const MAX_ACCOUNTS: usize = 5;
/// Non-secret identity attached to an actual local session transition.
#[derive(Clone, Debug)]
pub struct Identity {
    pub(crate) account: SavedAccount,
    pub(crate) user: UserId,
}
impl Identity {
    pub fn account(&self) -> &SavedAccount {
        &self.account
    }
}
/// A local session's original user key; Debug omits key material.
pub struct Snapshot {
    pub(crate) identity: Identity,
    pub(crate) key: SymmetricCryptoKey,
    pub(crate) opened_at: u64,
}
impl Snapshot {
    pub fn identity(&self) -> Identity {
        self.identity.clone()
    }
    pub fn into_identity(self) -> Identity {
        self.identity
    }
}
impl fmt::Debug for Snapshot {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Snapshot")
            .field("identity", &self.identity)
            .finish_non_exhaustive()
    }
}
#[derive(Clone)]
struct AccountBinding {
    account: SavedAccount,
    revision: u64,
    config_revision: u64,
    user: Option<UserId>,
    paused: bool,
    feature: Option<bool>,
    config_error: Option<String>,
    /// Why this account's saved data keeps it from sharing.
    record_error: Option<String>,
    peer: Arc<AccountPeer>,
}
struct AccountPeer {
    driver: AccountDriver,
    peer: SharedUnlockPeer<AccountDriver>,
    started: AtomicBool,
    users: Mutex<Vec<UserId>>,
}
impl AccountPeer {
    fn known_user(&self) -> Option<UserId> {
        self.users
            .lock()
            .expect("account peer users lock poisoned")
            .first()
            .copied()
    }
    async fn start(&self) -> Result<()> {
        if !self.started.swap(true, Ordering::AcqRel) {
            self.peer.start(Some(self.driver.cancellation())).await?;
        }
        Ok(())
    }
    fn set_destinations(&self, user: UserId, destinations: Vec<SharedUnlockClient>) {
        let mut users = self.users.lock().expect("account peer users lock poisoned");
        if self.driver.cancellation().is_cancelled() {
            return;
        }
        if !users.contains(&user) {
            users.push(user);
        }
        self.peer.set_destinations(user, destinations);
    }
    fn retire(&self) {
        let users = self.users.lock().expect("account peer users lock poisoned");
        for user in &*users {
            self.peer.set_destinations(*user, Vec::new());
        }
        self.driver.retire();
    }
    fn pause(&self) {
        let users = self.users.lock().expect("account peer users lock poisoned");
        for user in &*users {
            self.peer.set_destinations(*user, Vec::new());
        }
    }
}
impl Drop for AccountPeer {
    fn drop(&mut self) {
        self.retire();
    }
}
struct Binding {
    revision: u64,
    foreground: Option<SavedAccount>,
    accounts: Vec<AccountBinding>,
    retired: Vec<SavedAccount>,
    /// Latest time per account up to which persisted Locks are known to be applied.
    settled: Vec<(SavedAccount, u64)>,
}
impl Binding {
    fn is_settled(&self, account: &SavedAccount, at: u64) -> bool {
        self.settled
            .iter()
            .any(|(known, settled)| known == account && *settled >= at)
    }
    /// Returns whether this advanced the account's settled time.
    fn settle(&mut self, account: &SavedAccount, at: u64) -> bool {
        if self.is_settled(account, at) {
            return false;
        }
        self.settled.retain(|(known, _)| known != account);
        self.settled.push((account.clone(), at));
        true
    }
    fn next_revision(&mut self) -> Result<u64> {
        self.revision = self
            .revision
            .checked_add(1)
            .context("Sharing revision exhausted")?;
        Ok(self.revision)
    }
}
enum Command {
    Refresh,
    Unlocked { revision: u64, snapshot: Snapshot },
    Locked { revision: u64, identity: Identity },
    Expired { revision: u64, identity: Identity },
}
struct ConfigResult {
    account: SavedAccount,
    revision: u64,
    config_revision: u64,
    result: Result<bool>,
}
struct Shared {
    driver: Driver,
    renderer: Arc<crate::ipc::NativeClient>,
    binding: Mutex<Binding>,
    peers: Mutex<Vec<(SavedAccount, Arc<AccountPeer>)>>,
    commands: mpsc::Sender<Command>,
    notice: watch::Sender<Option<String>>,
}
/// A cloneable controller. Suspending immediately revokes queued application actions/destinations.
#[derive(Clone)]
pub struct Control(Arc<Shared>);
impl fmt::Debug for Control {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Control").finish_non_exhaustive()
    }
}
impl Control {
    fn new_peer(&self, account: SavedAccount) -> Arc<AccountPeer> {
        let mut peers = self.0.peers.lock().expect("sharing peers lock poisoned");
        if let Some((_, peer)) = peers.iter().find(|(known, _)| *known == account) {
            return peer.clone();
        }
        let driver = AccountDriver::new(self.0.driver.clone(), account.clone());
        let peer = Arc::new(AccountPeer {
            peer: SharedUnlockPeer::create(driver.clone(), self.0.renderer.clone()),
            driver,
            started: AtomicBool::new(false),
            users: Mutex::new(Vec::new()),
        });
        peers.push((account, peer.clone()));
        peer
    }
    fn check_peer_capacity(&self, desired: &[SavedAccount]) -> Result<()> {
        let peers = self.0.peers.lock().expect("sharing peers lock poisoned");
        ensure!(
            peers.len()
                + desired
                    .iter()
                    .filter(|account| !peers.iter().any(|(known, _)| known == *account))
                    .count()
                <= MAX_ACCOUNTS,
            "At most five sharing account lifetimes may be retained"
        );
        Ok(())
    }
    fn retire_peer(&self, account: &SavedAccount) {
        let mut peers = self.0.peers.lock().expect("sharing peers lock poisoned");
        if let Some(index) = peers.iter().position(|(known, _)| known == account) {
            let (_, peer) = peers.remove(index);
            peer.retire();
        }
    }
    /// Removes one signed-out account's SDK key state without restarting other peers.
    /// Call before deleting its protected account/storage records.
    /// # Errors
    /// Reports an exhausted live revision or unavailable live controller queue.
    pub fn forget_account(&self, account: &SavedAccount) -> Result<()> {
        let mut binding = self
            .0
            .binding
            .lock()
            .expect("sharing controller lock poisoned");
        if !binding.retired.contains(account) {
            binding.retired.push(account.clone());
        }
        if self.0.driver.is_closed() {
            self.retire_peer(account);
            binding.accounts.retain(|entry| &entry.account != account);
            if binding.foreground.as_ref() == Some(account) {
                binding.foreground = None;
            }
            return Ok(());
        }
        let revision = binding
            .revision
            .checked_add(1)
            .context("Sharing revision exhausted")?;
        let accounts = binding
            .accounts
            .iter()
            .filter(|entry| &entry.account != account)
            .cloned()
            .collect::<Vec<_>>();
        self.configure_driver(&accounts)?;
        self.retire_peer(account);
        binding.revision = revision;
        binding.accounts = accounts;
        if binding.foreground.as_ref() == Some(account) {
            binding.foreground = None;
        }
        self.publish_config_errors(&binding);
        self.send(Command::Refresh)
    }
    fn configure_driver(&self, accounts: &[AccountBinding]) -> Result<()> {
        self.0.driver.configure(
            &accounts
                .iter()
                .map(|entry| {
                    (
                        entry.account.clone(),
                        if !entry.paused && entry.feature == Some(true) {
                            FeatureGate::Enabled
                        } else {
                            FeatureGate::Disabled
                        },
                    )
                })
                .collect::<Vec<_>>(),
        )
    }
    fn revoke_destinations(&self, binding: &Binding) {
        for entry in &binding.accounts {
            if (entry.paused || entry.feature != Some(true))
                && let Some(user) = entry.user
            {
                entry.peer.set_destinations(user, Vec::new());
            }
        }
    }
    fn send(&self, command: Command) -> Result<()> {
        if self.0.commands.try_send(command).is_err() {
            self.0.driver.close();
            anyhow::bail!("Shared unlock stopped because its controller queue is unavailable");
        }
        Ok(())
    }
    /// Suspends only the foreground account while its application worker owns Desktop.
    pub fn suspend(&self) -> Result<()> {
        let mut binding = self
            .0
            .binding
            .lock()
            .expect("sharing controller lock poisoned");
        let Some(index) = binding
            .accounts
            .iter()
            .position(|entry| Some(&entry.account) == binding.foreground.as_ref())
        else {
            return Ok(());
        };
        let revision = binding.next_revision()?;
        let entry = &mut binding.accounts[index];
        entry.revision = revision;
        entry.config_revision = revision;
        entry.paused = true;
        entry.feature = None;
        self.configure_driver(&binding.accounts)?;
        self.revoke_destinations(&binding);
        Ok(())
    }
    /// Binds one account for existing single-account callers.
    pub fn bind(&self, account: Option<SavedAccount>) -> Result<()> {
        self.bind_accounts(account, &[])
    }
    /// Keeps retained accounts eligible independently of foreground navigation.
    /// # Errors
    /// Rejects invalid/duplicate identities, more than five accounts or a closed runtime.
    pub fn bind_accounts(
        &self,
        foreground: Option<SavedAccount>,
        retained: &[SavedAccount],
    ) -> Result<()> {
        let mut desired = Vec::new();
        for account in retained {
            ensure!(
                !desired.contains(account),
                "Retained sharing account is duplicated"
            );
            desired.push(account.clone());
        }
        if let Some(account) = &foreground
            && !desired.contains(account)
        {
            desired.push(account.clone());
        }
        ensure!(
            desired.len() <= MAX_ACCOUNTS,
            "At most five sharing accounts may be bound"
        );
        for account in &desired {
            ensure!(
                SavedAccount::from_endpoints(
                    &server::Endpoints::new(&account.address)?,
                    &account.email
                )? == *account,
                "Sharing account is not canonical"
            );
        }
        {
            let mut binding = self
                .0
                .binding
                .lock()
                .expect("sharing controller lock poisoned");
            ensure!(
                !self.0.driver.is_closed(),
                "Shared-unlock runtime is closed"
            );
            desired.retain(|account| {
                !binding.retired.contains(account) || foreground.as_ref() == Some(account)
            });
            self.check_peer_capacity(&desired)?;
            if let Some(account) = &foreground {
                binding.retired.retain(|retired| retired != account);
            }
            let unchanged = binding.foreground == foreground
                && desired.len() == binding.accounts.len()
                && desired.iter().all(|account| {
                    binding
                        .accounts
                        .iter()
                        .any(|entry| &entry.account == account && !entry.paused)
                });
            if unchanged {
                return Ok(());
            }
            let mut accounts = Vec::with_capacity(desired.len());
            for account in desired {
                match binding
                    .accounts
                    .iter()
                    .find(|entry| entry.account == account)
                    .cloned()
                {
                    Some(entry) if !entry.paused => accounts.push(entry),
                    previous => {
                        let revision = binding.next_revision()?;
                        let peer = previous
                            .as_ref()
                            .map(|entry| entry.peer.clone())
                            .unwrap_or_else(|| self.new_peer(account.clone()));
                        let user = previous
                            .as_ref()
                            .and_then(|entry| entry.user)
                            .or_else(|| peer.known_user());
                        accounts.push(AccountBinding {
                            peer,
                            account,
                            revision,
                            config_revision: revision,
                            user,
                            paused: false,
                            feature: None,
                            config_error: None,
                            record_error: None,
                        });
                    }
                }
            }
            self.configure_driver(&accounts)?;
            for previous in &binding.accounts {
                if !accounts
                    .iter()
                    .any(|entry| entry.account == previous.account)
                {
                    previous.peer.pause();
                }
            }
            binding.accounts = accounts;
            binding.foreground = foreground;
            self.revoke_destinations(&binding);
            self.publish_config_errors(&binding);
        }
        self.send(Command::Refresh)
    }
    fn invalidate_config(&self) -> Result<()> {
        let mut binding = self
            .0
            .binding
            .lock()
            .expect("sharing controller lock poisoned");
        let revision = binding.next_revision()?;
        for entry in &mut binding.accounts {
            entry.config_revision = revision;
            entry.feature = None;
        }
        self.configure_driver(&binding.accounts)?;
        self.revoke_destinations(&binding);
        Ok(())
    }
    pub fn refresh(&self) -> Result<()> {
        self.invalidate_config()?;
        self.send(Command::Refresh)
    }
    /// Refreshes one account without invalidating other accounts' requests/configuration.
    /// # Errors
    /// Rejects accounts outside this runtime and closed runtimes.
    pub fn refresh_account(&self, account: &SavedAccount) -> Result<()> {
        {
            let mut binding = self
                .0
                .binding
                .lock()
                .expect("sharing controller lock poisoned");
            ensure!(
                !self.0.driver.is_closed(),
                "Shared-unlock runtime is closed"
            );
            let index = binding
                .accounts
                .iter()
                .position(|entry| &entry.account == account)
                .context("Sharing account is not bound")?;
            let revision = binding.next_revision()?;
            binding.accounts[index].config_revision = revision;
            binding.accounts[index].feature = None;
            self.configure_driver(&binding.accounts)?;
            self.revoke_destinations(&binding);
        }
        self.send(Command::Refresh)
    }
    fn transition(&self, identity: &Identity) -> Result<u64> {
        ensure!(
            SavedAccount::from_endpoints(
                &server::Endpoints::new(&identity.account.address)?,
                &identity.account.email
            )? == identity.account,
            "Sharing account is not canonical"
        );
        let mut binding = self
            .0
            .binding
            .lock()
            .expect("sharing controller lock poisoned");
        ensure!(
            !self.0.driver.is_closed(),
            "Shared-unlock runtime is closed"
        );
        let index = binding
            .accounts
            .iter()
            .position(|entry| entry.account == identity.account);
        self.check_peer_capacity(std::slice::from_ref(&identity.account))?;
        ensure!(
            index.is_some() || binding.accounts.len() < MAX_ACCOUNTS,
            "At most five sharing accounts may be bound"
        );
        let revision = binding.next_revision()?;
        let peer = match index {
            Some(index) if binding.accounts[index].user == Some(identity.user) => {
                binding.accounts[index].peer.clone()
            }
            Some(_) => {
                self.0.driver.invalidate_account(&identity.account)?;
                self.retire_peer(&identity.account);
                self.new_peer(identity.account.clone())
            }
            None => {
                let peer = self.new_peer(identity.account.clone());
                if peer.known_user().is_some_and(|user| user != identity.user) {
                    self.retire_peer(&identity.account);
                    self.new_peer(identity.account.clone())
                } else {
                    peer
                }
            }
        };
        let entry = AccountBinding {
            peer,
            account: identity.account.clone(),
            revision,
            config_revision: revision,
            user: Some(identity.user),
            paused: false,
            feature: None,
            config_error: None,
            record_error: None,
        };
        match index {
            Some(index) => binding.accounts[index] = entry,
            None => {
                binding.accounts.push(entry);
                if binding.foreground.is_none() {
                    binding.foreground = Some(identity.account.clone());
                }
            }
        }
        self.configure_driver(&binding.accounts)?;
        binding
            .retired
            .retain(|account| account != &identity.account);
        self.revoke_destinations(&binding);
        self.publish_config_errors(&binding);
        Ok(revision)
    }
    pub fn unlocked(&self, snapshot: Snapshot) -> Result<()> {
        let revision = self.transition(&snapshot.identity)?;
        self.0
            .binding
            .lock()
            .expect("sharing controller lock poisoned")
            .settle(&snapshot.identity.account, snapshot.opened_at);
        self.send(Command::Unlocked { revision, snapshot })
    }
    /// Publishes the specified account's Lock without changing the foreground account.
    pub fn locked(&self, identity: Option<Identity>) -> Result<()> {
        let identity = identity.or_else(|| {
            let binding = self
                .0
                .binding
                .lock()
                .expect("sharing controller lock poisoned");
            binding
                .accounts
                .iter()
                .find(|entry| Some(&entry.account) == binding.foreground.as_ref())
                .and_then(|entry| {
                    entry.user.map(|user| Identity {
                        account: entry.account.clone(),
                        user,
                    })
                })
        });
        match identity {
            Some(identity) => {
                let revision = self.transition(&identity)?;
                self.send(Command::Locked { revision, identity })
            }
            None => self.send(Command::Refresh),
        }
    }
    /// Announces expiry of an existing account without changing foreground or live config.
    /// Returns false when this binding has no authenticated sharing identity.
    /// # Errors
    /// Rejects missing bindings, closed runtimes, exhausted revisions or a full controller queue.
    pub fn expired(&self, account: &SavedAccount) -> Result<bool> {
        let mut binding = self
            .0
            .binding
            .lock()
            .expect("sharing controller lock poisoned");
        ensure!(
            !self.0.driver.is_closed(),
            "Shared-unlock runtime is closed"
        );
        let index = binding
            .accounts
            .iter()
            .position(|entry| &entry.account == account)
            .context("Expired sharing account is not bound")?;
        let Some(user) = binding.accounts[index].user else {
            return Ok(false);
        };
        let revision = binding
            .revision
            .checked_add(1)
            .context("Sharing revision exhausted")?;
        self.0.driver.invalidate_account(account)?;
        binding.revision = revision;
        binding.accounts[index].revision = revision;
        self.send(Command::Expired {
            revision,
            identity: Identity {
                account: account.clone(),
                user,
            },
        })?;
        Ok(true)
    }
    fn accounts(&self) -> Vec<AccountBinding> {
        self.0
            .binding
            .lock()
            .expect("sharing controller lock poisoned")
            .accounts
            .clone()
    }
    fn notify(&self, message: String) {
        self.0.notice.send_replace(Some(message));
    }
    fn publish_config_errors(&self, binding: &Binding) {
        // Accounts on one server fail together, so each server is named once.
        let mut errors = Vec::new();
        for entry in &binding.accounts {
            let text = if let Some(error) = &entry.record_error {
                format!(
                    "{}: Shared unlock is off for this account. {error}.",
                    entry.account.email
                )
            } else if let Some(error) = &entry.config_error {
                format!("{}: {error}", entry.account.address)
            } else {
                continue;
            };
            if !errors.contains(&text) {
                errors.push(text);
            }
        }
        self.0
            .notice
            .send_replace((!errors.is_empty()).then(|| errors.join("\n")));
    }
    fn reconcile(&self) -> Result<()> {
        let revision = {
            let binding = self
                .0
                .binding
                .lock()
                .expect("sharing controller lock poisoned");
            self.configure_driver(&binding.accounts)?;
            binding.revision
        };
        let destinations = self.0.driver.destinations();
        let mut known = None;
        let locks = self
            .accounts()
            .into_iter()
            .map(|entry| {
                let driver = &self.0.driver;
                let lock = driver
                    .user_in(&mut known, &entry.account)
                    .and_then(|_| driver.persisted_lock(&entry.account).context(REPAIR));
                (entry.account, lock)
            })
            .collect::<Vec<_>>();
        let mut binding = self
            .0
            .binding
            .lock()
            .expect("sharing controller lock poisoned");
        if binding.revision != revision {
            return Ok(());
        }
        let destinations = destinations?;
        let mut changed = false;
        for (account, lock) in locks {
            let Some(index) = binding
                .accounts
                .iter()
                .position(|entry| entry.account == account)
            else {
                continue;
            };
            let user = binding.accounts[index].user;
            let allowed = lock.and_then(|lock| {
                // Share nothing while a persisted Lock may not have reached the session.
                if lock.is_some_and(|at| !binding.is_settled(&account, at)) {
                    return Ok(Vec::new());
                }
                match destinations.iter().find(|(id, _)| Some(*id) == user) {
                    Some((_, Ok(allowed))) => Ok(allowed.clone()),
                    Some((_, Err(error))) => Err(anyhow::anyhow!("{REPAIR}: {error:#}")),
                    None => Ok(Vec::new()),
                }
            });
            // Damaged data stops this account only.
            let (allowed, error) = match allowed {
                Ok(allowed) => (allowed, None),
                Err(error) => (Vec::new(), Some(format!("{error:#}"))),
            };
            let entry = &mut binding.accounts[index];
            if let Some(user) = user {
                entry.peer.set_destinations(user, allowed);
            }
            if entry.record_error != error {
                entry.record_error = error;
                changed = true;
            }
        }
        if changed {
            self.publish_config_errors(&binding);
        }
        Ok(())
    }
    /// Announces a Lock, or only persists it while the account's saved data is damaged.
    async fn announce_lock(
        &self,
        revision: u64,
        identity: Identity,
        allow_paused: bool,
    ) -> Result<()> {
        if self.0.driver.user(&identity.account).is_err() {
            let at = server::now_millis();
            self.0
                .driver
                .save_lock(&identity.account, identity.user, at)?;
            return self.reconcile();
        }
        let event = DeviceEvent::ManualLock {
            user_id: identity.user,
        };
        self.announce(revision, identity, event, allow_paused).await
    }
    async fn announce(
        &self,
        revision: u64,
        identity: Identity,
        event: DeviceEvent,
        allow_paused: bool,
    ) -> Result<()> {
        if !allow_paused {
            self.reconcile()?;
        }
        let peer = self
            .accounts()
            .into_iter()
            .find(|entry| {
                entry.account == identity.account
                    && entry.revision == revision
                    && entry.user == Some(identity.user)
                    && (allow_paused || !entry.paused)
            })
            .map(|entry| entry.peer);
        if let Some(peer) = peer {
            peer.start().await?;
            peer.peer
                .handle_device_event(event)
                .await
                .map_err(|_| anyhow::anyhow!("Cannot announce the local account transition"))?;
        }
        Ok(())
    }
    /// Returns a persisted Lock time which the application has not yet confirmed.
    fn unsettled_lock(&self, account: &SavedAccount) -> Result<Option<u64>> {
        let lock = self.0.driver.persisted_lock(account)?;
        let binding = self
            .0
            .binding
            .lock()
            .expect("sharing controller lock poisoned");
        Ok(lock.filter(|at| !binding.is_settled(account, *at)))
    }
    /// Records an applied Lock and drops SDK key state which predates it.
    fn complete_relock(&self, account: &SavedAccount, at: u64) -> Result<()> {
        let mut binding = self
            .0
            .binding
            .lock()
            .expect("sharing controller lock poisoned");
        // A newer real unlock already superseded this Lock.
        if !binding.settle(account, at) {
            return Ok(());
        }
        // A replacement peer restores only the persisted Lock, never an earlier unlock key.
        self.retire_peer(account);
        if let Some(entry) = binding
            .accounts
            .iter_mut()
            .find(|entry| &entry.account == account)
        {
            entry.peer = self.new_peer(account.clone());
        }
        Ok(())
    }
    fn complete_config(
        &self,
        account: &SavedAccount,
        revision: u64,
        config_revision: u64,
        result: Result<bool>,
    ) -> Result<()> {
        let mut binding = self
            .0
            .binding
            .lock()
            .expect("sharing controller lock poisoned");
        let Some(entry) = binding.accounts.iter_mut().find(|entry| {
            &entry.account == account
                && entry.revision == revision
                && entry.config_revision == config_revision
                && !entry.paused
        }) else {
            return Ok(());
        };
        match result {
            Ok(enabled) => {
                entry.feature = Some(enabled);
                entry.config_error = None;
            }
            Err(error) => {
                entry.feature = Some(false);
                let offline = error
                    .downcast_ref::<reqwest::Error>()
                    .is_some_and(|cause| cause.is_connect() || cause.is_timeout());
                entry.config_error = Some(if offline {
                    "No response from the server, so shared unlock is off.".into()
                } else {
                    format!("Shared unlock configuration is unavailable: {error:#}")
                });
            }
        }
        self.publish_config_errors(&binding);
        self.configure_driver(&binding.accounts)?;
        Ok(())
    }
}

/// Owns the Tokio runtime/host and exposes the existing bounded driver request receiver.
pub struct Runtime {
    runtime: Option<tokio::runtime::Runtime>,
    host: Option<Host>,
    control: Control,
    requests: mpsc::Receiver<Request>,
    notice: watch::Receiver<Option<String>>,
}
impl fmt::Debug for Runtime {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Runtime").finish_non_exhaustive()
    }
}
impl Runtime {
    /// Starts on the UI or another blocking thread, without registering a browser host.
    /// # Errors
    /// Reports invalid context, owned pipe, protected account and SDK startup failures.
    pub fn start(base: PathBuf, scope: &Path) -> Result<Self> {
        ensure!(
            tokio::runtime::Handle::try_current().is_err(),
            "Start the sharing runtime outside a Tokio task"
        );
        // Browser IPC is mostly idle and does not need a worker per logical CPU.
        let runtime = tokio::runtime::Builder::new_multi_thread()
            .worker_threads(2)
            .enable_all()
            .build()?;
        let host = {
            let _entered = runtime.enter();
            Host::start(scope)?
        };
        let device = server::device_id()?;
        let (driver, requests) = Driver::new(base, device, host.stop_signal())?;
        let (commands, receiver) = mpsc::channel(crate::native_messaging::CHANNEL_CAPACITY);
        let (notice, notices) = watch::channel(None);
        let control = Control(Arc::new(Shared {
            driver,
            renderer: host.client(LocalEndpoint::Renderer),
            binding: Mutex::new(Binding {
                revision: 0,
                foreground: None,
                accounts: Vec::new(),
                retired: Vec::new(),
                settled: Vec::new(),
            }),
            peers: Mutex::new(Vec::new()),
            commands,
            notice,
        }));
        runtime.block_on(async {
            for local in [LocalEndpoint::Main, LocalEndpoint::Renderer] {
                let client = host.client(local);
                client.start(None).await?;
                client
                    .register_rpc_handler(DiscoverHandler::new(DiscoverResponse {
                        version: env!("CARGO_PKG_VERSION").into(),
                    }))
                    .await;
            }
            control.reconcile()?;
            Ok::<(), anyhow::Error>(())
        })?;
        let worker = control.clone();
        let stop = host.stop_signal();
        runtime.spawn(async move {
            if let Err(error) = run(worker.clone(), receiver, stop).await {
                worker.notify(format!("Shared unlock stopped: {error:#}"));
                worker.0.driver.close();
            }
        });
        Ok(Self {
            runtime: Some(runtime),
            host: Some(host),
            control,
            requests,
            notice: notices,
        })
    }
    pub fn control(&self) -> Control {
        self.control.clone()
    }
    pub fn try_request(&mut self) -> Option<Request> {
        std::iter::from_fn(|| self.requests.try_recv().ok()).find(|request| !request.is_abandoned())
    }
    pub fn take_notice(&mut self) -> Option<String> {
        if self.notice.has_changed().unwrap_or(false) {
            Some(self.notice.borrow_and_update().clone().unwrap_or_default())
        } else if self.is_stopped() {
            Some(match *self.control.0.driver.failures().borrow(){Some(Failure::Storage)=>"Shared unlock stopped because its saved state could not be read or written. Resolve the saved-state error before restarting sharing.".into(),_=>"Shared unlock stopped. Restart the app after resolving its account or connection error.".into()})
        } else {
            None
        }
    }
    pub fn is_stopped(&self) -> bool {
        self.host
            .as_ref()
            .is_none_or(|host| host.stop_signal().is_stopped())
    }
    pub fn close(mut self) -> Result<()> {
        self.finish()
    }
    fn finish(&mut self) -> Result<()> {
        self.control.0.driver.close();
        for (_, peer) in self
            .control
            .0
            .peers
            .lock()
            .expect("sharing peers lock poisoned")
            .drain(..)
        {
            peer.retire();
        }
        let result = match (self.runtime.as_ref(), self.host.take()) {
            (Some(runtime), Some(host)) => runtime.block_on(host.close()),
            _ => Ok(()),
        };
        if let Some(runtime) = self.runtime.take() {
            runtime.shutdown_background();
        }
        result
    }
}
impl Drop for Runtime {
    fn drop(&mut self) {
        if let Err(error) = self.finish() {
            eprintln!("Cannot close native sharing runtime: {error:#}");
        }
    }
}

fn feature(account: &SavedAccount) -> Result<bool> {
    let endpoints = server::Endpoints::new(&account.address)?;
    let response = server::Session::client()?
        .get(format!("{}/config", endpoints.api))
        .send()
        .context("Cannot refresh shared-unlock configuration")?;
    if matches!(
        response.status(),
        reqwest::StatusCode::NOT_FOUND | reqwest::StatusCode::METHOD_NOT_ALLOWED
    ) {
        return Ok(false);
    }
    let body = server::response(response)?;
    let flag = &crate::password_prelogin::property(&body, "FeatureStates")[FEATURE];
    ensure!(
        flag.is_null() || flag.is_boolean(),
        "Invalid live shared-unlock feature flag"
    );
    Ok(flag.as_bool() == Some(true))
}
async fn run(
    control: Control,
    mut commands: mpsc::Receiver<Command>,
    stop: crate::ipc::Stop,
) -> Result<()> {
    let mut stopped = stop.subscribe();
    let mut fetching = tokio::task::JoinSet::<ConfigResult>::new();
    let mut fetching_accounts = Vec::new();
    let mut relocking = tokio::task::JoinSet::new();
    let mut relocking_accounts = Vec::new();
    let mut config = tokio::time::interval(Duration::from_secs(30));
    let mut settings = tokio::time::interval(Duration::from_secs(1));
    loop {
        let result: Result<()> = tokio::select! {
            _=async {loop{if *stopped.borrow_and_update(){break;}
                if stopped.changed().await.is_err(){break;}}}=>{let failure=*control.0.driver.failures().borrow();if let Some(failure)=failure{control.notify(match failure{Failure::Storage=>"Shared unlock stopped because its saved state could not be read or written. Resolve the saved-state error before restarting sharing.".into(),_=>"Shared unlock stopped. Restart the app after resolving its account or connection error.".into()});}break;},
            command=commands.recv()=>match command {
                None=>break,
                Some(Command::Refresh)=>control.reconcile(),
                // A Lock newer than this session must never be overwritten by its key.
                Some(Command::Unlocked{revision,snapshot})=>match control.0.driver.persisted_lock(&snapshot.identity.account){
                    Ok(lock) if lock.is_some_and(|at|at>snapshot.opened_at)=>control.reconcile(),
                    Ok(_)=>{let event=DeviceEvent::ManualUnlock{user_id:snapshot.identity.user,user_key:snapshot.key};control.announce(revision,snapshot.identity,event,false).await}
                    // Reports the damaged data and shares nothing of this account.
                    Err(_)=>control.reconcile(),
                },
                Some(Command::Locked{revision,identity})=>control.announce_lock(revision,identity,false).await,
                Some(Command::Expired{revision,identity})=>control.announce_lock(revision,identity,true).await,
            },
            _=config.tick()=>{control.invalidate_config()?;control.reconcile()},
            _=settings.tick()=>control.reconcile(),
            loaded=fetching.join_next(),if !fetching.is_empty()=>{
                let ConfigResult {account,revision,config_revision,result}=loaded.context("Configuration task disappeared")?.context("Shared-unlock configuration worker stopped")?;
                fetching_accounts.retain(|key| key != &(account.clone(),revision,config_revision));
                control.complete_config(&account,revision,config_revision,result)?;
                control.reconcile()
            },
            relocked=relocking.join_next(),if !relocking.is_empty()=>{
                let (account,at,result):(SavedAccount,u64,std::result::Result<(),Failure>)=relocked.context("Lock task disappeared")?.context("Shared-unlock Lock worker stopped")?;
                relocking_accounts.retain(|known| known != &account);
                // An unapplied request stays unsettled and is retried below.
                if result.is_ok(){control.complete_relock(&account,at)?;}
                control.reconcile()
            }
        };
        if let Err(error) = result {
            control.notify(format!("Shared unlock stopped: {error:#}"));
            control.0.driver.close();
            break;
        }
        let mut known = None;
        for entry in control.accounts() {
            // An account whose data is damaged has no user to share; `reconcile` reports it.
            let user = control
                .0
                .driver
                .user_in(&mut known, &entry.account)
                .unwrap_or(None);
            {
                let mut binding = control
                    .0
                    .binding
                    .lock()
                    .expect("sharing controller lock poisoned");
                if let Some(index) = binding.accounts.iter().position(|current| {
                    current.account == entry.account && current.revision == entry.revision
                }) && binding.accounts[index].user != user
                {
                    let revision = binding.next_revision()?;
                    control.0.driver.invalidate_account(&entry.account)?;
                    let current = &mut binding.accounts[index];
                    control.retire_peer(&entry.account);
                    current.peer = control.new_peer(entry.account.clone());
                    current.user = user;
                    current.revision = revision;
                    current.config_revision = revision;
                    current.feature = None;
                    control.configure_driver(&binding.accounts)?;
                }
            }
            entry.peer.start().await?;
            if let Some(user) = entry.user
                && !relocking_accounts.contains(&entry.account)
                && let Ok(Some(at)) = control.unsettled_lock(&entry.account)
            {
                relocking_accounts.push(entry.account.clone());
                let (driver, account) = (control.0.driver.clone(), entry.account.clone());
                relocking.spawn(async move {
                    let result = driver.relock(user).await;
                    (account, at, result)
                });
            }
            let key = (entry.account.clone(), entry.revision, entry.config_revision);
            if fetching.len() < MAX_ACCOUNTS
                && !entry.paused
                && entry.feature.is_none()
                && !fetching_accounts.contains(&key)
            {
                fetching_accounts.push(key);
                fetching.spawn_blocking(move || {
                    let result = feature(&entry.account);
                    ConfigResult {
                        account: entry.account,
                        revision: entry.revision,
                        config_revision: entry.config_revision,
                        result,
                    }
                });
            }
        }
    }
    fetching.abort_all();
    relocking.abort_all();
    Ok(())
}
