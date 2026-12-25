use std::collections::BTreeSet;

use toolbox_plan::{FullName, GroupName, HomeChange, HomeFolder, ShellPath, Toggle, UserName};
use toolbox_state::accounts::{Accounts, Memberships, User};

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
    let memberships = accounts.memberships();
    let queued = queued_memberships(changes);

    accounts
        .users
        .iter()
        .filter(|user| !regular_only || user.is_regular())
        .map(|user| user_row(user, &memberships, snapshot, (changes, &queued)))
        .collect()
}

fn user_row(
    user: &User,
    memberships: &Memberships<'_>,
    snapshot: &Snapshot,
    (changes, queued): (&ChangeSet, &[(Membership, bool)]),
) -> UserRow {
    UserRow {
        user: user.clone(),
        uid_text: user.uid.to_string(),
        groups: memberships.groups_of(&user.name),
        current: is_current(&user.name, snapshot),
        editable: !user.is_root(),
        queued: queued_for(&user.name, queued, changes),
    }
}

pub(crate) fn group_rows(accounts: &Accounts, changes: &ChangeSet) -> Vec<GroupRow> {
    let memberships = accounts.memberships();
    let existing = accounts.groups.iter().map(|group| GroupRow {
        name: group.name.clone(),
        gid: Some(group.gid),
        gid_text: group.gid.to_string(),
        members: memberships.members_of(group),
        system: group.is_system(),
        primary: memberships.is_primary_of_someone(group),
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
    let memberships = accounts.memberships();
    let current = memberships.groups_of(user);
    let primary = accounts.user(user).map(|entry| entry.gid);
    let wished = |group: &GroupName| {
        changes
            .wish::<Groups>(&Membership::new(user.clone(), group.clone()))
            .map(|wish| wish.is_on())
    };

    let existing = accounts
        .groups
        .iter()
        .filter(|group| changes.wish::<RemovedGroups>(&group.name).is_none())
        .map(|group| GroupChoice {
            group: group.name.clone(),
            member: wished(&group.name).unwrap_or_else(|| current.contains(&group.name)),
            primary: primary == Some(group.gid),
            gid: Some(group.gid),
            members: memberships.members_of(group).len(),
        });

    let new = queued_new_groups(changes)
        .into_iter()
        .map(|group| GroupChoice {
            member: wished(&group).unwrap_or(false),
            group,
            primary: false,
            gid: None,
            members: 0,
        });

    let mut choices: Vec<GroupChoice> = existing.chain(new).collect();

    // A system has some hundred groups, so the few that matter lead.
    choices.sort_by_cached_key(|choice| {
        let leads = choice.primary || choice.member || choice.gid.is_none();
        (!leads, choice.group.clone())
    });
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
        removal: changes
            .wish::<RemovedUsers>(user)
            .map(|removal| removal.home),
        lock: changes.wish::<AccountLocks>(user).copied(),
        shell: changes.wish::<LoginShells>(user).cloned(),
        full_name: changes.wish::<FullNames>(user).cloned(),
        home: changes.wish::<HomeFolders>(user).cloned(),
        joins: groups(true),
        leaves: groups(false),
    }
}
