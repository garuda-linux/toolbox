//! The queued account changes of the Users page besides memberships and
//! shells: locks, full names, home folders, removed users, new and removed
//! groups. All go through the root helper in one apply. Changes that
//! carry a password never queue: they run at once (`features::users`).

#[cfg(test)]
mod tests;

use std::borrow::Cow;

use toolbox_plan::{
    FullName, GroupMark, GroupName, HomeChange, HomeFiles, HomeFolder, RootAction, Toggle,
    UserName, UserRemoval,
};
use toolbox_state::accounts::Accounts;

use super::{accounts, each};
use crate::domain::{Domain, Queued, Stage, Staged, Summary};
use crate::features::{Guard, Guarded};
use crate::{Snapshot, SummaryCode};

/// Before the memberships, so one apply can add a group and fill it.
#[derive(Debug)]
pub struct NewGroups;

/// `On` locks the password, `Off` unlocks it. The lock flags live in
/// `/etc/shadow`, which no probe of the snapshot may read, so this is one-off
/// work that leaves the queue once its step succeeded.
#[derive(Debug)]
pub struct AccountLocks;

#[derive(Debug)]
pub struct FullNames;

/// A new home folder for an existing account, with or without its files.
#[derive(Debug)]
pub struct HomeFolders;

/// After everything that changes an account, so a queued change of a user
/// that is removed in the same apply still finds the account.
#[derive(Debug)]
pub struct RemovedUsers;

/// Last: a group can only go once no user has it as primary group, and
/// userdel removes a user's own group itself.
#[derive(Debug)]
pub struct RemovedGroups;

impl Domain for NewGroups {
    type Item = GroupName;
    type State = Accounts;
    type Wish = Queued;

    const ID: &'static str = "new-groups";
    const STAGE: Stage = accounts::NEW_GROUPS;
    const SHOWN_IS_DONE: bool = true;
    const CODES: &'static [SummaryCode] = &[SummaryCode::GroupAdd];
    const GUARDS: Guarded = Guarded::By(&[Guard::NewGroups]);

    fn is_satisfied(item: &GroupName, _wish: &Queued, state: &Accounts) -> bool {
        state.group(item).is_some()
    }

    fn plan(changes: &[(&GroupName, &Queued)]) -> Vec<Staged> {
        each(Self::STAGE, changes, |group, _| RootAction::CreateGroup {
            group: group.clone(),
        })
    }

    fn key(item: &Self::Item) -> Cow<'_, str> {
        super::named_key(item)
    }

    fn summary(item: &GroupName, _wish: &Queued) -> Summary {
        Summary::of(SummaryCode::GroupAdd, item.as_str())
    }
}

impl Domain for AccountLocks {
    type Item = UserName;
    type State = ();
    type Wish = Toggle;

    const ID: &'static str = "account-locks";
    const ONE_OFF: bool = true;
    const STAGE: Stage = accounts::LOCKS;
    const CODES: &'static [SummaryCode] = &[SummaryCode::AccountLock, SummaryCode::AccountUnlock];
    /// The users' guard drops no lock, yet the locks' own cannot run
    /// before it.
    const GUARDS: Guarded = Guarded::By(&[Guard::Users, Guard::UserLocks]);

    fn state(_snapshot: &Snapshot) -> Option<&()> {
        Some(&())
    }

    /// Both wishes are work to do. Taking one back removes it.
    fn is_satisfied(_item: &UserName, _wish: &Toggle, (): &()) -> bool {
        false
    }

    fn plan(changes: &[(&UserName, &Toggle)]) -> Vec<Staged> {
        each(Self::STAGE, changes, |user, wish| {
            RootAction::SetUserLocked {
                user: user.clone(),
                locked: *wish,
            }
        })
    }

    fn key(item: &Self::Item) -> Cow<'_, str> {
        super::named_key(item)
    }

    fn summary(item: &UserName, wish: &Toggle) -> Summary {
        Summary::toggle(
            *wish,
            SummaryCode::AccountLock,
            SummaryCode::AccountUnlock,
            item.as_str(),
        )
    }
}

impl Domain for FullNames {
    type Item = UserName;
    type State = Accounts;
    type Wish = FullName;

    const ID: &'static str = "full-names";
    const STAGE: Stage = accounts::FULL_NAMES;
    const CODES: &'static [SummaryCode] = &[SummaryCode::FullNameClear, SummaryCode::FullNameSet];
    const GUARDS: Guarded = Guarded::By(&[Guard::Users]);

    fn is_satisfied(item: &UserName, wish: &FullName, state: &Accounts) -> bool {
        state
            .user(item)
            .is_some_and(|user| user.full_name() == wish.as_str())
    }

