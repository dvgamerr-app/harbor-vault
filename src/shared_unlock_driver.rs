//! Native SDK callbacks with independent account permissions and guarded commands.
use crate::{
    desktop::DesktopVault,
    ipc,
    server::{Endpoints, SavedAccount},
    shared_unlock_account::{self, Account},
    shared_unlock_state,
    vault_transfer::TransferControl,
};
use anyhow::{Context, Result, ensure};
use bitwarden_core::UserId;
use bitwarden_crypto::SymmetricCryptoKey;
use bitwarden_ipc::Endpoint;
use bitwarden_shared_unlock::{PeerLockState, SharedUnlockClient, SharedUnlockDriver};
use bitwarden_threading::cancellation_token::CancellationToken;
use std::{
    collections::HashSet,
    fmt,
    path::{Path, PathBuf},
    sync::{Arc, Mutex},
    time::Duration,
};
use tokio::sync::{mpsc, oneshot, watch};

/// The current application feature decision; a stored snapshot alone cannot enable the driver.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FeatureGate {
    Disabled,
    Enabled,
}
/// Signing out removes an account's damaged sharing data.
pub(crate) const REPAIR: &str =
    "Its saved data is damaged. Sign out of the account, then sign in again";
/// Callback failures contain no key, received payload, or server response.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Failure {
    Closed,
    Busy,
    Account,
    Storage,
    Apply,
}
#[derive(Clone)]
struct Decision {
    account: SavedAccount,
    gate: FeatureGate,
    generation: u64,
}
#[derive(Default)]
struct Selection {
    decisions: Vec<Decision>,
    generation: u64,
}
impl Selection {
    fn decision(&self, account: &SavedAccount) -> Option<&Decision> {
        self.decisions
            .iter()
            .find(|entry| &entry.account == account)
    }
    fn accepts(&self, account: &SavedAccount, generation: u64) -> bool {
        self.decision(account).is_some_and(|entry| {
            entry.generation == generation && entry.gate == FeatureGate::Enabled
        })
    }
}
struct Inner {
    base: PathBuf,
    device: String,
    selection: Mutex<Selection>,
    commands: mpsc::Sender<Request>,
    failure: watch::Sender<Option<Failure>>,
    stop: ipc::Stop,
}
/// The actual pinned SDK driver. The application owns and consumes its command receiver.
#[derive(Clone)]
pub struct Driver(Arc<Inner>);

struct AccountLifetime {
    driver: Driver,
    account: SavedAccount,
    cancel: CancellationToken,
    io: Mutex<()>,
}
/// One SDK peer's account and cancellation boundary over the common guarded receiver.
#[derive(Clone)]
pub(crate) struct AccountDriver(Arc<AccountLifetime>);
impl AccountDriver {
    pub(crate) fn new(driver: Driver, account: SavedAccount) -> Self {
        Self(Arc::new(AccountLifetime {
            driver,
            account,
            cancel: CancellationToken::new(),
            io: Mutex::new(()),
        }))
    }
    pub(crate) fn cancellation(&self) -> CancellationToken {
        self.0.cancel.clone()
    }
    pub(crate) fn retire(&self) {
        let _io = self.0.io.lock().expect("account sharing IO lock poisoned");
        self.0.cancel.cancel();
    }
    fn while_active<T>(&self, read: impl FnOnce() -> Result<T>) -> Result<Option<T>> {
        let _io = self.0.io.lock().expect("account sharing IO lock poisoned");
        if self.0.cancel.is_cancelled() {
            return Ok(None);
        }
        read().map(Some)
    }
    fn account(&self, user: UserId) -> Result<Option<Account>> {
        Ok(self
            .0
            .driver
            .catalog()?
            .into_iter()
            .find_map(|(id, account)| {
                (id == user && account.account() == &self.0.account).then_some(account)
            }))
    }
    async fn enqueue(&self, user: UserId, operation: Operation) -> std::result::Result<(), ()> {
        if !matches!(self.while_active(|| self.account(user)), Ok(Some(Some(_)))) {
            if !self.0.cancel.is_cancelled() {
                self.0.driver.report(Failure::Account);
            }
            return Err(());
        }
        tokio::select! {
            biased;
            _=self.0.cancel.cancelled()=>Err(()),
            result=self.0.driver.enqueue(user,operation)=>result.map_err(|failure|{
                if !self.0.cancel.is_cancelled(){self.0.driver.report(failure);}
            }),
        }
    }
}

