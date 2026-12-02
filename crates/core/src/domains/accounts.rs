#[cfg(test)]
mod tests;

pub use toolbox_state::accounts::{AccountLockFlags, Accounts, CurrentUser, Group, User};

use crate::Stage;

/// Where the account domains run around [`Stage::ACCOUNTS`], the login
/// shells, in this order.
pub(super) const NEW_GROUPS: Stage = Stage::ACCOUNTS.before(20);
pub(super) const MEMBERSHIPS: Stage = Stage::ACCOUNTS.before(10);
pub(super) const FULL_NAMES: Stage = Stage::ACCOUNTS.after(10);
pub(super) const HOME_FOLDERS: Stage = Stage::ACCOUNTS.after(15);
pub(super) const LOCKS: Stage = Stage::ACCOUNTS.after(20);
pub(super) const REMOVED_USERS: Stage = Stage::ACCOUNTS.after(50);
pub(super) const REMOVED_GROUPS: Stage = Stage::ACCOUNTS.after(60);
