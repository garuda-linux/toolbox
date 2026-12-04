//! Asks the root helper which accounts have a locked password. Only the
//! helper may read `/etc/shadow`, and it answers flags, never hashes.
//! Polkit lets an active session run `read` without a password.

#[cfg(test)]
mod tests;

use core::time::Duration;
use std::collections::BTreeMap;
use std::fmt;
use std::sync::Arc;

use toolbox_exec::{Environment, Policy, capture};
use toolbox_plan::protocol::{ReadKind, decode};
use toolbox_plan::{ShadowLocks, Toggle, UserName};

use crate::HelperReads;
use crate::pkexec::{self, HelperError, HelperRun, Refusal};

/// One flag per account. Far more than any system has, far less than a
/// helper gone wrong could print.
const MAX_ANSWER_BYTES: usize = 1 << 20;

/// Polkit lets an active session read without a dialog, so the helper
/// answers within a moment. One that hangs must not hold the Users page.
const LOCKS_DEADLINE: Duration = Duration::from_secs(60);

/// Answers which accounts are locked. Blocks, so call it off the GUI
/// thread.
pub trait LockSource: Send + Sync {
    /// # Errors
    ///
    /// Why the flags are not known.
    fn locks(&self) -> Result<BTreeMap<UserName, Toggle>, LockError>;
}

#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum LockError {
    #[error("the helper did not run: {0}")]
    Refused(Refusal),
    #[error("the helper brought no answer")]
    Failed(#[source] HelperError),
}

pub struct HelperLocks(pub Arc<dyn HelperReads>);

impl fmt::Debug for HelperLocks {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_tuple("HelperLocks").finish_non_exhaustive()
    }
}

impl LockSource for HelperLocks {
    fn locks(&self) -> Result<BTreeMap<UserName, Toggle>, LockError> {
        // The helper names the flags of people and of this account only,
        // which it learns from the socket.
        let policy = Policy::tail(MAX_ANSWER_BYTES)
            .identified()
            .capped()
            .within(LOCKS_DEADLINE);

        let answer = match pkexec::sorted(capture(
            &mut self.0.read_command(ReadKind::ShadowLocks),
            Environment::Inherited,
            &[],
            &policy,
            &Arc::default(),
        )) {
            HelperRun::Answered(answer) => answer,
            HelperRun::Refused(refusal) => return Err(LockError::Refused(refusal)),
            HelperRun::Failed(error) => return Err(LockError::Failed(error)),
            HelperRun::Cancelled => return Err(LockError::Failed(HelperError::Stopped)),
        };

        parse(&answer).ok_or(LockError::Failed(HelperError::Unreadable))
    }
}

/// The helper's one answer line as a map. Names are validated while
/// decoding, so an answer with anything else is refused whole.
fn parse(answer: &str) -> Option<BTreeMap<UserName, Toggle>> {
    let locks: ShadowLocks = decode(answer.trim_end())
        .inspect_err(|error| tracing::warn!("the account locks answer skipped: {error}"))
        .ok()?;

    Some(
        locks
            .locks
            .into_iter()
            .map(|lock| (lock.user, lock.locked))
            .collect(),
    )
}
