//! Session timeout values, portable account preferences and the maximum timeout policy.
use crate::{
    account_state::{self, ActiveAccount},
    organizations::{Organization, Status},
    password_prelogin::property,
    system_events::SystemEvent,
};
use anyhow::{Context, Result, ensure};
use bitwarden_api_api::models::PolicyType;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::{collections::BTreeMap, fs, io::Read, path::Path, time::Duration};

const MAX_BYTES: usize = 65536;
/// Numeric choices; the Windows desktop source offers no "Immediately".
pub const PRESETS: [(u64, &str); 6] = [
    (1, "1 minute"),
    (5, "5 minutes"),
    (15, "15 minutes"),
    (30, "30 minutes"),
    (60, "1 hour"),
    (240, "4 hours"),
];
/// Non-numeric choices in source order.
const EVENTS: [Timeout; 5] = [
    Timeout::OnIdle,
    Timeout::OnSleep,
    Timeout::OnLocked,
    Timeout::OnRestart,
    Timeout::Never,
];

/// When an unlocked session times out.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "Wire", into = "Wire")]
pub enum Timeout {
    /// Idle time in this application. Zero only survives from older settings.
    Minutes(u64),
    /// The operating system reports the user as idle.
    OnIdle,
    /// The system suspends.
    OnSleep,
    /// The operating system session locks.
    OnLocked,
    /// Only when the application restarts.
    OnRestart,
    /// No automatic timeout.
    Never,
}
#[derive(Serialize, Deserialize)]
#[serde(untagged)]
enum Wire {
    Minutes(u64),
    Name(String),
}
impl TryFrom<Wire> for Timeout {
    type Error = anyhow::Error;
    fn try_from(wire: Wire) -> Result<Self> {
        Ok(match wire {
            Wire::Minutes(minutes) => Self::try_from(minutes)?,
            Wire::Name(name) => match name.as_str() {
                "onIdle" => Self::OnIdle,
                "onSleep" => Self::OnSleep,
                "onLocked" => Self::OnLocked,
                "onRestart" => Self::OnRestart,
                "never" => Self::Never,
                _ => anyhow::bail!("Unknown session timeout"),
            },
        })
    }
}
impl From<Timeout> for Wire {
    fn from(value: Timeout) -> Self {
        Self::Name(
            match value {
                Timeout::Minutes(minutes) => return Self::Minutes(minutes),
                Timeout::OnIdle => "onIdle",
                Timeout::OnSleep => "onSleep",
                Timeout::OnLocked => "onLocked",
                Timeout::OnRestart => "onRestart",
                Timeout::Never => "never",
            }
            .into(),
        )
    }
}
impl Default for Timeout {
    /// The fallback that needs neither readable settings nor system events.
    fn default() -> Self {
        Self::Minutes(5)
    }
}
impl TryFrom<u64> for Timeout {
    type Error = anyhow::Error;
    fn try_from(minutes: u64) -> Result<Self> {
        ensure!(
            minutes.checked_mul(60).is_some(),
            "Session timeout is too large"
        );
        Ok(Self::Minutes(minutes))
    }
}
/// Minutes of a numeric timeout; `u64::MAX` (never a valid value) otherwise.
impl From<Timeout> for u64 {
    fn from(value: Timeout) -> Self {
        match value {
            Timeout::Minutes(minutes) => minutes,
            _ => u64::MAX,
        }
    }
}
impl Timeout {
    /// # Errors
    /// Rejects non-numbers, minutes above 59, zero and overflowing totals.
    pub fn custom(hours: &str, minutes: &str) -> Result<Self> {
        let hours = hours
            .trim()
            .parse::<u64>()
            .context("Hours must be a nonnegative whole number")?;
        let minutes = minutes
            .trim()
            .parse::<u64>()
            .context("Minutes must be a whole number from 0 to 59")?;
        ensure!(minutes <= 59, "Minutes must be from 0 to 59");
        let total = hours
            .checked_mul(60)
            .and_then(|hours| hours.checked_add(minutes))
            .context("Session timeout is too large")?;
        ensure!(total > 0, "Custom timeout must be at least 1 minute");
        Self::try_from(total)
    }
    /// Hours and minutes of a numeric timeout; zeros otherwise.
    pub fn parts(self) -> (u64, u64) {
        match self {
            Self::Minutes(total) => (total / 60, total % 60),
            _ => (0, 0),
        }
    }
    /// Display text of the choice.
    pub fn label(self) -> String {
        match self {
            Self::Minutes(0) => "Immediately".into(),
            Self::Minutes(value) => PRESETS
                .iter()
                .find(|(preset, _)| *preset == value)
                .map_or_else(
                    || format!("{} h {} min", value / 60, value % 60),
                    |(_, label)| (*label).into(),
                ),
            Self::OnIdle => "On system idle".into(),
            Self::OnSleep => "On sleep".into(),
            Self::OnLocked => "On system lock".into(),
            Self::OnRestart => "On restart".into(),
            Self::Never => "Never".into(),
        }
    }
    /// Idle-timer expiry. Only numeric timeouts expire this way.
    pub fn expired(self, idle: Duration, focused: bool) -> bool {
        matches!(self, Self::Minutes(minutes) if !focused && idle >= Duration::from_secs(minutes * 60))
    }
    /// Whether this operating system event times the session out.
    pub fn triggered_by(self, event: SystemEvent) -> bool {
        matches!(
            (self, event),
            (Self::OnIdle, SystemEvent::Idle)
                | (Self::OnSleep, SystemEvent::Suspended)
                | (Self::OnLocked, SystemEvent::Locked)
        )
    }
}

