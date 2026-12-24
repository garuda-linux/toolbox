//! Users, groups and login shells from `/etc/passwd`, `/etc/group`
//! and `/etc/shells`.

#[cfg(test)]
mod tests;

use std::collections::BTreeMap;
use std::path::PathBuf;

use toolbox_plan::lines::entries;
use toolbox_plan::{
    GroupEntry, GroupName, HomeDirectory, PasswdEntry, ShellPath, UserName, group_entries,
    passwd_entries,
};
use toolbox_state::accounts::{Accounts, Group, User};
use toolbox_state::parts::{AvailableShells, CurrentShells};

use crate::error::{MissingFactError, ProbeError, SourceError};
use crate::{files, names};

pub trait AccountSource: Send + Sync {
    /// Every user and group of the account files.
    ///
    /// # Errors
    ///
    /// [`ProbeError::Unavailable`] without the account files,
    /// a failed [`ProbeError`] when they cannot be read.
    fn accounts(&self) -> Result<Accounts, ProbeError>;

    /// The login shell of every account in `passwd`.
    ///
    /// # Errors
    ///
    /// [`ProbeError::Unavailable`] without `passwd`,
    /// a failed [`ProbeError`] when it cannot be read.
    fn login_shells(&self) -> Result<CurrentShells, ProbeError>;

    /// The shells `/etc/shells` allows, in its order.
    ///
    /// # Errors
    ///
    /// [`ProbeError::Unavailable`] without the list,
    /// a failed [`ProbeError`] when it cannot be read.
    fn available_shells(&self) -> Result<AvailableShells, ProbeError>;
}

/// [`AccountSource`] from the files below an `etc` folder. Accounts that
/// only exist in other NSS sources (LDAP, systemd-homed) are not seen.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EtcAccounts {
    etc: PathBuf,
}

impl EtcAccounts {
    /// The running system's `/etc`.
    #[must_use = "the adapter does nothing until asked"]
    pub fn system() -> Self {
        Self::new("/etc")
    }

    /// The account files below `etc`.
    #[must_use = "the adapter does nothing until asked"]
    pub(crate) fn new(etc: impl Into<PathBuf>) -> Self {
        Self { etc: etc.into() }
    }

    fn passwd(&self) -> Result<String, ProbeError> {
        let path = self.etc.join("passwd");
        let passwd = files::read(&path)?;

        if passwd_entries(&passwd).next().is_none() {
            return Err(without_entries(path));
        }

        Ok(passwd)
    }
}

impl AccountSource for EtcAccounts {
    fn accounts(&self) -> Result<Accounts, ProbeError> {
        let passwd = self.passwd()?;
        let path = self.etc.join("group");
        let group = files::read(&path)?;

        if group_entries(&group).next().is_none() {
            return Err(without_entries(path));
        }

        Ok(accounts(&passwd, &group))
    }

    fn login_shells(&self) -> Result<CurrentShells, ProbeError> {
        let passwd = self.passwd()?;

        Ok(CurrentShells(login_shells(&passwd)))
    }

    fn available_shells(&self) -> Result<AvailableShells, ProbeError> {
        let shells = files::read(&self.etc.join("shells"))?;

        Ok(AvailableShells(available_shells(&shells)))
    }
}

/// Every system has root in both files, so a file without one readable line
/// is broken, and a page of no accounts would hide it.
fn without_entries(path: PathBuf) -> ProbeError {
    SourceError::Missing(MissingFactError::Entries { path }).into()
}

/// Entries with a name our rules reject or an id that is no number are
/// logged and left out: the app could not change them anyway.
///
/// The GUI tests feed it the captured text.
pub fn accounts(passwd: &str, group: &str) -> Accounts {
    let mut users: Vec<User> = passwd_entries(passwd).filter_map(user).collect();
    let mut groups: Vec<Group> = group_entries(group).filter_map(listed_group).collect();

    users.sort_by(|left, right| left.name.cmp(&right.name));
    users.dedup_by(|later, first| later.name == first.name);
    groups.sort_by(|left, right| left.name.cmp(&right.name));
    groups.dedup_by(|later, first| later.name == first.name);

    Accounts { users, groups }
}

pub fn name_of(passwd: &str, uid: u32) -> Option<UserName> {
    passwd_entries(passwd)
        .filter_map(user)
        .find(|user| user.uid == uid)
        .map(|user| user.name)
}

fn user(entry: PasswdEntry<'_>) -> Option<User> {
    Some(User {
        name: names::one(entry.name)?,
        uid: entry.uid,
        gid: entry.gid,
        // Any user may set it with chfn, so it is outside text.
        gecos: toolbox_text::plain(entry.gecos),
        home: HomeDirectory::new(entry.home).map_err(|_invalid| toolbox_text::plain(entry.home)),
        shell: ShellPath::new(entry.shell).map_err(|_invalid| toolbox_text::plain(entry.shell)),
    })
}

fn listed_group(entry: GroupEntry<'_>) -> Option<Group> {
    let name: GroupName = names::one(entry.name)?;

    Some(Group {
        name,
        gid: entry.gid,
        members: names::valid(entry.members()),
    })
}

/// Field 7 of each `passwd` entry. Accounts without a shell (login uses
/// `/bin/sh` then) or with one our rules reject are left out.
pub fn login_shells(passwd: &str) -> BTreeMap<UserName, ShellPath> {
    passwd_entries(passwd)
        .filter_map(|entry| {
            let name = entry.name;
            let user: UserName = names::one(name)?;

            ShellPath::new(entry.shell)
                .inspect_err(|error| tracing::debug!("skipped the shell of {name}: {error}"))
                .ok()
                .map(|shell| (user, shell))
        })
        .collect()
}

pub fn available_shells(list: &str) -> Vec<ShellPath> {
    let mut shells: Vec<ShellPath> = Vec::new();

    for shell in entries(list).filter_map(|line| ShellPath::new(line).ok()) {
        if !shells.contains(&shell) {
            shells.push(shell);
        }
    }

    shells
}
