//! The helper's own look at `/etc/passwd` and `/etc/group` before it
//! removes or locks an account. The app guards the same things, but a
//! request on the wire is all the helper can trust.

mod groups;
mod half_moved;
mod marked;
mod mounted;
mod movable;
#[cfg(test)]
mod tests;

use std::os::unix::fs::{MetadataExt as _, PermissionsExt as _};
use std::path::{Path, PathBuf};
use std::{fs, io};

use rustix::fs::Mode;
use toolbox_fs::absent_as_none;
use toolbox_plan::lines::lossy;
use toolbox_plan::procedure::{AccountRemoval, FIRST_USER_ID, PASSWD};
use toolbox_plan::protocol::Outcome;
use toolbox_plan::{
    HomeDirectory, HomeFolder, LAST_USER_ID, PEOPLE, StepId, UserName, passwd_entries,
};

use self::groups::{require_member, require_user_group};
pub(super) use self::half_moved::check_home_move;
use self::marked::{Found, KeptAccountError, find};
use crate::apply::EventSink;
use crate::report::{failure, note};

/// Where useradd makes homes, relative to the root.
const HOMES: &str = "home";

const WORLD_WRITABLE: Mode = Mode::WOTH;
const GROUP_WRITABLE: Mode = Mode::WGRP;
const ROOT_UID: u32 = 0;

/// What `/etc/passwd` says of an account.
pub struct Account {
    pub uid: u32,
    pub home: String,
}

/// Why a folder above a home is not used. The sentence follows "a folder
/// above <home>".
#[derive(Debug, thiserror::Error)]
enum HomeRefusalError {
    #[error("is writable for everyone, so it is not used")]
    WorldWritable,
    #[error("is writable for its group, so it is not used")]
    GroupWritable,
    #[error("belongs to user id {0}, so it is not used")]
    ForeignOwner(u32),
    #[error("cannot be checked: {0}")]
    Unreadable(io::Error),
}

/// The home folder `/etc/passwd` names as `home`, as seen from `root`.
pub fn below(root: &Path, home: &str) -> PathBuf {
    root.join(home.trim_start_matches('/'))
}

/// `None` without an entry, or for one whose ids are no numbers.
///
/// # Errors
///
/// When the file cannot be read.
pub fn account(root: &Path, user: &UserName) -> io::Result<Option<Account>> {
    let passwd = lossy(fs::read(root.join(PASSWD))?);

    Ok(passwd_entries(&passwd)
        .find(|entry| entry.name == user.as_str())
        .map(|entry| Account {
            uid: entry.uid,
            home: entry.home.to_owned(),
        }))
}

pub(super) fn require_ordinary_user(
    root: &Path,
    step: StepId,
    user: &UserName,
    sink: &mut dyn EventSink,
) -> Outcome {
    match account(root, user) {
        Ok(Some(Account { uid: id, home: _ })) if !PEOPLE.contains(&id) => failure(
            step,
            sink,
            format!(
                "{user} has the user id {id}, outside {FIRST_USER_ID} to {LAST_USER_ID}, so it stays as it is"
            ),
        ),
        Ok(Some(Account { uid: id, home: _ })) => note(
            step,
            sink,
            format!("{user} has the user id {id}"),
            Outcome::Succeeded,
        ),
        Ok(None) => failure(step, sink, format!("{user} is not listed in /{PASSWD}")),
        Err(error) => failure(step, sink, format!("cannot read /{PASSWD}: {error}")),
    }
}

/// Fails when `home` exists, also as a dangling link, or lies in the home
/// the account has now: `usermod -d <home> -m` would write it into
/// `/etc/passwd` and then refuse to move. Fails too below a folder
/// everyone may write.
pub(super) fn require_free_home(
    root: &Path,
    step: StepId,
    user: &UserName,
    home: &HomeDirectory,
    sink: &mut dyn EventSink,
) -> Outcome {
    let path = below(root, home.as_str());

    // A user that is not listed leaves only root's folders on the way.
    let account = match account(root, user) {
        Ok(account) => account,
        Err(error) => return failure(step, sink, format!("cannot read /{PASSWD}: {error}")),
    };

    let home_now = account.as_ref().map(|account| account.home.as_str());

    match home_now.map_or(Ok(false), |now| lies_in_home(root, &path, now)) {
        Ok(false) => {}
        Ok(true) => {
            return failure(
                step,
                sink,
                format!(
                    "{home} lies inside the home folder of {user}, so the files are not moved into it"
                ),
            );
        }
        Err(error) => {
            return failure(
                step,
                sink,
                format!(
                    "cannot check whether {home} lies inside the home folder of {user}: {error}"
                ),
            );
        }
    }

    if let Err(refusal) = shared_ancestor(root, &path, account.as_ref().map(|account| account.uid))
    {
        return failure(step, sink, format!("a folder above {home} {refusal}"));
    }

    match fs::symlink_metadata(&path) {
        Ok(_) => failure(
            step,
            sink,
            format!("{home} exists already, so the files are not moved onto it"),
        ),
        Err(error) if error.kind() == io::ErrorKind::NotFound => {
            match movable::check(root, &path, home_now) {
                Ok(()) => note(step, sink, format!("{home} is free"), Outcome::Succeeded),
                Err(unmovable) => failure(step, sink, unmovable),
            }
        }
        Err(error) => failure(step, sink, format!("cannot check {home}: {error}")),
    }
}