/// What a timeout does.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum TimeoutAction {
    #[default]
    Lock,
    /// Forget the saved account on this device.
    LogOut,
}

/// One account's own choice, before any organization policy.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Preference {
    pub timeout: Timeout,
    pub action: TimeoutAction,
}
impl Default for Preference {
    /// For an account that never chose; [`clamp`] replaces it where the system cannot report idle.
    fn default() -> Self {
        Self {
            timeout: Timeout::OnIdle,
            action: TimeoutAction::default(),
        }
    }
}

/// Kind of maximum set by an organization.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub enum Rule {
    Immediately,
    Custom { minutes: u64 },
    OnSystemLock,
    OnAppRestart,
    Never,
}

/// The applicable maximum session timeout policy retained from Sync.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Policy {
    pub organization: String,
    pub rule: Rule,
    pub action: Option<TimeoutAction>,
}
impl Policy {
    /// The first enabled policy of an organization that enforces it on this user (owners are
    /// exempt). Unreadable data or an unknown type enforces the strictest rule.
    pub(crate) fn from_sync(
        sync: &Value,
        organizations: &BTreeMap<String, Organization>,
    ) -> Option<Self> {
        let enforced = |org: &Organization| {
            org.enabled
                && org.use_policies == Some(true)
                && matches!(org.status, Some(Status::Accepted | Status::Confirmed))
                && !org.is_owner()
        };
        let strictest = || {
            let (id, _) = organizations.iter().find(|(_, org)| enforced(org))?;
            Some(Self {
                organization: id.clone(),
                rule: Rule::Immediately,
                action: None,
            })
        };
        let Some(rows) = crate::restrictions::policies(sync) else {
            return strictest();
        };
        for row in rows {
            if property(row, "Enabled").as_bool() != Some(true)
                || property(row, "Type").as_i64() != Some(PolicyType::MaximumVaultTimeout.as_i64())
            {
                continue;
            }
            let Some(owner) = property(row, "OrganizationId")
                .as_str()
                .and_then(|id| id.parse::<bitwarden_core::OrganizationId>().ok())
                .map(|id| id.to_string())
            else {
                return strictest();
            };
            if !organizations.get(&owner).is_some_and(enforced) {
                continue;
            }
            let data = property(row, "Data");
            // The policy is on without a limit, so another organization's may still apply.
            if data.is_null() {
                continue;
            }
            let custom = || {
                property(data, "Minutes")
                    .as_u64()
                    .map_or(Rule::Immediately, |minutes| Rule::Custom { minutes })
            };
            let kind = property(data, "Type");
            let rule = match kind.as_str() {
                None if kind.is_null() => custom(),
                Some("custom") => custom(),
                Some("onSystemLock") => Rule::OnSystemLock,
                Some("onAppRestart") => Rule::OnAppRestart,
                Some("never") => Rule::Never,
                _ => Rule::Immediately,
            };
            let action = match property(data, "Action").as_str() {
                Some("lock") => Some(TimeoutAction::Lock),
                Some("logOut") => Some(TimeoutAction::LogOut),
                _ => None,
            };
            return Some(Self {
                organization: owner,
                rule,
                action,
            });
        }
        None
    }
}

