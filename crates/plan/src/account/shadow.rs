//! Which lock flags the helper hands to whom. Any process of an active
//! session may ask without a password, so it learns about the accounts of
//! people and its own, never about root's or a service's.

#[cfg(test)]
mod tests;

use std::collections::BTreeSet;

use super::{PEOPLE, ShadowLocks, passwd_entries};
use crate::UserName;
use crate::procedure::FIRST_USER_ID;

/// `nobody`, which no person logs in as.
const NOBODY: u32 = 0xFFFE;

/// The uid of any account but root and `nobody`. Unlike [`crate::UserId`]
/// it has no upper bound, since systemd-homed and containers hand out uids
/// above [`crate::LAST_USER_ID`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct AccountId(u32);

/// The account that asks, by the uid the kernel names for its socket.
/// Root and the system accounts never ask through the app.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Caller(AccountId);

impl AccountId {
    pub const fn new(uid: u32) -> Option<Self> {
        if uid == 0 || uid == NOBODY {
            None
        } else {
            Some(Self(uid))
        }
    }

    pub const fn get(self) -> u32 {
        self.0
    }
}

impl core::fmt::Display for AccountId {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        core::fmt::Display::fmt(&self.0, f)
    }
}

impl Caller {
    pub fn new(uid: u32) -> Option<Self> {
        AccountId::new(uid)
            .filter(|_| uid >= FIRST_USER_ID)
            .map(Self)
    }

    pub const fn account(self) -> AccountId {
        self.0
    }
}

impl ShadowLocks {
    /// [`ShadowLocks::from_shadow`] for the accounts of people in `passwd`
    /// and the `caller`'s own.
    pub fn for_caller(shadow: &str, passwd: &str, caller: Caller) -> Self {
        let shown: BTreeSet<&str> = passwd_entries(passwd)
            .filter(|entry| PEOPLE.contains(&entry.uid) || entry.uid == caller.account().get())
            .map(|entry| entry.name)
            .collect();

        let mut locks = Self::from_shadow(shadow);

        locks
            .locks
            .retain(|lock| shown.contains(UserName::as_str(&lock.user)));
        locks
    }
}