#[async_trait::async_trait]
impl SharedUnlockDriver for AccountDriver {
    async fn lock_user(&self, user: UserId) -> std::result::Result<(), ()> {
        self.enqueue(user, Operation::Lock).await
    }
    async fn unlock_user(
        &self,
        user: UserId,
        key: SymmetricCryptoKey,
    ) -> std::result::Result<(), ()> {
        self.enqueue(user, Operation::Unlock(key)).await
    }
    async fn list_users(&self) -> Vec<UserId> {
        match self.while_active(|| {
            Ok(self
                .0
                .driver
                .catalog()?
                .into_iter()
                .filter_map(|(id, account)| (account.account() == &self.0.account).then_some(id))
                .collect())
        }) {
            Ok(users) => users.unwrap_or_default(),
            Err(_) => {
                self.0.driver.fatal(Failure::Account);
                Vec::new()
            }
        }
    }
    async fn get_vault_url(&self, user: UserId) -> Option<String> {
        match self.while_active(|| Ok(self.account(user)?.map(|a| a.web_vault_url().to_owned()))) {
            Ok(url) => url.flatten(),
            Err(_) => {
                self.0.driver.report(Failure::Account);
                None
            }
        }
    }
    async fn suppress_vault_timeout(&self, user: UserId, duration: Duration) {
        let _ = self.enqueue(user, Operation::Suppress(duration)).await;
    }
    async fn on_peer_state(&self, _: UserId, _: PeerLockState) {}
    async fn set_last_manual_lock(&self, user: UserId, at: u64) {
        let saved = self.while_active(|| {
            if let Some(account) = self.account(user)? {
                shared_unlock_state::Store::new(
                    &self.0.driver.0.base,
                    account.account(),
                    account.subject(),
                )?
                .set_last_manual_lock(at)?;
            }
            Ok(())
        });
        if saved.is_err() {
            self.0.driver.fatal(Failure::Storage);
        }
    }
    async fn get_last_manual_lock(&self, user: UserId) -> Option<u64> {
        let read = self.while_active(|| {
            self.account(user)?
                .map(|account| {
                    Ok(shared_unlock_state::Store::new(
                        &self.0.driver.0.base,
                        account.account(),
                        account.subject(),
                    )?
                    .complete_state()?
                    .last_manual_lock)
                })
                .transpose()
        });
        match read {
            Ok(at) => at.flatten().flatten(),
            Err(_) => {
                self.0.driver.fatal(Failure::Storage);
                None
            }
        }
    }
    async fn discover_leader(&self) -> Option<Endpoint> {
        None
    }
}
impl fmt::Debug for Driver {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Driver")
            .field("closed", &self.0.stop.is_stopped())
            .finish_non_exhaustive()
    }
}
#[derive(Debug)]
pub enum Effect {
    Locked,
    Unlocked,
    Unchanged,
    BackgroundChanged,
    SuppressTimeout(Duration),
}
enum Operation {
    Lock,
    Unlock(SymmetricCryptoKey),
    Suppress(Duration),
    /// Re-applies a persisted Lock to a session which may have missed it.
    Relock,
}
/// An account/generation-bound SDK action; Debug deliberately omits the user key.
pub struct Request {
    driver: Driver,
    user: UserId,
    account: Account,
    generation: u64,
    operation: Operation,
    control: Arc<TransferControl>,
    reply: Option<oneshot::Sender<std::result::Result<(), Failure>>>,
}
impl fmt::Debug for Request {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Request")
            .field("subject", &self.account.subject())
            .field("generation", &self.generation)
            .finish_non_exhaustive()
    }
}
struct Pending(Arc<TransferControl>);
impl Drop for Pending {
    fn drop(&mut self) {
        self.0.cancel();
    }
}
impl Drop for Request {
    fn drop(&mut self) {
        self.control.cancel();
    }
}