/// The timeout that applies: the user's choice capped by policy, then made available here.
pub fn clamp(timeout: Timeout, policy: Option<&Policy>) -> Timeout {
    use Timeout::{Minutes, Never, OnIdle, OnLocked, OnRestart, OnSleep};
    // No longer offered, but an older choice to lock immediately must not be relaxed.
    if timeout == Minutes(0) {
        return timeout;
    }
    let capped = match policy.map(|policy| policy.rule) {
        None | Some(Rule::Never) => timeout,
        Some(Rule::Immediately) => Minutes(0),
        Some(Rule::Custom { minutes }) => match timeout {
            Minutes(own) => Minutes(own.min(minutes)),
            _ => Minutes(minutes.min(u64::MAX / 60)),
        },
        Some(Rule::OnSystemLock) => match timeout {
            Minutes(_) => timeout,
            _ => OnLocked,
        },
        // Every other choice ends the session sooner than a restart does.
        Some(Rule::OnAppRestart) => match timeout {
            Never => OnRestart,
            _ => timeout,
        },
    };
    match capped {
        Minutes(0) => Minutes(1),
        // Without system events these could never fire.
        OnIdle | OnSleep | OnLocked if !cfg!(windows) => Timeout::default(),
        _ => capped,
    }
}

/// Current settings of one account and what a UI may offer.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Effective {
    pub timeout: Timeout,
    pub action: TimeoutAction,
    /// Fixed choices in display order.
    pub timeouts: Vec<Timeout>,
    /// Whether a custom hours/minutes entry is offered.
    pub custom_allowed: bool,
    /// Largest custom entry, when the organization sets one.
    pub custom_max_minutes: Option<u64>,
    pub actions: Vec<TimeoutAction>,
    /// An organization policy applies to this account.
    pub managed: bool,
}

/// Applies policy to a saved choice. `can_log_out` is false for the local vault.
pub fn effective(saved: Preference, policy: Option<&Policy>, can_log_out: bool) -> Effective {
    let rule = policy.map(|policy| policy.rule);
    let timeouts = PRESETS
        .iter()
        .map(|(minutes, _)| Timeout::Minutes(*minutes))
        .chain(EVENTS)
        .filter(|&choice| {
            let numeric = matches!(choice, Timeout::Minutes(_));
            let event = matches!(
                choice,
                Timeout::OnIdle | Timeout::OnSleep | Timeout::OnLocked
            );
            (cfg!(windows) || !event)
                && match rule {
                    None | Some(Rule::Never) => true,
                    Some(Rule::Immediately) => choice == Timeout::Minutes(1),
                    Some(Rule::Custom { minutes }) => {
                        matches!(choice, Timeout::Minutes(own) if own <= minutes)
                    }
                    Some(Rule::OnSystemLock) => numeric || choice == Timeout::OnLocked,
                    Some(Rule::OnAppRestart) => choice != Timeout::Never,
                }
        })
        .collect();
    let actions = match policy.and_then(|policy| policy.action) {
        _ if !can_log_out => vec![TimeoutAction::Lock],
        Some(action) => vec![action],
        None => vec![TimeoutAction::Lock, TimeoutAction::LogOut],
    };
    Effective {
        timeout: clamp(saved.timeout, policy),
        action: if actions.contains(&saved.action) {
            saved.action
        } else {
            actions[0]
        },
        timeouts,
        custom_allowed: rule != Some(Rule::Immediately),
        custom_max_minutes: match rule {
            Some(Rule::Custom { minutes }) => Some(minutes),
            _ => None,
        },
        actions,
        managed: policy.is_some(),
    }
}

