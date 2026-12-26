//! A move of a home folder with its files. usermod writes the new path into
//! `/etc/passwd` first, then renames the folder. On another file system it
//! copies every file and deletes the old folder only after the last one
//! (`move_home` in `src/usermod.c` of shadow 4.20).

use std::path::Path;
use std::{fs, io};

use toolbox_fs::absent_as_none;
use toolbox_plan::procedure::{PASSWD, home_folder};
use toolbox_plan::protocol::Outcome;
use toolbox_plan::{HomeDirectory, HomeFiles, StepId, UserName};
use toolbox_text::plain;

use super::{EventSink, Runner};
use crate::builtin::{account, below};
use crate::report::{failure, note};

pub(super) fn moved(
    root: &Path,
    step: StepId,
    user: &UserName,
    new: &HomeDirectory,
    runner: &mut dyn Runner,
    sink: &mut dyn EventSink,
) -> Outcome {
    let old = match account(root, user) {
        Ok(Some(account)) => account.home,
        Ok(None) => return failure(step, sink, format!("{user} is not listed in /{PASSWD}")),
        Err(error) => return failure(step, sink, format!("cannot read /{PASSWD}: {error}")),
    };

    if runner.finish_requested() {
        return Outcome::Cancelled;
    }

    let outcome = runner.run_always(
        step,
        &home_folder(user, new.as_str(), HomeFiles::Move),
        sink,
    );

    if outcome != Outcome::Succeeded {
        undo(root, step, user, &old, new, runner, sink);
    }

    outcome
}

/// Gives the account its old folder back where that still has every file.
fn undo(
    root: &Path,
    step: StepId,
    user: &UserName,
    old: &str,
    new: &HomeDirectory,
    runner: &mut dyn Runner,
    sink: &mut dyn EventSink,
) {
    // usermod also fails before it writes, for an account that runs programs.
    if matches!(account(root, user), Ok(Some(now)) if now.home == old) {
        return;
    }

    let copy = below(root, new.as_str());
    let shown = plain(old);

    let said = match is_whole(&below(root, old), &copy) {
        Ok(true) => {
            let back = runner.run_always(step, &home_folder(user, old, HomeFiles::Leave), sink);
            let names = if back == Outcome::Succeeded {
                format!("{user} has the home folder {shown} again, with every file")
            } else {
                format!(
                    "/{PASSWD} names {new} as the home folder of {user}, the files are in {shown}"
                )
            };

            if fs::symlink_metadata(&copy).is_ok() {
                format!(
                    "{names}. The copy in {new} may be incomplete and stays. Delete it before the next try"
                )
            } else {
                names
            }
        }
        Ok(false) => format!(
            "{user} keeps the home folder {new}, because {shown} no longer has every file. Nothing was deleted from {new}"
        ),
        Err(error) => format!(
            "/{PASSWD} names {new} as the home folder of {user}. Whether {shown} still has every file cannot be told: {error}"
        ),
    };

    note(step, sink, said, Outcome::Succeeded);
}

/// Whether nothing of `old` was deleted yet. usermod deletes only what it
/// copied, so a name in `copy` that `old` lacks tells that it began to.
///
/// # Errors
///
/// When a folder cannot be read.
fn is_whole(old: &Path, copy: &Path) -> io::Result<bool> {
    if !old.is_dir() {
        return Ok(false);
    }

    let mut folders = vec![(old.to_path_buf(), copy.to_path_buf())];

    while let Some((originals, copies)) = folders.pop() {
        let Some(entries) = absent_as_none(fs::read_dir(&copies))? else {
            continue;
        };

        for entry in entries {
            let entry = entry?;
            let original = originals.join(entry.file_name());

            match fs::symlink_metadata(&original) {
                Ok(_) if entry.file_type()?.is_dir() => folders.push((original, entry.path())),
                Ok(_) => {}
                Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(false),
                Err(error) => return Err(error),
            }
        }
    }

    Ok(true)
}