impl Driver {
    /// Creates a bounded driver for an owned native host, initially without account permissions.
    /// # Errors
    /// Rejects relative storage paths and invalid device identifiers.
    pub fn new(
        base: PathBuf,
        device: String,
        stop: ipc::Stop,
    ) -> Result<(Self, mpsc::Receiver<Request>)> {
        ensure!(
            base.is_absolute(),
            "Shared-unlock vault path must be absolute"
        );
        crate::server::validate_identifier(&device)?;
        let (commands, received) = mpsc::channel(crate::native_messaging::CHANNEL_CAPACITY);
        let (failure, _) = watch::channel(None);
        Ok((
            Self(Arc::new(Inner {
                base,
                device,
                selection: Mutex::new(Selection::default()),
                commands,
                failure,
                stop,
            })),
            received,
        ))
    }
    /// Selects one account; the multi-account runtime uses [`Self::configure`] instead.
    /// # Errors
    /// Rejects non-canonical identity, closed hosts and exhausted generation counters.
    pub fn select(&self, account: Option<SavedAccount>, gate: FeatureGate) -> Result<()> {
        self.configure(
            &account
                .into_iter()
                .map(|account| (account, gate))
                .collect::<Vec<_>>(),
        )
    }
    /// Atomically replaces live account decisions, preserving unchanged accounts' queued requests.
    /// # Errors
    /// Rejects non-canonical/duplicate accounts, closed hosts and exhausted generation counters.
    pub fn configure(&self, accounts: &[(SavedAccount, FeatureGate)]) -> Result<()> {
        ensure!(!self.0.stop.is_stopped(), "Shared-unlock driver is closed");
        for (index, (account, _)) in accounts.iter().enumerate() {
            ensure!(
                SavedAccount::from_endpoints(&Endpoints::new(&account.address)?, &account.email)?
                    == *account,
                "Shared-unlock selection is not canonical"
            );
            ensure!(
                !accounts[..index].iter().any(|(old, _)| old == account),
                "Shared-unlock account decision is duplicated"
            );
        }
        let mut selection = self
            .0
            .selection
            .lock()
            .expect("shared unlock selection lock poisoned");
        ensure!(!self.0.stop.is_stopped(), "Shared-unlock driver is closed");
        let mut generation = selection.generation;
        let mut decisions = Vec::with_capacity(accounts.len());
        for (account, gate) in accounts {
            let entry = match selection.decision(account) {
                Some(entry) if entry.gate == *gate => entry.clone(),
                _ => {
                    generation = generation
                        .checked_add(1)
                        .context("Shared-unlock generation exhausted")?;
                    Decision {
                        account: account.clone(),
                        gate: *gate,
                        generation,
                    }
                }
            };
            decisions.push(entry);
        }
        selection.decisions = decisions;
        selection.generation = generation;
        Ok(())
    }
    /// Revokes queued actions for one bound account without changing its live gate.
    /// # Errors
    /// Rejects missing decisions, closed hosts and exhausted generation counters.
    pub(crate) fn invalidate_account(&self, account: &SavedAccount) -> Result<()> {
        let mut selection = self
            .0
            .selection
            .lock()
            .expect("shared unlock selection lock poisoned");
        ensure!(!self.is_closed(), "Shared-unlock driver is closed");
        let index = selection
            .decisions
            .iter()
            .position(|entry| &entry.account == account)
            .context("Shared-unlock account decision is missing")?;
        let generation = selection
            .generation
            .checked_add(1)
            .context("Shared-unlock generation exhausted")?;
        selection.generation = generation;
        selection.decisions[index].generation = generation;
        Ok(())
    }
    pub fn close(&self) {
        let _selection = self
            .0
            .selection
            .lock()
            .expect("shared unlock selection lock poisoned");
        self.0.stop.stop();
    }
    pub fn failures(&self) -> watch::Receiver<Option<Failure>> {
        self.0.failure.subscribe()
    }
    pub(crate) fn is_closed(&self) -> bool {
        self.0.stop.is_stopped()
    }
    fn report(&self, failure: Failure) {
        self.0.failure.send_if_modified(|current| {
            if self.0.stop.is_stopped() && current.is_some() {
                return false;
            }
            *current = Some(failure);
            true
        });
        if failure == Failure::Closed {
            self.close();
        }
    }
    fn fatal(&self, failure: Failure) {
        self.report(failure);
        self.close();
    }
    fn catalog(&self) -> Result<Vec<(UserId, Account)>> {
        ensure!(!self.0.stop.is_stopped(), "Shared-unlock driver is closed");
        // The account list reports unreadable records; they only leave their own account out.
        let (accounts, _) = shared_unlock_account::accounts(&self.0.base, &self.0.device)?;
        let accounts = accounts
            .into_iter()
            .map(|account| Ok((account.subject().parse()?, account)))
            .collect::<Result<Vec<(UserId, Account)>>>()?;
        // Peers name a user by UUID alone, so one that belongs to two servers is never shared.
        let mut seen = HashSet::new();
        let repeated: HashSet<_> = accounts
            .iter()
            .filter_map(|(id, _)| (!seen.insert(*id)).then_some(*id))
            .collect();
        Ok(accounts
            .into_iter()
            .filter(|(id, _)| !repeated.contains(id))
            .collect())
    }
    /// The user that this account shares as, or none without a logged-in record.
    /// # Errors
    /// Reports a damaged record and a UUID that belongs to several servers.
    pub(crate) fn user(&self, account: &SavedAccount) -> Result<Option<UserId>> {
        self.user_in(&mut None, account)
    }
    /// [`Self::user`] for a pass over several accounts. The first account that needs the catalog
    /// reads it into `known`, because every record in it costs a DPAPI call.
    pub(crate) fn user_in(
        &self,
        known: &mut Option<HashSet<UserId>>,
        account: &SavedAccount,
    ) -> Result<Option<UserId>> {
        let Some(context) =
            shared_unlock_account::load(&self.0.base, account, &self.0.device).context(REPAIR)?
        else {
            return Ok(None);
        };
        let id = context.subject().parse()?;
        let known = match known {
            Some(known) => known,
            None => known.insert(self.catalog()?.into_iter().map(|(id, _)| id).collect()),
        };
        ensure!(
            known.contains(&id),
            "Another server has an account with the same ID. Sign out of one of them"
        );
        Ok(Some(id))
    }
    fn account(&self, user: UserId) -> Result<Account> {
        self.catalog()?
            .into_iter()
            .find_map(|(id, account)| (id == user).then_some(account))
            .context("No logged-in shared-unlock account")
    }
    /// Computes destinations before peer start and whenever selection/config/settings change.
    /// Unusable settings or device metadata fail only their own account.
    /// # Errors
    /// Fails when the accounts cannot be listed.
    pub fn destinations(&self) -> Result<Vec<(UserId, Result<Vec<SharedUnlockClient>>)>> {
        let decisions = {
            let s = self
                .0
                .selection
                .lock()
                .expect("shared unlock selection lock poisoned");
            s.decisions.clone()
        };
        Ok(self
            .catalog()?
            .into_iter()
            .map(|(id, account)| {
                let enabled = decisions.iter().any(|entry| {
                    &entry.account == account.account() && entry.gate == FeatureGate::Enabled
                });
                let allowed = if enabled {
                    account.permits_live_sharing(&self.0.base, &self.0.device)
                } else {
                    Ok(false)
                };
                let clients = allowed.map(|allowed| {
                    if allowed {
                        vec![SharedUnlockClient::Browser]
                    } else {
                        Vec::new()
                    }
                });
                (id, clients)
            })
            .collect())
    }
    /// Persists a Lock while the account's record cannot be read, so that an older unlock from a
    /// browser never reopens the vault later.
    pub(crate) fn save_lock(&self, account: &SavedAccount, user: UserId, at: u64) -> Result<()> {
        shared_unlock_state::Store::new(&self.0.base, account, &user.to_string())?
            .set_last_manual_lock(at)
    }
    /// The account's persisted Lock time, or none without a logged-in record.
    pub(crate) fn persisted_lock(&self, account: &SavedAccount) -> Result<Option<u64>> {
        let Some(account) = shared_unlock_account::load(&self.0.base, account, &self.0.device)?
        else {
            return Ok(None);
        };
        Ok(
            shared_unlock_state::Store::new(&self.0.base, account.account(), account.subject())?
                .complete_state()?
                .last_manual_lock,
        )
    }
    /// Asks the application to lock a session older than the persisted Lock.
    pub(crate) async fn relock(&self, user: UserId) -> std::result::Result<(), Failure> {
        self.enqueue(user, Operation::Relock).await
    }
    async fn enqueue(
        &self,
        user: UserId,
        operation: Operation,
    ) -> std::result::Result<(), Failure> {
        if self.0.stop.is_stopped() {
            return Err(Failure::Closed);
        }
        let account = self.account(user).map_err(|_| Failure::Account)?;
        let generation = self
            .0
            .selection
            .lock()
            .expect("shared unlock selection lock poisoned")
            .decision(account.account())
            .map(|entry| entry.generation)
            .ok_or(Failure::Account)?;
        let control = Arc::new(TransferControl::default());
        let _pending = Pending(control.clone());
        let (reply, received) = oneshot::channel();
        let request = Request {
            driver: self.clone(),
            user,
            account,
            generation,
            operation,
            control,
            reply: Some(reply),
        };
        request
            .validate(&self.0.base)
            .map_err(|_| Failure::Account)?;
        self.0.commands.try_send(request).map_err(|e| match e {
            mpsc::error::TrySendError::Full(_) => Failure::Busy,
            mpsc::error::TrySendError::Closed(_) => Failure::Closed,
        })?;
        let mut stopped = self.0.stop.subscribe();
        tokio::select! {biased;
            _ = async {
                loop {
                    if *stopped.borrow_and_update() { break; }
                    if stopped.changed().await.is_err() { break; }
                }
            } => Err(Failure::Closed),
            result=received=>result.unwrap_or(Err(Failure::Closed)),
        }
    }
}
impl Request {
    pub(crate) fn account(&self) -> &Account {
        &self.account
    }
    pub(crate) fn is_abandoned(&self) -> bool {
        self.reply.as_ref().is_none_or(oneshot::Sender::is_closed)
    }
    pub(crate) fn validate(&self, base: &Path) -> Result<()> {
        self.control.check()?;
        ensure!(
            base == self.driver.0.base,
            "Shared action belongs to another vault path"
        );
        ensure!(
            !self.driver.0.stop.is_stopped(),
            "Shared-unlock driver is closed"
        );
        ensure!(
            !self.reply.as_ref().is_none_or(oneshot::Sender::is_closed),
            "Shared action was cancelled"
        );
        // Locking is safe without current live-sharing permission.
        if matches!(self.operation, Operation::Relock) {
            return Ok(());
        }
        {
            let current = self
                .driver
                .0
                .selection
                .lock()
                .expect("shared unlock selection lock poisoned");
            ensure!(
                current.accepts(self.account.account(), self.generation),
                "Shared-unlock selection/config changed"
            );
        }
        ensure!(
            self.driver.account(self.user)? == self.account,
            "Shared-unlock account changed"
        );
        ensure!(
            self.account
                .permits_live_sharing(base, &self.driver.0.device)?,
            "Shared-unlock participation is disabled"
        );
        Ok(())
    }
    pub(crate) fn commit<T>(&self, apply: impl FnOnce() -> T) -> Result<T> {
        self.validate(&self.driver.0.base)?;
        let current = self
            .driver
            .0
            .selection
            .lock()
            .expect("shared unlock selection lock poisoned");
        ensure!(
            !self.driver.0.stop.is_stopped()
                && current.accepts(self.account.account(), self.generation),
            "Shared-unlock selection/config changed before commit"
        );
        self.control.begin_commit()?;
        Ok(apply())
    }
    /// Applies a received action using Desktop/cache guards, without publishing a manual event.
    /// # Errors
    /// Returns identity, permission, cancellation, cache or current-session failures unchanged.
    pub fn apply(mut self, desktop: &mut DesktopVault) -> Result<Effect> {
        let result = self
            .validate(desktop.path())
            .and_then(|()| match &self.operation {
                Operation::Lock => desktop.receive_shared_lock(&self),
                Operation::Relock => desktop.receive_shared_relock(&self),
                Operation::Unlock(key) => desktop.receive_shared_unlock(&self, key),
                Operation::Suppress(duration) => {
                    desktop.receive_shared_suppression(&self, *duration)
                }
            });
        let ack = result.as_ref().map(|_| ()).map_err(|_| Failure::Apply);
        if result.is_err() {
            self.driver.report(Failure::Apply);
        }
        if let Some(reply) = self.reply.take() {
            let _ = reply.send(ack);
        }
        result
    }
}

