//! The helper's own look at `/etc/passwd` and `/etc/group` before it
//! removes or locks an account. The app guards the same things, but a
//! request on the wire is all the helper can trust.

#[cfg(test)]
mod tests;

use std::os::unix::fs::{MetadataExt as _, PermissionsExt as _};
use std::path::Path;
use std::{fs, io};

use rustix::fs::Mode;
use toolbox_plan::lines::lossy;
use toolbox_plan::procedure::{FIRST_USER_ID, GROUP, PASSWD};
use toolbox_plan::protocol::Outcome;
use toolbox_plan::{
    GroupName, HomeDirectory, LAST_USER_ID, PEOPLE, StepId, UserName, group_entries, passwd_entries,
};

use crate::apply::EventSink;
use crate::report::{failure, note};

const WORLD_WRITABLE: Mode = Mode::WOTH;
const GROUP_WRITABLE: Mode = Mode::WGRP;
const ROOT_UID: u32 = 0;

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

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Listed {
    Id(u32),
    /// No entry, or one whose ids are no numbers.
    Missing,
}

/// # Errors
///
/// When the file cannot be read.
fn user_id(root: &Path, user: &UserName) -> io::Result<Listed> {
    let passwd = lossy(fs::read(root.join(PASSWD))?);

    Ok(passwd_entries(&passwd)
        .find(|entry| entry.name == user.as_str())
        .map_or(Listed::Missing, |entry| Listed::Id(entry.uid)))
}

/// # Errors
///
/// When the file cannot be read.
fn group_id(root: &Path, group: &GroupName) -> io::Result<Listed> {
    Ok(gid_of(&lossy(fs::read(root.join(GROUP))?), group.as_str()))
}

pub(super) fn require_ordinary_user(
    root: &Path,
    step: StepId,
    user: &UserName,
    sink: &mut dyn EventSink,
) -> Outcome {
    match user_id(root, user) {
        Ok(Listed::Id(id)) if !PEOPLE.contains(&id) => failure(
            step,
            sink,
            format!(
                "{user} has the user id {id}, outside {FIRST_USER_ID} to {LAST_USER_ID}, so it stays as it is"
            ),
        ),
        Ok(Listed::Id(id)) => note(
            step,
            sink,
            format!("{user} has the user id {id}"),
            Outcome::Succeeded,
        ),
        Ok(Listed::Missing) => failure(step, sink, format!("{user} is not listed in /{PASSWD}")),
        Err(error) => failure(step, sink, format!("cannot read /{PASSWD}: {error}")),
    }
}

/// Fails when `home` exists, also as a dangling link: `usermod -d <home>
/// -m` would write it into `/etc/passwd` and then refuse to move. Fails
/// too below a folder everyone may write.
pub(super) fn require_free_home(
    root: &Path,
    step: StepId,
    user: &UserName,
    home: &HomeDirectory,
    sink: &mut dyn EventSink,
) -> Outcome {
    let path = root.join(home.as_str().trim_start_matches('/'));

    // A user that is not listed (or cannot be read) leaves only root's
    // folders on the way.
    let account = match user_id(root, user) {
        Ok(Listed::Id(id)) => Some(id),
        Ok(Listed::Missing) | Err(_) => None,
    };

    if let Err(refusal) = shared_ancestor(root, &path, account) {
        return failure(step, sink, format!("a folder above {home} {refusal}"));
    }

    match fs::symlink_metadata(&path) {
        Ok(_) => failure(
            step,
            sink,
            format!("{home} exists already, so the files are not moved onto it"),
        ),
        Err(error) if error.kind() == io::ErrorKind::NotFound => {
            note(step, sink, format!("{home} is free"), Outcome::Succeeded)
        }
        Err(error) => failure(step, sink, format!("cannot check {home}: {error}")),
    }
}

/// Fails below a folder everyone may write, where `useradd -m` would make
/// the home. A home that exists already is fine: useradd only takes it.
pub(super) fn require_safe_home(
    root: &Path,
    step: StepId,
    home: &HomeDirectory,
    sink: &mut dyn EventSink,
) -> Outcome {
    let path = root.join(home.as_str().trim_start_matches('/'));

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

pub(super) fn require_user_group(
    root: &Path,
    step: StepId,
    group: &GroupName,
    sink: &mut dyn EventSink,
) -> Outcome {
    match group_id(root, group) {
        Ok(Listed::Id(id)) if !PEOPLE.contains(&id) => failure(
            step,
            sink,
            format!(
                "{group} has the group id {id}, outside {FIRST_USER_ID} to {LAST_USER_ID}, so it stays"
            ),
        ),
        Ok(Listed::Id(id)) => note(
            step,
            sink,
            format!("{group} has the group id {id}"),
            Outcome::Succeeded,
        ),
        Ok(Listed::Missing) => failure(step, sink, format!("{group} is not listed in /{GROUP}")),
        Err(error) => failure(step, sink, format!("cannot read /{GROUP}: {error}")),
    }
}

/// The group id of the first entry named `name`.
fn gid_of(file: &str, name: &str) -> Listed {
    group_entries(file)
        .find(|entry| entry.name == name)
        .map_or(Listed::Missing, |entry| Listed::Id(entry.gid))
}
