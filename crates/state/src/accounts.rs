//! The users and groups of `/etc/passwd` and `/etc/group`, as one part of
//! the snapshot. The account changes all compare with it.

use std::collections::{BTreeMap, BTreeSet, HashMap};

use toolbox_plan::procedure::FIRST_USER_ID;
use toolbox_plan::{
    AccountMark, GroupName, HomeDirectory, PEOPLE, ShellPath, Toggle, UserId, UserName,
};
use toolbox_text::OutsideText;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct User {
    pub name: UserName,
    pub uid: u32,
    pub gid: u32,
    pub gecos: OutsideText,
    /// The home folder of `/etc/passwd`. Text that no [`HomeDirectory`]
    /// fits stays visible as outside text, so the account is not dropped.
    pub home: Result<HomeDirectory, OutsideText>,
    /// The login shell of `/etc/passwd`. Empty or a program our rules for
    /// login shells reject stay visible as outside text.
    pub shell: Result<ShellPath, OutsideText>,
}

impl User {
    pub fn full_name(&self) -> &str {
        self.gecos.split(',').next().unwrap_or_default()
    }

    /// The home folder as the file has it, checked or not.
    pub fn home_text(&self) -> &str {
        toolbox_text::checked_text(&self.home)
    }

    /// The login shell as the file has it, checked or not.
    pub fn shell_text(&self) -> &str {
        toolbox_text::checked_text(&self.shell)
    }

    pub fn is_regular(&self) -> bool {
        PEOPLE.contains(&self.uid)
    }

    /// What a removal remembers of the account. `None` for an id outside
    /// the ones [`UserId`] takes.
    pub fn mark(&self) -> Option<AccountMark> {
        Some(AccountMark {
            uid: UserId::new(self.uid).ok()?,
            home: self.home.as_ref().ok().cloned(),
        })
    }

    /// Every account with user id 0 is root, whatever it is called.
    pub const fn is_root(&self) -> bool {
        self.uid == 0
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Group {
    pub name: GroupName,
    pub gid: u32,
    /// The members the entry lists. Users with this primary group are
    /// members too without being listed.
    pub members: BTreeSet<UserName>,
}

impl Group {
    pub const fn is_system(&self) -> bool {
        self.gid < FIRST_USER_ID
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Accounts {
    pub users: Vec<User>,
    pub groups: Vec<Group>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CurrentUser(pub UserName);

/// Whether the password of each account is locked.
///
/// The root helper reads it from `/etc/shadow`, which no probe may read.
/// So this part arrives later than the others, once the Users page asked
/// the helper, and is missing while the helper could not be asked.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct AccountLockFlags(pub BTreeMap<UserName, Toggle>);

impl AccountLockFlags {
    /// `None` for an account the answer does not name.
    pub fn is_locked(&self, user: &UserName) -> Option<Toggle> {
        self.0.get(user).copied()
    }
}

/// Who is in which group, see [`Accounts::memberships`].
#[derive(Debug, Default)]
pub struct Memberships<'a> {
    /// The primary group's id of each user.
    primary: HashMap<&'a UserName, u32>,
    /// The groups that list each user.
    listed: HashMap<&'a UserName, Vec<&'a GroupName>>,
    /// The groups of each id.
    groups: HashMap<u32, Vec<&'a GroupName>>,
    /// The users with each primary group id.
    users: HashMap<u32, Vec<&'a UserName>>,
}

impl Memberships<'_> {
    /// The groups [`Accounts::is_member`] counts `user` in.
    pub fn groups_of(&self, user: &UserName) -> BTreeSet<GroupName> {
        self.primary
            .get(user)
            .and_then(|gid| self.groups.get(gid))
            .into_iter()
            .chain(self.listed.get(user))
            .flatten()
            .map(|group| (*group).clone())
            .collect()
    }

    /// The users [`Accounts::is_member`] counts in `group`, and the names
    /// it lists without an account.
    pub fn members_of(&self, group: &Group) -> BTreeSet<UserName> {
        self.users
            .get(&group.gid)
            .into_iter()
            .flatten()
            .map(|user| (*user).clone())
            .chain(group.members.iter().cloned())
            .collect()
    }

    /// Whether `group` is some user's primary group.
    pub fn is_primary_of_someone(&self, group: &Group) -> bool {
        self.users.contains_key(&group.gid)
    }
}

impl Accounts {
    pub fn user(&self, name: &UserName) -> Option<&User> {
        self.users.iter().find(|user| user.name == *name)
    }

    pub fn group(&self, name: &GroupName) -> Option<&Group> {
        self.groups.iter().find(|group| group.name == *name)
    }

    pub fn is_primary(&self, user: &UserName, group: &GroupName) -> bool {
        match (self.user(user), self.group(group)) {
            (Some(user), Some(group)) => user.gid == group.gid,
            (None, _) | (_, None) => false,
        }
    }

    /// Listed in the group or having it as primary group, as `id -Gn`
    /// counts.
    pub fn is_member(&self, user: &UserName, group: &GroupName) -> bool {
        self.group(group)
            .is_some_and(|entry| entry.members.contains(user))
            || self.is_primary(user, group)
    }

    /// Every membership at once, for a list of all users or all groups. A
    /// search per account would take minutes with 100000 of them.
    pub fn memberships(&self) -> Memberships<'_> {
        let mut all = Memberships::default();
        for user in &self.users {
            all.primary.entry(&user.name).or_insert(user.gid);
            all.users.entry(user.gid).or_default().push(&user.name);
        }

        for group in &self.groups {
            all.groups.entry(group.gid).or_default().push(&group.name);
            for member in &group.members {
                all.listed.entry(member).or_default().push(&group.name);
            }
        }

        all
    }

    /// Whether some user has `group` as primary group. Such a group
    /// cannot be removed.
    pub fn is_primary_of_someone(&self, group: &GroupName) -> bool {
        self.group(group)
            .is_some_and(|entry| self.users.iter().any(|user| user.gid == entry.gid))
    }
}

impl crate::Part for AccountLockFlags {}

impl crate::Part for CurrentUser {}

impl crate::Part for Accounts {}
