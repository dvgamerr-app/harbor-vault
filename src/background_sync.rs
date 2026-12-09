//! Desktop polling cadence and account revision decisions without network or clock access.
use std::time::Duration;

/// MessagingMain schedules one check every five minutes.
pub const CHECK_INTERVAL: Duration = Duration::from_secs(5 * 60);
const SYNC_INTERVAL_MILLIS: i128 = 6 * 60 * 60 * 1000;

/// A server revision can require a full read or invalidate the active account.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Revision {
    Unchanged,
    Changed,
    AccountDeleted,
}

/// Matches the desktop's six-hour check against its last successful sync time.
pub fn due(last_sync: Option<i64>, now: i64) -> bool {
    last_sync.is_none_or(|last| i128::from(now) - i128::from(last) >= SYNC_INTERVAL_MILLIS)
}

/// Compares the numeric account revision returned by the server with a saved sync time.
pub fn revision(revision: i64, last_sync: i64) -> Revision {
    if revision < 0 {
        Revision::AccountDeleted
    } else if revision <= last_sync {
        Revision::Unchanged
    } else {
        Revision::Changed
    }
}
