//! File writes as root that a symlink cannot redirect. Folders are opened with
//! `openat2`, which refuses symlinks and any step out of the root, and files
//! are created, linked and renamed relative to the folder's descriptor
//! (`toolbox-fs`).

#[cfg(test)]
mod tests;
mod text;

use std::ffi::CString;
use std::fs::File;
use std::io;
use std::os::fd::OwnedFd;
use std::path::{Component, Path, PathBuf};

use rustix::fs::{AtFlags, FileType, Gid, Mode, OFlags, ResolveFlags, Uid};
use rustix::io::Errno;
use toolbox_fs::{Backup, Owner, Permissions, Replace};
use toolbox_plan::MAX_CONFIG_BYTES;

pub use self::text::read_text;

pub const DIR_FLAGS: OFlags = OFlags::DIRECTORY
    .union(OFlags::RDONLY)
    .union(OFlags::NOFOLLOW)
    .union(OFlags::CLOEXEC);

const RESOLVE: ResolveFlags = ResolveFlags::NO_SYMLINKS.union(ResolveFlags::BENEATH);

pub const READ_FLAGS: OFlags = OFlags::RDONLY
    .union(OFlags::NOFOLLOW)
    .union(OFlags::CLOEXEC);

/// 0755, like the folders packages ship below `/etc`.
const DIR_MODE: Mode = Mode::RWXU
    .union(Mode::RGRP)
    .union(Mode::XGRP)
    .union(Mode::ROTH)
    .union(Mode::XOTH);

/// A system file the helper writes: mode 0644 whatever the umask, so
/// pacman run as any user can read it.
const SYSTEM_FILE: Replace<'static> = Replace::new(Permissions::Exactly(
    Mode::RUSR
        .union(Mode::WUSR)
        .union(Mode::RGRP)
        .union(Mode::ROTH),
));

/// FAT refuses `chmod` under a `fmask`, so its mount decides the mode.
const ESP_FILE: Replace<'static> = Replace::new(Permissions::Umask(
    Mode::RUSR
        .union(Mode::WUSR)
        .union(Mode::RGRP)
        .union(Mode::ROTH),
));

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Attributes {
    pub mode: Mode,
    pub owner: Uid,
    pub group: Gid,
}

#[derive(Debug)]
pub struct Regular {
    pub content: Vec<u8>,
    pub attributes: Attributes,
}

#[derive(Debug, thiserror::Error)]
pub enum UnreadableError {
    #[error("the file does not exist")]
    Missing,
    #[error("the file is a symlink, which is never followed")]
    Link,
    #[error("the file is no regular file")]
    NotRegular,
    #[error("the file is too large")]
    TooLarge,
    #[error(transparent)]
    Failed(io::Error),
}

impl Attributes {
    #[must_use = "a replace is only described, nothing is written"]
    pub const fn replace(self) -> Replace<'static> {
        Replace::new(Permissions::Exactly(self.mode)).owned_by(Owner {
            user: self.owner,
            group: self.group,
        })
    }
}

impl From<Errno> for UnreadableError {
    fn from(error: Errno) -> Self {
        match error {
            Errno::NOENT => Self::Missing,
            // What an open without following answers for a symlink.
            Errno::LOOP | Errno::NOTDIR => Self::Link,
            // What an open answers for a socket.
            Errno::NXIO => Self::NotRegular,
            other => Self::Failed(other.into()),
        }
    }
}

