//! The folders on the way from a caller's home to the folder builds are
//! staged in. The helper and the user-side build both walk it, so they refuse
//! the same setups.

use std::os::fd::OwnedFd;
use std::path::{Path, PathBuf};
use std::{fs, io};

use rustix::fs::Mode;
use rustix::io::Errno;
use toolbox_plan::lines::lossy;
use toolbox_plan::procedure::PASSWD;
use toolbox_plan::{AUR_BUILT, AccountId, Caller, passwd_entries};

use super::StageError;
use crate::secure::{self, DIR_FLAGS};

const GROUP_OR_OTHERS_WRITE: Mode = Mode::WGRP.union(Mode::WOTH);

/// The folders of the route that exist. `missing` names the ones below
/// `folder` that do not exist yet, `.cache` of a new account included,
/// which the user-side build creates.
#[derive(Debug)]
pub struct Route {
    pub home: PathBuf,
    pub folder: OwnedFd,
    pub missing: Vec<&'static str>,
}

#[derive(Debug, thiserror::Error)]
pub enum RouteProblemError {
    #[error("user id {0} has no account in /etc/passwd")]
    NoAccount(u32),
    #[error("user id {0} is a system account, and the helper builds only for people")]
    SystemAccount(u32),
    #[error("/{PASSWD}: {0}")]
    Passwd(io::Error),
    /// The home is missing, a link or no folder.
    #[error("{home}: {error}")]
    Home { home: String, error: io::Error },
    /// `.cache` is a link or no folder.
    #[error(".cache: {0}")]
    Cache(io::Error),
    /// `garuda-toolbox` or `aur-built` is a link or no folder, or a folder
    /// of the route cannot be examined.
    #[error("{name}: {error}")]
    Folder { name: String, error: io::Error },
    #[error("{0} does not belong to the user who asked")]
    Foreign(String),
    #[error("{0} may be written by other users")]
    Shared(String),
}

impl From<RouteProblemError> for StageError {
    fn from(problem: RouteProblemError) -> Self {
        match problem {
            RouteProblemError::NoAccount(uid) => Self::NoAccount(uid),
            RouteProblemError::SystemAccount(_) => Self::NoCaller,
            RouteProblemError::Foreign(name) => Self::Foreign(name),
            RouteProblemError::Shared(name) => Self::Shared(name),
            RouteProblemError::Passwd(error) => Self::At {
                name: format!("/{PASSWD}"),
                error,
            },
            RouteProblemError::Home { home: name, error }
            | RouteProblemError::Folder { name, error } => Self::At { name, error },
            RouteProblemError::Cache(error) => Self::At {
                name: ".cache".to_owned(),
                error,
            },
        }
    }
}

/// The route the helper takes for `uid`, with the home from `/etc/passwd`
/// below `root`.
///
/// # Errors
///
/// [`RouteProblemError`] for the first setup the helper refuses on the way.
pub fn route(root: &Path, uid: AccountId) -> Result<Route, RouteProblemError> {
    let home = home_entry(root, uid)?;

    walk(root, &home, &home, uid)
}

/// A raw `uid`, as from getuid, as the route takes it.
///
/// # Errors
///
/// [`RouteProblemError::NoAccount`] for root and `nobody`, which are no
/// account the helper builds for. [`RouteProblemError::SystemAccount`] for
/// what [`Caller::new`] refuses besides, as the helper takes no such caller.
pub fn route_user_id(uid: u32) -> Result<AccountId, RouteProblemError> {
    if AccountId::new(uid).is_none() {
        return Err(RouteProblemError::NoAccount(uid));
    }

    Caller::new(uid)
        .map(Caller::account)
        .ok_or(RouteProblemError::SystemAccount(uid))
}

/// The route of the user-side build, from the home folder it builds in.
///
/// # Errors
///
/// As [`route`].
pub(super) fn route_from_home(home: &Path, uid: AccountId) -> Result<Route, RouteProblemError> {
    walk(home, Path::new(""), home, uid)
}

/// The home `/etc/passwd` below `root` names for `uid`. The helper stages
/// from this home, so the user side builds in it.
///
/// # Errors
///
/// As [`home_entry`].
pub fn home_below(root: &Path, uid: AccountId) -> Result<PathBuf, RouteProblemError> {
    home_entry(root, uid).map(|home| root.join(home))
}

/// The home `/etc/passwd` below `root` gives `uid`, relative to `root`.
///
/// # Errors
///
/// [`RouteProblemError::NoAccount`] when no entry has `uid`, or
/// [`RouteProblemError::Passwd`] when the file cannot be read.
pub(super) fn home_entry(root: &Path, uid: AccountId) -> Result<PathBuf, RouteProblemError> {
    let passwd = lossy(fs::read(root.join(PASSWD)).map_err(RouteProblemError::Passwd)?);

    passwd_entries(&passwd)
        .find(|entry| entry.uid == uid.get())
        .map(|entry| PathBuf::from(entry.home.trim_start_matches('/')))
        .ok_or_else(|| RouteProblemError::NoAccount(uid.get()))
}

/// Opens `rel` below `root` without following a link, then each folder of
/// [`AUR_BUILT`] that exists. The first missing folder ends the walk, and
/// the folders below it are listed as missing. `shown` names the home in
/// the problems.
pub(super) fn walk(
    root: &Path,
    rel: &Path,
    shown: &Path,
    uid: AccountId,
) -> Result<Route, RouteProblemError> {
    let home = shown.display().to_string();
    let mut folder = secure::open_dir(root, rel).map_err(|error| RouteProblemError::Home {
        home: home.clone(),
        error,
    })?;

    owned_and_closed(&folder, uid, &home)?;

    let mut missing = Vec::new();
    for (index, part) in AUR_BUILT.split('/').enumerate() {
        if !missing.is_empty() {
            missing.push(part);
            continue;
        }

        match rustix::fs::openat(&folder, part, DIR_FLAGS, Mode::empty()) {
            Ok(next) => {
                owned_and_closed(&next, uid, part)?;
                folder = next;
            }
            Err(Errno::NOENT) => missing.push(part),
            Err(error) if index == 0 => return Err(RouteProblemError::Cache(error.into())),
            Err(error) => {
                return Err(RouteProblemError::Folder {
                    name: part.to_owned(),
                    error: error.into(),
                });
            }
        }
    }

    Ok(Route {
        home: shown.to_path_buf(),
        folder,
        missing,
    })
}

pub(super) fn owned_and_closed(
    fd: &OwnedFd,
    uid: AccountId,
    what: &str,
) -> Result<(), RouteProblemError> {
    let stat = rustix::fs::fstat(fd).map_err(|error| RouteProblemError::Folder {
        name: what.to_owned(),
        error: error.into(),
    })?;

    if stat.st_uid != uid.get() {
        return Err(RouteProblemError::Foreign(what.to_owned()));
    }

    if Mode::from_raw_mode(stat.st_mode).intersects(GROUP_OR_OTHERS_WRITE) {
        return Err(RouteProblemError::Shared(what.to_owned()));
    }

    Ok(())
}