impl Effective {
    /// # Errors
    /// Rejects a timeout or action that is not offered to this account.
    pub fn permit(&self, choice: Preference) -> Result<()> {
        let custom = self.custom_allowed
            && matches!(choice.timeout, Timeout::Minutes(minutes)
                if minutes > 0 && self.custom_max_minutes.is_none_or(|max| minutes <= max));
        ensure!(
            custom || self.timeouts.contains(&choice.timeout),
            "This session timeout is not allowed for this account"
        );
        ensure!(
            self.actions.contains(&choice.action),
            "This session timeout action is not allowed for this account"
        );
        Ok(())
    }
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Entry {
    account: ActiveAccount,
    timeout: Timeout,
    #[serde(default, skip_serializing_if = "is_lock")]
    action: TimeoutAction,
}
fn is_lock(action: &TimeoutAction) -> bool {
    *action == TimeoutAction::Lock
}
/// Version 1 holds only minutes; 2 adds named timeouts and the action.
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Preferences {
    version: u32,
    accounts: Vec<Entry>,
}
impl Preferences {
    fn required_version(&self) -> u32 {
        if self.accounts.iter().all(|entry| {
            matches!(entry.timeout, Timeout::Minutes(_)) && entry.action == TimeoutAction::Lock
        }) {
            1
        } else {
            2
        }
    }
}

fn read(base: &Path) -> Result<Preferences> {
    let file = match fs::File::open(base.with_extension("session-settings")) {
        Ok(file) => file,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            return Ok(Preferences {
                version: 1,
                accounts: Vec::new(),
            });
        }
        Err(error) => return Err(error.into()),
    };
    let mut bytes = Vec::new();
    file.take(MAX_BYTES as u64 + 1).read_to_end(&mut bytes)?;
    ensure!(
        bytes.len() <= MAX_BYTES,
        "Session settings exceed their size limit"
    );
    let preferences: Preferences =
        serde_json::from_slice(&bytes).context("Invalid session settings")?;
    ensure!(
        matches!(preferences.version, 1 | 2)
            && preferences.required_version() <= preferences.version,
        "Unsupported session settings version"
    );
    for (index, entry) in preferences.accounts.iter().enumerate() {
        ensure!(
            account_state::normalize(&entry.account)? == entry.account,
            "Session account identity is not canonical"
        );
        ensure!(
            !preferences.accounts[..index]
                .iter()
                .any(|old| old.account == entry.account),
            "Duplicate session account settings"
        );
    }
    Ok(preferences)
}
/// The saved choice, or the default for an account without one. Under a maximum-timeout policy
/// that default is the timer, because [`clamp`] would turn waiting for idle into a later lock.
///
/// # Errors
/// Rejects an invalid account identity or unreadable settings.
pub fn load_preference(
    base: &Path,
    account: &ActiveAccount,
    policy: Option<&Policy>,
) -> Result<Preference> {
    let account = account_state::normalize(account)?;
    Ok(read(base)?
        .accounts
        .into_iter()
        .find(|entry| entry.account == account)
        .map_or_else(
            || {
                let mut preference = Preference::default();
                if policy.is_some_and(|policy| policy.rule != Rule::Never) {
                    preference.timeout = Timeout::default();
                }
                preference
            },
            |entry| Preference {
                timeout: entry.timeout,
                action: entry.action,
            },
        ))
}
/// Writes only when the account's saved choice changes.
///
/// # Errors
/// Keeps the previous file when it is invalid or cannot be replaced.
pub fn save_preference(base: &Path, account: &ActiveAccount, choice: Preference) -> Result<()> {
    let account = account_state::normalize(account)?;
    let mut preferences = read(base).context("Previous session settings retained")?;
    let Preference { timeout, action } = choice;
    match preferences
        .accounts
        .iter_mut()
        .find(|entry| entry.account == account)
    {
        Some(entry) if entry.timeout == timeout && entry.action == action => return Ok(()),
        Some(entry) => {
            entry.timeout = timeout;
            entry.action = action;
        }
        None => preferences.accounts.push(Entry {
            account,
            timeout,
            action,
        }),
    }
    preferences.version = preferences.required_version();
    let bytes = serde_json::to_vec(&preferences)?;
    ensure!(
        bytes.len() <= MAX_BYTES,
        "Session settings exceed their size limit"
    );
    let path = base.with_extension("session-settings");
    let pending = base.with_extension("session-settings.pending");
    crate::atomic_file::replace(&pending, &path, &bytes)
        .context("Cannot replace session settings; previous data retained")?;
    Ok(())
}
/// The saved timeout, before policy.
///
/// # Errors
/// As [`load_preference`].
pub fn load(base: &Path, account: &ActiveAccount) -> Result<Timeout> {
    Ok(load_preference(base, account, None)?.timeout)
}
/// Changes only the timeout.
///
/// # Errors
/// As [`save_preference`].
pub fn save(base: &Path, account: &ActiveAccount, timeout: Timeout) -> Result<()> {
    let action = load_preference(base, account, None)
        .context("Previous session settings retained")?
        .action;
    save_preference(base, account, Preference { timeout, action })
}
