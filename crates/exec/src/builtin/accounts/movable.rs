//! What makes `usermod -d <new> -m` fail after it wrote the new home into
//! `/etc/passwd`, as far as it can be told before.

use std::collections::HashSet;
use std::os::unix::fs::MetadataExt as _;
use std::path::{Path, PathBuf};
use std::{fs, io};

use toolbox_text::{OutsideText, plain, size};

use super::below;

/// The unit of `st_blocks`, whatever the block size of the file system.
const BLOCK: u64 = 512;

#[derive(Debug, thiserror::Error)]
pub(super) enum UnmovableError {
    #[error("the folder {} does not exist. Create it first, then move the home folder", .0.display())]
    MissingParent(PathBuf),
    #[error("the home folder \"{0}\" does not exist, so there are no files to move")]
    MissingHome(OutsideText),
    #[error(
        "the files need {} and {} has {} free, so they are not moved",
        size(*needed),
        parent.display(),
        size(*free)
    )]
    TooLarge {
        needed: u64,
        free: u64,
        parent: PathBuf,
    },
}

/// `new` lies below `root`, `old` is the field of `/etc/passwd`, `None`
/// for an account that is not listed.
pub(super) fn check(root: &Path, new: &Path, old: Option<&str>) -> Result<(), UnmovableError> {
    let parent = new.parent().unwrap_or(new);
    let shown = || Path::new("/").join(parent.strip_prefix(root).unwrap_or(parent));

    if !parent.is_dir() {
        return Err(UnmovableError::MissingParent(shown()));
    }

    let Some(old) = old else {
        return Ok(());
    };

    let folder = below(root, old);

    if old.is_empty() || !folder.is_dir() {
        return Err(UnmovableError::MissingHome(plain(old)));
    }

    // Without an answer the move is tried. It is undone when it fails.
    let Ok(Some((needed, free))) = room(&folder, parent) else {
        return Ok(());
    };

    if needed <= free {
        return Ok(());
    }

    Err(UnmovableError::TooLarge {
        needed,
        free,
        parent: shown(),
    })
}

/// The bytes a copy of `old` needs and the bytes free for it at `parent`.
/// `None` on one file system, where a rename moves the folder, and where
/// the file system does not say how large it is.
///
/// # Errors
///
/// When a folder or the file system cannot be read.
fn room(old: &Path, parent: &Path) -> io::Result<Option<(u64, u64)>> {
    if fs::symlink_metadata(old)?.dev() == fs::metadata(parent)?.dev() {
        return Ok(None);
    }

    let there = rustix::fs::statvfs(parent)?;
    if there.f_blocks == 0 {
        return Ok(None);
    }

    let free = there.f_bavail.saturating_mul(there.f_frsize);
    Ok(Some((used(old)?, free)))
}

/// The bytes of every file below `home`, a file with several names once.
/// The smaller of size and used blocks counts, so neither a sparse file nor
/// a large block refuses a move that fits.
pub(super) fn used(home: &Path) -> io::Result<u64> {
    let mut bytes = 0_u64;
    let mut linked = HashSet::new();
    let mut folders = vec![home.to_path_buf()];

    while let Some(folder) = folders.pop() {
        for entry in fs::read_dir(folder)? {
            let entry = entry?;
            let file = entry.metadata()?;

            if file.is_dir() {
                folders.push(entry.path());
                continue;
            }

            if file.nlink() == 1 || linked.insert((file.dev(), file.ino())) {
                bytes = bytes.saturating_add(file.len().min(file.blocks().saturating_mul(BLOCK)));
            }
        }
    }

    Ok(bytes)
}