    fn plan(changes: &[(&UserName, &FullName)]) -> Vec<Staged> {
        each(Self::STAGE, changes, |user, full_name| {
            RootAction::SetFullName {
                user: user.clone(),
                full_name: full_name.clone(),
            }
        })
    }

    fn key(item: &Self::Item) -> Cow<'_, str> {
        super::named_key(item)
    }

    fn summary(item: &UserName, wish: &FullName) -> Summary {
        if wish.is_empty() {
            Summary::of(SummaryCode::FullNameClear, item.as_str())
        } else {
            Summary::pair(SummaryCode::FullNameSet, item.as_str(), wish.as_str())
        }
    }
}

impl Domain for HomeFolders {
    type Item = UserName;
    type State = Accounts;
    type Wish = HomeChange;

    const ID: &'static str = "home-folders";
    const STAGE: Stage = accounts::HOME_FOLDERS;
    const CODES: &'static [SummaryCode] = &[SummaryCode::HomeFolder, SummaryCode::HomeFolderEntry];
    const GUARDS: Guarded = Guarded::By(&[Guard::Users]);

    fn is_satisfied(item: &UserName, wish: &HomeChange, state: &Accounts) -> bool {
        // A home that is no valid path is shown cleaned, which is not where
        // the folder is, so it never equals a wish.
        state
            .user(item)
            .is_some_and(|user| user.home.as_ref().ok() == Some(&wish.home))
    }

    fn plan(changes: &[(&UserName, &HomeChange)]) -> Vec<Staged> {
        each(Self::STAGE, changes, |user, change| {
            RootAction::SetHomeFolder {
                user: user.clone(),
                change: change.clone(),
            }
        })
    }

    fn key(item: &Self::Item) -> Cow<'_, str> {
        super::named_key(item)
    }

    fn summary(item: &UserName, wish: &HomeChange) -> Summary {
        let code = match wish.files {
            HomeFiles::Move => SummaryCode::HomeFolder,
            HomeFiles::Leave => SummaryCode::HomeFolderEntry,
        };

        Summary::pair(code, item.as_str(), wish.home.as_str())
    }
}

impl Domain for RemovedUsers {
    type Item = UserName;
    type State = Accounts;
    type Wish = UserRemoval;

    const ID: &'static str = "removed-users";
    const STAGE: Stage = accounts::REMOVED_USERS;
    const SHOWN_IS_DONE: bool = true;
    const CODES: &'static [SummaryCode] = &[
        SummaryCode::UserRemoveKeepHome,
        SummaryCode::UserRemoveWithHome,
    ];
    const GUARDS: Guarded = Guarded::By(&[Guard::Users, Guard::UserLocks]);

    fn is_satisfied(item: &UserName, _wish: &UserRemoval, state: &Accounts) -> bool {
        state.user(item).is_none()
    }

    fn plan(changes: &[(&UserName, &UserRemoval)]) -> Vec<Staged> {
        each(Self::STAGE, changes, |user, removal| {
            RootAction::DeleteUser {
                user: user.clone(),
                removal: removal.clone(),
            }
        })
    }

    fn key(item: &Self::Item) -> Cow<'_, str> {
        super::named_key(item)
    }

    fn summary(item: &UserName, wish: &UserRemoval) -> Summary {
        let code = match wish.home {
            HomeFolder::Delete => SummaryCode::UserRemoveWithHome,
            HomeFolder::Keep => SummaryCode::UserRemoveKeepHome,
        };

        Summary::of(code, item.as_str())
    }
}

impl Domain for RemovedGroups {
    type Item = GroupName;
    type State = Accounts;
    type Wish = GroupMark;

    const ID: &'static str = "removed-groups";
    const STAGE: Stage = accounts::REMOVED_GROUPS;
    const SHOWN_IS_DONE: bool = true;
    const CODES: &'static [SummaryCode] = &[SummaryCode::GroupRemove];
    const GUARDS: Guarded = Guarded::By(&[Guard::Memberships]);

    fn is_satisfied(item: &GroupName, _wish: &GroupMark, state: &Accounts) -> bool {
        state.group(item).is_none()
    }

    fn plan(changes: &[(&GroupName, &GroupMark)]) -> Vec<Staged> {
        each(Self::STAGE, changes, |group, mark| {
            RootAction::DeleteGroup {
                group: group.clone(),
                mark: *mark,
            }
        })
    }

    fn key(item: &Self::Item) -> Cow<'_, str> {
        super::named_key(item)
    }

    fn summary(item: &GroupName, _wish: &GroupMark) -> Summary {
        Summary::of(SummaryCode::GroupRemove, item.as_str())
    }
}