#[async_trait::async_trait]
impl SharedUnlockDriver for Driver {
    async fn lock_user(&self, user: UserId) -> std::result::Result<(), ()> {
        self.enqueue(user, Operation::Lock)
            .await
            .map_err(|failure| {
                self.report(failure);
            })
    }
    async fn unlock_user(
        &self,
        user: UserId,
        key: SymmetricCryptoKey,
    ) -> std::result::Result<(), ()> {
        self.enqueue(user, Operation::Unlock(key))
            .await
            .map_err(|failure| {
                self.report(failure);
            })
    }
    async fn list_users(&self) -> Vec<UserId> {
        match self.catalog() {
            Ok(accounts) => accounts.into_iter().map(|(id, _)| id).collect(),
            Err(_) => {
                self.fatal(Failure::Account);
                Vec::new()
            }
        }
    }
    async fn get_vault_url(&self, user: UserId) -> Option<String> {
        match self.account(user) {
            Ok(a) => Some(a.web_vault_url().into()),
            Err(_) => {
                self.report(Failure::Account);
                None
            }
        }
    }
    async fn suppress_vault_timeout(&self, user: UserId, duration: Duration) {
        if let Err(failure) = self.enqueue(user, Operation::Suppress(duration)).await {
            self.report(failure);
        }
    }
    async fn on_peer_state(&self, _: UserId, _: PeerLockState) { /* The source Desktop driver intentionally has no peer-state consumer. */
    }
    async fn set_last_manual_lock(&self, user: UserId, at: u64) {
        let saved = (|| -> Result<()> {
            let account = self.account(user)?;
            shared_unlock_state::Store::new(&self.0.base, account.account(), account.subject())?
                .set_last_manual_lock(at)
        })();
        if saved.is_err() {
            self.fatal(Failure::Storage);
        }
    }
    async fn get_last_manual_lock(&self, user: UserId) -> Option<u64> {
        let read =
            (|| -> Result<Option<u64>> {
                let account = self.account(user)?;
                Ok(shared_unlock_state::Store::new(
                    &self.0.base,
                    account.account(),
                    account.subject(),
                )?
                .complete_state()?
                .last_manual_lock)
            })();
        match read {
            Ok(at) => at,
            Err(_) => {
                self.fatal(Failure::Storage);
                None
            }
        }
    }
    async fn discover_leader(&self) -> Option<Endpoint> {
        None
    }
}