/// Whether `path` lies below `home`, a field of `/etc/passwd`, by its name
/// or through a link on the way.
///
/// # Errors
///
/// When a folder on the way cannot be looked up.
fn lies_in_home(root: &Path, path: &Path, home: &str) -> io::Result<bool> {
    if home.is_empty() {
        return Ok(false);
    }

    let home = below(root, home);
    let above = || path.ancestors().skip(1);

    if above().any(|folder| folder == home) {
        return Ok(true);
    }

    // A home that is not there has no links to follow.
    let Some(real_home) = absent_as_none(fs::canonicalize(home))? else {
        return Ok(false);
    };

    for folder in above() {
        if let Some(folder) = absent_as_none(fs::canonicalize(folder))? {
            return Ok(folder.starts_with(real_home));
        }
    }

    Ok(false)
}

/// Fails below a folder everyone may write, where `useradd -m` would make
/// the home. A home that exists already is fine: useradd only takes it.
pub(super) fn require_safe_home(
    root: &Path,
    step: StepId,
    home: &HomeDirectory,
    sink: &mut dyn EventSink,
) -> Outcome {
    let path = below(root, home.as_str());

    shared_ancestor(root, &path, None).map_or_else(
        |refusal| failure(step, sink, format!("a folder above {home} {refusal}")),
        |()| Outcome::Succeeded,
    )
}

/// Below a folder another user may write, a link can land on the way to
/// `path` between this check and the program that makes or moves the home.
/// Every folder up to `root` that exists counts, and every folder above the
/// real path a link on the way leads to. Besides root only `account` (the
/// uid of the home's account, `None` before it exists) and the owner of
/// `root` may own one: whoever owns `root` can replace anything below it.
fn shared_ancestor(root: &Path, path: &Path, account: Option<u32>) -> Result<(), HomeRefusalError> {
    let owner_of_root = fs::metadata(root)
        .map_err(HomeRefusalError::Unreadable)?
        .uid();

    let trusted =
        |owner: u32| owner == ROOT_UID || owner == owner_of_root || Some(owner) == account;

    // `true` when the folder exists.
    let safe = |ancestor: &Path| match fs::metadata(ancestor) {
        Ok(folder) => {
            let mode = Mode::from_raw_mode(folder.permissions().mode());
            let owner = folder.uid();

            if mode.contains(WORLD_WRITABLE) {
                Err(HomeRefusalError::WorldWritable)
            } else if mode.contains(GROUP_WRITABLE) {
                Err(HomeRefusalError::GroupWritable)
            } else if trusted(owner) {
                Ok(true)
            } else {
                Err(HomeRefusalError::ForeignOwner(owner))
            }
        }
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(false),
        Err(error) => Err(HomeRefusalError::Unreadable(error)),
    };

    let mut deepest = None;

    for ancestor in path
        .ancestors()
        .skip(1)
        .take_while(|folder| folder.starts_with(root))
    {
        if safe(ancestor)? && deepest.is_none() {
            deepest = Some(ancestor);
        }
    }

    let Some(deepest) = deepest else {
        return Ok(());
    };

    let real_root = fs::canonicalize(root).map_err(HomeRefusalError::Unreadable)?;
    let real = fs::canonicalize(deepest).map_err(HomeRefusalError::Unreadable)?;

    for ancestor in real
        .ancestors()
        .take_while(|folder| folder.starts_with(&real_root))
    {
        safe(ancestor)?;
    }

    Ok(())
}

/// Skips when the account, group or membership is gone already. What the
/// user queued is met then, and nobody is left to take away.
pub(super) fn check_removal(
    root: &Path,
    step: StepId,
    removal: &AccountRemoval,
    sink: &mut dyn EventSink,
) -> Outcome {
    match removal {
        AccountRemoval::User {
            user,
            removal: asked,
        } => check_user(
            root,
            step,
            (user, asked.home),
            find(root, user, asked),
            sink,
        ),
        AccountRemoval::Group { group, mark } => {
            require_user_group(root, step, (group, *mark), sink)
        }
        AccountRemoval::Membership { user, group } => require_member(root, step, user, group, sink),
    }
}

fn check_user(
    root: &Path,
    step: StepId,
    (user, home): (&UserName, HomeFolder),
    found: io::Result<Found>,
    sink: &mut dyn EventSink,
) -> Outcome {
    match found {
        Ok(Found::Gone) => {
            let mut said = format!("{user} was removed already");

            if home == HomeFolder::Delete {
                said.push_str(&home_left(root, user));
            }

            note(step, sink, said, Outcome::Skipped)
        }
        // An account that never goes is told so, not to keep its folder.
        Ok(Found::Kept(why @ KeptAccountError::NotDeletable { user: _, now: _ })) => {
            let ordinary = require_ordinary_user(root, step, user, sink);
            if ordinary == Outcome::Succeeded {
                failure(step, sink, why.to_string())
            } else {
                ordinary
            }
        }
        Ok(Found::Kept(why)) => failure(step, sink, why.to_string()),
        Ok(Found::Removable) => require_ordinary_user(root, step, user, sink),
        Err(error) => failure(step, sink, format!("cannot read /{PASSWD}: {error}")),
    }
}

/// With the account went the entry that names its home, so only the
/// folder useradd would have made can be looked for.
fn home_left(root: &Path, user: &UserName) -> String {
    let folder = format!("{HOMES}/{user}");

    match fs::symlink_metadata(root.join(&folder)) {
        Ok(_) => format!(". Its home folder /{folder} is still there and was not deleted"),
        Err(error) if error.kind() == io::ErrorKind::NotFound => format!(
            ". There is no /{folder} to delete, a home folder elsewhere would still be there"
        ),
        Err(error) => {
            format!(". Whether its home folder /{folder} is still there is unknown: {error}")
        }
    }
}
