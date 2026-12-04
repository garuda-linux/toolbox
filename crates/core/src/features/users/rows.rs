use std::collections::BTreeSet;

use toolbox_plan::{FullName, GroupName, HomeChange, HomeFolder, ShellPath, Toggle, UserName};
use toolbox_state::accounts::{Accounts, User};

use super::editable;
use super::guards::is_current;
use crate::domains::{
    AccountLocks, FullNames, Groups, HomeFolders, LoginShells, Membership, NewGroups,
    RemovedGroups, RemovedUsers,
};
use crate::{ChangeSet, Snapshot};

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct QueuedForUser {
    pub removal: Option<HomeFolder>,
    pub lock: Option<Toggle>,
    pub shell: Option<ShellPath>,
    pub full_name: Option<FullName>,
    pub home: Option<HomeChange>,
    pub joins: BTreeSet<GroupName>,
    pub leaves: BTreeSet<GroupName>,
}

impl QueuedForUser {
    pub fn is_empty(&self) -> bool {
        *self == Self::default()
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UserRow {
    pub user: User,
    /// The user id as the search finds it, written once with the row.
    pub uid_text: String,
    pub groups: BTreeSet<GroupName>,
    pub current: bool,
    /// Whether the page may change the account at all (not root).
    pub editable: bool,
    pub queued: QueuedForUser,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GroupRow {
    pub name: GroupName,
    /// `None` for a group that is only queued.
    pub gid: Option<u32>,
    /// The group id as the search finds it, empty for a queued group.
    pub gid_text: String,
    pub members: BTreeSet<UserName>,
    /// Packages own it: it cannot be removed.
    pub system: bool,
    /// An account's primary group, which `groupdel` refuses to remove.
    pub primary: bool,
    pub queued: Option<Toggle>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GroupChoice {
    pub group: GroupName,
    pub member: bool,
    /// The primary group, which the user cannot leave.
    pub primary: bool,
    /// `None` for a group that is only queued.
    pub gid: Option<u32>,
    pub members: usize,
}

pub(crate) fn user_rows(
    accounts: &Accounts,
    snapshot: &Snapshot,
    changes: &ChangeSet,
    regular_only: bool,
) -> Vec<UserRow> {
    let memberships = queued_memberships(changes);

    accounts
        .users
        .iter()
        .filter(|user| !regular_only || user.is_regular())
        .map(|user| user_row(user, accounts, snapshot, (changes, &memberships)))
        .collect()
}

fn user_row(
    user: &User,
    accounts: &Accounts,
    snapshot: &Snapshot,
    (changes, memberships): (&ChangeSet, &[(Membership, bool)]),
) -> UserRow {
    UserRow {
        user: user.clone(),
        uid_text: user.uid.to_string(),
        groups: accounts.groups_of(&user.name),
        current: is_current(&user.name, snapshot),
        editable: editable(&user.name, accounts).is_ok(),
        queued: queued_for(&user.name, memberships, changes),
    }
}

pub(crate) fn group_rows(accounts: &Accounts, changes: &ChangeSet) -> Vec<GroupRow> {
    let existing = accounts.groups.iter().map(|group| GroupRow {
        name: group.name.clone(),
        gid: Some(group.gid),
        gid_text: group.gid.to_string(),
        members: accounts.members_of(&group.name),
        system: group.is_system(),
        primary: accounts.is_primary_of_someone(&group.name),
        queued: changes
            .wish::<RemovedGroups>(&group.name)
            .map(|_| Toggle::Off),
    });

    let new = queued_new_groups(changes).into_iter().map(|name| GroupRow {
        name,
        gid: None,
        gid_text: String::new(),
        members: BTreeSet::new(),
        system: false,
        primary: false,
        queued: Some(Toggle::On),
    });

    let mut rows: Vec<GroupRow> = existing.chain(new).collect();

    rows.sort_by(|left, right| left.name.cmp(&right.name));
    rows
}

pub(crate) fn group_choices(
    user: &UserName,
    accounts: &Accounts,
    changes: &ChangeSet,
) -> Vec<GroupChoice> {
    let existing = accounts
        .groups
        .iter()
        .map(|group| &group.name)
        .filter(|group| changes.wish::<RemovedGroups>(group).is_none())
        .cloned();

    let mut choices: Vec<GroupChoice> = existing
        .chain(queued_new_groups(changes))
        .map(|group| {
            let membership = Membership::new(user.clone(), group);
            let member = changes.wish::<Groups>(&membership).map_or_else(
                || accounts.is_member(user, &membership.group),
                |wish| wish.is_on(),
            );

            GroupChoice {
                primary: accounts.is_primary(user, &membership.group),
                gid: accounts.group(&membership.group).map(|entry| entry.gid),
                members: accounts.members_of(&membership.group).len(),
                group: membership.group,
                member,
            }
        })
        .collect();

    choices.sort_by(|left, right| left.group.cmp(&right.group));
    choices
}

fn queued_new_groups(changes: &ChangeSet) -> Vec<GroupName> {
    changes
        .queued_iter::<NewGroups>()
        .map(|(group, _)| group.clone())
        .collect()
}

pub(crate) fn queued_memberships(changes: &ChangeSet) -> Vec<(Membership, bool)> {
    changes
        .queued_iter::<Groups>()
        .map(|(membership, wish)| (membership.clone(), wish.is_on()))
        .collect()
}

fn queued_for(
    user: &UserName,
    memberships: &[(Membership, bool)],
    changes: &ChangeSet,
) -> QueuedForUser {
    let groups = |joining: bool| -> BTreeSet<GroupName> {
        memberships
            .iter()
            .filter(|(membership, on)| membership.user == *user && *on == joining)
            .map(|(membership, _)| membership.group.clone())
            .collect()
    };

    QueuedForUser {
        removal: changes.wish::<RemovedUsers>(user).copied(),
        lock: changes.wish::<AccountLocks>(user).copied(),
        shell: changes.wish::<LoginShells>(user).cloned(),
        full_name: changes.wish::<FullNames>(user).cloned(),
        home: changes.wish::<HomeFolders>(user).cloned(),
        joins: groups(true),
        leaves: groups(false),
    }
}
