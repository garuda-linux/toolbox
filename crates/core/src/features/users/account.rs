//! The Edit dialog's full name, login shell and home folder as one change.
//! Every guard runs before anything is queued, so a refused home folder
//! does not leave the typed name queued alone.

use toolbox_plan::{
    FullName, HomeChange, HomeDirectory, HomeFiles, InvalidFullNameError, ShellPath, UserName,
};
use toolbox_state::parts::CurrentShells;

use super::guards::{in_user_range, stays};
use super::home::check_home;
use super::input::{self, InputProblem};
use super::{Refusal, accounts, editable, listed_shell};
use crate::domains::{FullNames, HomeFolders, LoginShells};
use crate::{ChangeSet, Domain as _, Snapshot};

/// What changes on one account, `None` where it stays.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct AccountEdit {
    pub full_name: Option<FullName>,
    pub shell: Option<ShellPath>,
    /// [`set_account`] fills in [`HomeChange::from`].
    pub home: Option<HomeChange>,
}

/// The text of the Edit dialog's fields.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Fields {
    pub full_name: String,
    pub shell: String,
    pub home: String,
    pub move_files: bool,
}

/// The typed values, each `None` while unchanged.
#[derive(Debug)]
pub struct Changes {
    pub full_name: Option<Result<FullName, InvalidFullNameError>>,
    pub shell: Option<ShellPath>,
    pub home: Option<Result<HomeDirectory, InputProblem>>,
    pub files: HomeFiles,
}

impl Changes {
    /// The fields `now` changed from `start`. `current_home` is the folder
    /// the account has.
    pub fn between(start: &Fields, now: &Fields, current_home: &str) -> Self {
        // The move flag alone changes only a queued move: the files of the
        // folder the account has stay where they are.
        let elsewhere = now.home != current_home;
        let moved = elsewhere && now.move_files != start.move_files;

        Self {
            full_name: (now.full_name != start.full_name)
                .then(|| FullName::new(now.full_name.clone())),
            shell: (now.shell != start.shell)
                .then(|| ShellPath::new(&now.shell).ok())
                .flatten(),
            home: (now.home != start.home || moved).then(|| input::home(&now.home)),
            files: if now.move_files {
                HomeFiles::Move
            } else {
                HomeFiles::Leave
            },
        }
    }

    pub const fn any(&self) -> bool {
        self.full_name.is_some() || self.shell.is_some() || self.home.is_some()
    }

    /// The edit the changes make, `None` while a typed value is invalid.
    pub fn edit(&self) -> Option<AccountEdit> {
        let full_name = self.full_name.clone().transpose().ok()?;
        let home = self.home.clone().transpose().ok()?;

        Some(AccountEdit {
            full_name,
            shell: self.shell.clone(),
            home: home.map(|home| HomeChange {
                home,
                files: self.files,
                from: None,
            }),
        })
    }
}

/// Whether [`set_account`] would take `edit`.
///
/// # Errors
///
/// The first [`Refusal`] of a part: root, an unknown user, a shell for an
/// account outside the user ids of people or one `/etc/shells` does not
/// list, or a home folder that may not move there.
pub fn check_account(
    user: &UserName,
    edit: &AccountEdit,
    changes: &ChangeSet,
    snapshot: &Snapshot,
) -> Result<(), Refusal> {
    stays(user, changes)?;
    let all = accounts(snapshot)?;
    let account = editable(user, all)?;

    // A value the account has changes nothing, so no guard applies.
    let same_shell = |shell| {
        snapshot
            .part::<CurrentShells>()
            .is_some_and(|current| LoginShells::is_satisfied(user, shell, current))
    };

    if let Some(shell) = &edit.shell
        && !same_shell(shell)
    {
        in_user_range(account)?;

        listed_shell(shell, snapshot)?;
    }

    if let Some(change) = &edit.home
        && !HomeFolders::is_satisfied(user, change, all)
    {
        check_home(user, change, changes, snapshot)?;
    }

    Ok(())
}

/// Queues every part of `edit`, or nothing when one part is refused. A
/// value the account has now takes a queued change of it back.
///
/// # Errors
///
/// As [`check_account`].
pub fn set_account(
    user: &UserName,
    edit: AccountEdit,
    changes: &mut ChangeSet,
    snapshot: &Snapshot,
) -> Result<(), Refusal> {
    check_account(user, &edit, changes, snapshot)?;

    let AccountEdit {
        full_name,
        shell,
        home,
    } = edit;

    if let Some(full_name) = full_name {
        changes.want::<FullNames>(user.clone(), full_name, snapshot);
    }

    if let Some(shell) = shell {
        changes.want::<LoginShells>(user.clone(), shell, snapshot);
    }

    if let Some(home) = home {
        let from = moved_from(user, &home, snapshot);
        changes.want::<HomeFolders>(user.clone(), HomeChange { from, ..home }, snapshot);
    }

    Ok(())
}

/// The folder `change` moves the files out of. After a run that was cut off
/// behind the new entry, only the queue still knows it.
fn moved_from(user: &UserName, change: &HomeChange, snapshot: &Snapshot) -> Option<HomeDirectory> {
    if change.files == HomeFiles::Leave {
        return None;
    }

    let account = accounts(snapshot).ok()?.user(user)?;
    account.home.as_ref().ok().cloned()
}