#[derive(Debug, thiserror::Error)]
enum PathError {
    #[error("{}: not a plain relative path", .0.display())]
    NotPlain(PathBuf),
    #[error("{0:?}: not a plain file name")]
    NotPlainName(String),
    #[error("{0} has no folder")]
    NoFolder(&'static str),
}

/// Opens `dir` (relative, plain components only) below `root` without
/// following a symlink on the way. `root` itself is trusted: `/` in the
/// helper, a temporary directory in tests.
///
/// # Errors
///
/// When `dir` is not a plain relative path, a component is missing, is a
/// symlink or is not a directory.
pub fn open_dir(root: &Path, dir: &Path) -> io::Result<OwnedFd> {
    plain(dir)?;

    let fd = rustix::fs::open(root, DIR_FLAGS, Mode::empty())?;

    if dir.as_os_str().is_empty() {
        return Ok(fd);
    }

    Ok(rustix::fs::openat2(
        &fd,
        dir,
        DIR_FLAGS,
        Mode::empty(),
        RESOLVE,
    )?)
}

/// Like [`open_dir`], but creates missing components (mode 0755) on the
/// way. An existing symlink is still refused.
///
/// # Errors
///
/// When `dir` is not a plain relative path, a component cannot be created
/// or is a symlink or not a directory.
pub fn create_dirs(root: &Path, dir: &Path) -> io::Result<OwnedFd> {
    plain(dir)?;

    let mut fd = rustix::fs::open(root, DIR_FLAGS, Mode::empty())?;

    // One step at a time: a folder is made below the descriptor of its
    // parent, never through a path a symlink could bend.
    for name in dir.components().map(Component::as_os_str) {
        match rustix::fs::mkdirat(&fd, name, DIR_MODE) {
            Ok(()) | Err(Errno::EXIST) => {}
            Err(error) => return Err(error.into()),
        }

        fd = rustix::fs::openat2(&fd, name, DIR_FLAGS, Mode::empty(), RESOLVE)?;
    }

    Ok(fd)
}

/// `openat2` would accept `a/../b` below the root. The callers name
/// fixed folders, so anything but plain names is a mistake.
fn plain(dir: &Path) -> io::Result<()> {
    if dir
        .components()
        .all(|part| matches!(part, Component::Normal(_)))
    {
        return Ok(());
    }

    Err(io::Error::new(
        io::ErrorKind::InvalidInput,
        PathError::NotPlain(dir.to_path_buf()),
    ))
}

/// A name with a `/` would reach below `dir` and `..` above it, past what
/// `open_dir` refused on the way.
fn plain_name(name: &str) -> io::Result<()> {
    if !name.is_empty() && !name.contains('/') && name != "." && name != ".." {
        return Ok(());
    }

    Err(io::Error::new(
        io::ErrorKind::InvalidInput,
        PathError::NotPlainName(name.to_owned()),
    ))
}

/// The content of `name` in `dir`, `None` when it does not exist. A
/// symlink is refused rather than followed.
///
/// # Errors
///
/// When `name` is no regular file of at most [`MAX_CONFIG_BYTES`] or
/// cannot be read.
fn read_file(dir: &OwnedFd, name: &str) -> io::Result<Option<Vec<u8>>> {
    match read_regular(dir, name, MAX_CONFIG_BYTES) {
        Ok(file) => Ok(Some(file.content)),
        Err(UnreadableError::Missing) => Ok(None),
        Err(UnreadableError::Failed(error)) => Err(error),
        Err(refused @ (UnreadableError::Link | UnreadableError::NotRegular)) => {
            Err(io::Error::new(io::ErrorKind::InvalidInput, refused))
        }
        Err(refused @ UnreadableError::TooLarge) => {
            Err(io::Error::new(io::ErrorKind::FileTooLarge, refused))
        }
    }
}

/// # Errors
///
/// When `path` has no folder or no file name.
pub fn split(path: &'static str) -> io::Result<(&'static Path, &'static str)> {
    let target = Path::new(path);
    let (Some(folder), Some(name)) = (
        target.parent(),
        target.file_name().and_then(|name| name.to_str()),
    ) else {
        return Err(io::Error::other(PathError::NoFolder(path)));
    };

    Ok((folder, name))
}

/// # Errors
///
/// As [`split`] and [`open_dir`].
pub fn open_parent(root: &Path, path: &'static str) -> io::Result<(OwnedFd, &'static str)> {
    let (folder, name) = split(path)?;

    Ok((open_dir(root, folder)?, name))
}

/// Removes `name` from `dir`. A symlink is removed itself, never its
/// target. Returns whether there was something to remove.
///
/// # Errors
///
/// When `name` exists but cannot be removed.
pub fn remove_file(dir: &OwnedFd, name: &str) -> io::Result<bool> {
    let removed = unlink(dir, name)?;

    if removed {
        rustix::fs::fsync(dir)?;
    }

    Ok(removed)
}

/// [`remove_file`] without the sync, for a caller that tells its failure
/// apart.
pub fn unlink(dir: &OwnedFd, name: &str) -> io::Result<bool> {
    plain_name(name)?;

    match rustix::fs::unlinkat(dir, name, AtFlags::empty()) {
        Ok(()) => Ok(true),
        Err(Errno::NOENT) => Ok(false),
        Err(error) => Err(error.into()),
    }
}

/// Replaces `name` in `dir` with `content` as a [`SYSTEM_FILE`], keeping the
/// old file as `backup` when one is named.
///
/// # Errors
///
/// When the write or the sync of the folder fails.
pub fn replace_system_file(
    dir: &OwnedFd,
    name: &str,
    content: &[u8],
    backup: Option<&str>,
) -> io::Result<Backup> {
    plain_name(name)?;
    backup.map_or(Ok(()), plain_name)?;

    let how = backup.map_or(SYSTEM_FILE, |backup| SYSTEM_FILE.with_backup(backup));

    toolbox_fs::replace_at(dir, name, content, &how)?.synced()
}

/// FAT has no hard links, so `old` becomes the backup as a copy.
///
/// # Errors
///
/// When a write or the sync of the folder fails.
pub fn replace_esp_file(
    dir: &OwnedFd,
    name: &str,
    content: &[u8],
    backup: Option<(&str, &[u8])>,
) -> io::Result<()> {
    plain_name(name)?;

    if let Some((backup, old)) = backup {
        plain_name(backup)?;
        toolbox_fs::replace_at(dir, backup, old, &ESP_FILE)?.synced()?;
    }

    toolbox_fs::replace_at(dir, name, content, &ESP_FILE)?
        .synced()
        .map(drop)
}

/// # Errors
///
/// [`UnreadableError`] for anything but a regular file of at most `limit`
/// bytes that can be read.
pub fn read_regular(dir: &OwnedFd, name: &str, limit: usize) -> Result<Regular, UnreadableError> {
    plain_name(name).map_err(UnreadableError::Failed)?;

    // Looked at before it is opened: opening a device or a FIFO can block
    // or do things to it. The look after the open is the one that counts.
    let seen =
        rustix::fs::statat(dir, name, AtFlags::SYMLINK_NOFOLLOW).map_err(UnreadableError::from)?;

    refuse_other_kinds(FileType::from_raw_mode(seen.st_mode))?;

    let fd = rustix::fs::openat(dir, name, READ_FLAGS.union(OFlags::NONBLOCK), Mode::empty())
        .map_err(UnreadableError::from)?;

    let stat = rustix::fs::fstat(&fd).map_err(UnreadableError::from)?;

    refuse_other_kinds(FileType::from_raw_mode(stat.st_mode))?;

    let content = toolbox_fs::read_capped_secret(File::from(fd), limit)
        .map_err(UnreadableError::Failed)?
        .ok_or(UnreadableError::TooLarge)?;

    Ok(Regular {
        content,
        attributes: Attributes {
            mode: Mode::from_raw_mode(stat.st_mode).intersection(toolbox_fs::KEPT_BITS),
            owner: Uid::from_raw(stat.st_uid),
            group: Gid::from_raw(stat.st_gid),
        },
    })
}

/// A symlink is not followed, so it is none.
pub fn is_regular(dir: &OwnedFd, name: &str) -> bool {
    plain_name(name).is_ok()
        && rustix::fs::statat(dir, name, AtFlags::SYMLINK_NOFOLLOW)
            .is_ok_and(|stat| FileType::from_raw_mode(stat.st_mode) == FileType::RegularFile)
}

/// The names of the regular files directly in `dir`, sorted. Symlinks,
/// folders and names that are no UTF-8 are left out.
///
/// # Errors
///
/// When the folder cannot be listed.
pub fn regular_files(dir: &OwnedFd) -> io::Result<Vec<String>> {
    let mut names: Vec<String> = entries(dir)?
        .into_iter()
        .filter_map(|name| name.into_string().ok())
        .filter(|name| is_regular(dir, name))
        .collect();

    names.sort();
    Ok(names)
}

/// The names in `dir` but `.` and `..`, also those that are no UTF-8.
pub fn entries(dir: &OwnedFd) -> io::Result<Vec<CString>> {
    let mut names = Vec::new();

    for entry in rustix::fs::Dir::read_from(dir)? {
        let name = entry?.file_name().to_owned();

        if name.as_bytes() != b"." && name.as_bytes() != b".." {
            names.push(name);
        }
    }

    Ok(names)
}

const fn refuse_other_kinds(kind: FileType) -> Result<(), UnreadableError> {
    match kind {
        FileType::RegularFile => Ok(()),
        FileType::Symlink => Err(UnreadableError::Link),
        FileType::Directory
        | FileType::Fifo
        | FileType::Socket
        | FileType::CharacterDevice
        | FileType::BlockDevice
        | FileType::Unknown => Err(UnreadableError::NotRegular),
    }
}
