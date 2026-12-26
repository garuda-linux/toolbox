//! What an earlier move of a home folder left. usermod writes the new path
//! into `/etc/passwd` before it moves a file (`move_home` of shadow 4.20),
//! so the entry alone does not tell whether the files followed.

use std::path::Path;
use std::{fs, io};

use toolbox_fs::absent_as_none;
use toolbox_plan::procedure::PASSWD;
use toolbox_plan::protocol::Outcome;
use toolbox_plan::{HomeChange, HomeDirectory, StepId, UserName};
use toolbox_text::{OutsideText, plain};

use super::{account, below};
use crate::apply::EventSink;
use crate::report::{failure, note};

/// Why the move neither starts nor counts as done. No file is touched.
#[derive(Debug, thiserror::Error)]
enum StuckMoveError {
    #[error("cannot read /{PASSWD}: {0}")]
    Passwd(#[source] io::Error),
    #[error("{0} is not listed in /{PASSWD}")]
    NoAccount(UserName),
    #[error(
        "the home folder is {now} by now and no longer {from}, so no file is moved. Take the change back and queue it again"
    )]
    LivesElsewhere {
        now: OutsideText,
        from: HomeDirectory,
    },
    #[error(
        "the home folder is {0} already, and it is not known where the files were before. No file is moved. Take the change back if the files are in {0}"
    )]
    UnknownStart(HomeDirectory),
    #[error(
        "the home folder is {new} already, but {from} is still there, so an earlier move may have stopped halfway. No file is touched. The files still in {from} are whole, those in {new} may be cut short. Copy all of it over {new} and keep the owners and permissions. This replaces files changed in {new} since. Then delete {from} and apply again, or take the change back"
    )]
    Halfway {
        from: HomeDirectory,
        new: HomeDirectory,
    },
    #[error(
        "the home folder is {new} already, but the files are still in {from}. No file is touched. Rename {from} to {new}, then apply again"
    )]
    EntryOnly {
        from: HomeDirectory,
        new: HomeDirectory,
    },
    #[error("neither {from} nor {new} exists, so there are no files to move")]
    NoFiles {
        from: HomeDirectory,
        new: HomeDirectory,
    },
    #[error("cannot check {folder}: {error}")]
    Unreadable {
        folder: HomeDirectory,
        #[source]
        error: io::Error,
    },
}

pub(in crate::builtin) fn check_home_move(
    root: &Path,
    step: StepId,
    user: &UserName,
    change: &HomeChange,
    sink: &mut dyn EventSink,
) -> Outcome {
    match moved_out_of(root, user, change) {
        Ok(None) => Outcome::Succeeded,
        Ok(Some(from)) => {
            let told = format!(
                "the files of {user} are in {} already, as {from} is gone. If {from} is on a disk that is not mounted now, its files may not have been moved",
                change.home
            );
            note(step, sink, told, Outcome::Skipped)
        }
        Err(error) => failure(step, sink, error),
    }
}

/// The old home an earlier run moved the files out of, `None` when none
/// began the move.
///
/// `change.from` comes with the request, so it is only looked at.
///
/// # Errors
///
/// [`StuckMoveError`] when neither holds.
fn moved_out_of(
    root: &Path,
    user: &UserName,
    change: &HomeChange,
) -> Result<Option<HomeDirectory>, StuckMoveError> {
    let new = &change.home;
    let now = account(root, user)
        .map_err(StuckMoveError::Passwd)?
        .ok_or_else(|| StuckMoveError::NoAccount(user.clone()))?
        .home;

    if now != new.as_str() {
        return match &change.from {
            Some(from) if from.as_str() != now => Err(StuckMoveError::LivesElsewhere {
                now: plain(&now),
                from: from.clone(),
            }),
            Some(_) | None => Ok(None),
        };
    }

    let from = change.from.clone().filter(|from| from != new);
    let from = from.ok_or_else(|| StuckMoveError::UnknownStart(new.clone()))?;
    let there = (exists(root, &from)?, exists(root, new)?);
    let new = new.clone();

    match there {
        (false, true) => Ok(Some(from)),
        (true, true) => Err(StuckMoveError::Halfway { from, new }),
        (true, false) => Err(StuckMoveError::EntryOnly { from, new }),
        (false, false) => Err(StuckMoveError::NoFiles { from, new }),
    }
}

fn exists(root: &Path, folder: &HomeDirectory) -> Result<bool, StuckMoveError> {
    let found = absent_as_none(fs::symlink_metadata(below(root, folder.as_str())));

    found
        .map(|found| found.is_some())
        .map_err(|error| StuckMoveError::Unreadable {
            folder: folder.clone(),
            error,
        })
}
