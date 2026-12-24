//! The folders pacman downloads into, which an interrupted download leaves
//! behind in the package cache and `paccache` never removes.

use core::ffi::CStr;
use std::io;
use std::os::fd::OwnedFd;
use std::path::Path;

use rustix::fs::{AtFlags, FileType, Mode};
use rustix::io::Errno;
use toolbox_fs::absent_as_none;
use toolbox_plan::StepId;
use toolbox_plan::procedure::{DATABASE_LOCK, PACKAGE_CACHE};
use toolbox_plan::protocol::Outcome;
use toolbox_text::counted;

use super::{PROC, process_with};
use crate::apply::EventSink;
use crate::report::{failure, note};
use crate::secure::{self, DIR_FLAGS};

/// libalpm makes them with `mkdtemp` from `download-XXXXXX`.
const PREFIX: &str = "download-";
const RANDOM_LENGTH: usize = 6;

pub(super) fn removed(root: &Path, step: StepId, sink: &mut dyn EventSink) -> Outcome {
    let cache = match secure::open_dir(root, Path::new(PACKAGE_CACHE)) {
        Ok(cache) => cache,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Outcome::Skipped,
        // A cache on another disk. `paccache` cleans it through the link.
        Err(error)
            if matches!(
                Errno::from_io_error(&error),
                Some(Errno::LOOP | Errno::NOTDIR)
            ) =>
        {
            let said = format!("/{PACKAGE_CACHE} is behind a link, so interrupted downloads stay");
            return note(step, sink, said, Outcome::Skipped);
        }
        Err(error) => return failure(step, sink, format!("/{PACKAGE_CACHE}: {error}")),
    };

    let folders = match secure::entries(&cache) {
        Ok(names) => names
            .into_iter()
            .filter(|name| is_download(&cache, name))
            .collect::<Vec<_>>(),
        Err(error) => return failure(step, sink, format!("/{PACKAGE_CACHE}: {error}")),
    };

    if folders.is_empty() {
        return Outcome::Skipped;
    }

    match user_of_downloads(root) {
        Ok(None) => {}
        Ok(Some(pid)) => {
            let said = format!("process {pid} uses pacman's files, so interrupted downloads stay");
            return note(step, sink, said, Outcome::Skipped);
        }
        Err(error) => {
            let said = format!("cannot tell whether a download runs: {error}");
            return failure(step, sink, said);
        }
    }

    let failed: Vec<String> = folders
        .iter()
        .filter_map(|name| {
            let error = remove(&cache, name).err()?;
            Some(format!("{}: {error}", name.to_string_lossy()))
        })
        .collect();

    if failed.is_empty() {
        let said = format!(
            "removed {} of interrupted downloads",
            counted(folders.len(), "folder", "folders")
        );

        return note(step, sink, said, Outcome::Succeeded);
    }

    let said = format!("cannot remove from /{PACKAGE_CACHE}: {}", failed.join(", "));
    failure(step, sink, said)
}

/// A link of that name is none, whatever it points to.
fn is_download(cache: &OwnedFd, name: &CStr) -> bool {
    let named = name
        .to_str()
        .ok()
        .and_then(|name| name.strip_prefix(PREFIX))
        .is_some_and(|random| {
            random.len() == RANDOM_LENGTH && random.bytes().all(|byte| byte.is_ascii_alphanumeric())
        });

    named
        && rustix::fs::statat(cache, name, AtFlags::SYMLINK_NOFOLLOW)
            .is_ok_and(|stat| FileType::from_raw_mode(stat.st_mode) == FileType::Directory)
}

/// The process that holds pacman's lock or has a file in a download folder
/// open. The lock alone is not enough: `checkupdates --download` fills the
/// same cache under the lock of its own database.
fn user_of_downloads(root: &Path) -> io::Result<Option<u32>> {
    // As the links of the descriptors name them, with no link on the way.
    let cache = std::fs::canonicalize(root.join(PACKAGE_CACHE))?;
    let lock = absent_as_none(std::fs::canonicalize(root.join(DATABASE_LOCK)))?;

    process_with(&root.join(PROC), |open| {
        lock.as_deref() == Some(open)
            || open
                .strip_prefix(&cache)
                .is_ok_and(|inside| inside.to_string_lossy().starts_with(PREFIX))
    })
}

/// Unlinks what lies in the folder, a link itself and never its target,
/// then the folder. A folder inside fails it: pacman makes none.
fn remove(cache: &OwnedFd, name: &CStr) -> io::Result<()> {
    let folder = rustix::fs::openat(cache, name, DIR_FLAGS, Mode::empty())?;

    for file in secure::entries(&folder)? {
        rustix::fs::unlinkat(&folder, &file, AtFlags::empty())?;
    }

    rustix::fs::unlinkat(cache, name, AtFlags::REMOVEDIR)?;
    Ok(())
}
