//! The user's side of an AUR build: makepkg runs in the app's clone of the
//! package, and its packages go to a run folder the helper accepts.

#[cfg(test)]
mod tests;

use core::sync::atomic::AtomicBool;
use core::time::Duration;
use std::io;
use std::os::fd::OwnedFd;
use std::path::Path;
use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};

use rustix::fs::{AtFlags, FileType, Mode};
use rustix::io::Errno;
use toolbox_fs::absent_as_none;
use toolbox_plan::{AUR_BUILT, AUR_CLONE, BuildRun, MAKEPKG_ARGS, PackageName};
use toolbox_pty::PtyCommand;

use super::review::{UnreviewedError, unchanged_since_review};
use super::route::{RouteProblemError, route_from_home, route_user_id};
use super::{StageError, remove_run, remove_run_folder};
use crate::secure::{self, DIR_FLAGS};

/// Run folders older than this go when the next build starts.
const KEEP_FOR: Duration = Duration::from_hours(24);

/// The helper refuses a package file that another user may write, and the
/// user's own umask may leave group write on it, so makepkg gets 022 alone.
const MAKEPKG_UMASK: Mode = Mode::WGRP.union(Mode::WOTH);

#[derive(Debug, thiserror::Error)]
pub enum BuildError {
    #[error("{0} is missing, so there is no clone to build: fetch it first")]
    NoClone(String),
    #[error("{0} is a link or no folder, and links are not followed")]
    NotAFolder(String),
    #[error("{clone}: {error}")]
    Unopened { clone: String, error: io::Error },
    #[error(transparent)]
    Route(#[from] RouteProblemError),
    #[error("{base}: {reason}")]
    Unreviewed {
        base: String,
        reason: UnreviewedError,
    },
    #[error("cannot prepare the build run: {0}")]
    Io(io::Error),
}

impl From<io::Error> for BuildError {
    fn from(error: io::Error) -> Self {
        Self::Io(error)
    }
}

/// The programs a build runs.
#[derive(Clone, Copy, Debug)]
pub struct BuildTools<'a> {
    pub makepkg: &'a Path,
    pub git: &'a Path,
}

/// The command that builds `base` in its clone, with the packages going to
/// the run folder. The clone must hold the commit the user reviewed, with
/// no change to a tracked file. Old run folders go first, and the run folder
/// is made with mode 0700 whatever the umask.
///
/// # Errors
///
/// [`BuildError::NoClone`] or [`BuildError::NotAFolder`] when the clone is
/// not a folder of `home` reached without a link, [`BuildError::Unreviewed`]
/// when the clone differs from its review, or [`BuildError::Io`] when a run
/// folder cannot be made.
pub fn prepare(
    home: &Path,
    BuildTools { makepkg, git }: BuildTools<'_>,
    base: &PackageName,
    run: &BuildRun,
    now: SystemTime,
    cancel: &Arc<AtomicBool>,
) -> Result<PtyCommand, BuildError> {
    let clone = Path::new(AUR_CLONE).join(base.as_str());
    let shown = format!("~/{AUR_CLONE}/{base}");

    match secure::open_dir(home, &clone) {
        Ok(_) => {}
        Err(error) if error.kind() == io::ErrorKind::NotFound => {
            return Err(BuildError::NoClone(shown));
        }
        Err(error)
            if matches!(
                Errno::from_io_error(&error),
                Some(Errno::LOOP | Errno::NOTDIR)
            ) =>
        {
            return Err(BuildError::NotAFolder(shown));
        }
        Err(error) => {
            return Err(BuildError::Unopened {
                clone: shown,
                error,
            });
        }
    }

    route_from_home(home, route_user_id(rustix::process::geteuid().as_raw())?)?;

    unchanged_since_review(git, &home.join(&clone), cancel).map_err(|reason| {
        BuildError::Unreviewed {
            base: shown.clone(),
            reason,
        }
    })?;

    let built = secure::create_dirs(home, Path::new(AUR_BUILT))?;
    remove_old_runs(&built, now)?;
    run_folder(&built, run)?;

    Ok(PtyCommand::new(makepkg)
        .args(MAKEPKG_ARGS)
        .umask(MAKEPKG_UMASK)
        .env("PKGDEST", home.join(AUR_BUILT).join(run.as_str()))
        .in_folder(home.join(clone)))
}

/// Removes the folder of `run` once its packages are installed. A folder
/// that is not there is fine, and one that holds more than files stays.
///
/// # Errors
///
/// [`StageError`] when the folder cannot be opened or removed.
pub fn remove_installed(home: &Path, run: &BuildRun) -> Result<(), StageError> {
    let built = absent_as_none(secure::open_dir(home, Path::new(AUR_BUILT)))
        .map_err(StageError::at(&format!("~/{AUR_BUILT}")))?;

    built.map_or(Ok(()), |built| remove_run(&built, run))
}

/// Removes the run folders older than [`KEEP_FOR`]. Anything else in the
/// folder stays, and a folder that holds more than files is kept too.
fn remove_old_runs(built: &OwnedFd, now: SystemTime) -> io::Result<()> {
    for name in secure::entries(built)? {
        let stat = match rustix::fs::statat(built, name.as_c_str(), AtFlags::SYMLINK_NOFOLLOW) {
            Ok(stat) => stat,
            Err(Errno::NOENT) => continue,
            Err(error) => return Err(error.into()),
        };

        if FileType::from_raw_mode(stat.st_mode) != FileType::Directory {
            tracing::warn!("{name:?} in the build folder is no folder, so it stays");
            continue;
        }
        if !is_older_than(stat.st_mtime, now) {
            continue;
        }

        if let Err(error) = remove_run_folder(built, name.as_c_str()) {
            tracing::warn!("an old build run stays: {error}");
        }
    }

    Ok(())
}

/// A time in the future counts as now, so it is kept.
fn is_older_than(mtime: i64, now: SystemTime) -> bool {
    let seconds = u64::try_from(mtime).unwrap_or_default();

    UNIX_EPOCH
        .checked_add(Duration::from_secs(seconds))
        .is_some_and(|modified| now.duration_since(modified).is_ok_and(|age| age > KEEP_FOR))
}

/// The run folder, made when it is missing. The mode is set after the
/// create, as a umask that takes owner bits away would stop makepkg.
fn run_folder(built: &OwnedFd, run: &BuildRun) -> io::Result<()> {
    match rustix::fs::mkdirat(built, run.as_str(), Mode::RWXU) {
        Ok(()) | Err(Errno::EXIST) => {}
        Err(error) => return Err(error.into()),
    }

    let folder = rustix::fs::openat(built, run.as_str(), DIR_FLAGS, Mode::empty())?;
    rustix::fs::fchmod(&folder, Mode::RWXU)?;

    Ok(())
}
