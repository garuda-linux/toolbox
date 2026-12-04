//! Makes what makepkg built ready for `pacman -U` as root. The run's folder is
//! reached without following a link, every folder and file on the way must be
//! the user's own and closed to others, and the files are copied into root's
//! store so nothing is swapped after the check.

pub mod build;
pub mod review;
pub mod route;
#[cfg(test)]
mod tests;

use core::ffi::CStr;
use std::ffi::CString;
use std::fs::File;
use std::io;
use std::os::fd::OwnedFd;
use std::path::{Path, PathBuf};

use rustix::fs::{AtFlags, FileType, FlockOperation, Mode, OFlags};
use rustix::io::Errno;
use toolbox_plan::procedure::{Command, Program};
use toolbox_plan::protocol::Outcome;
use toolbox_plan::{
    AUR_STORE, AccountId, BuildRun, Caller, InstallReason, PackageName, TargetList,
};

use self::route::owned_and_closed;
use crate::secure::{self, DIR_FLAGS, READ_FLAGS};

/// Without `NONBLOCK` a fifo in the place of a package would hold the
/// helper at the open.
const PACKAGE_READ: OFlags = READ_FLAGS.union(OFlags::NONBLOCK);

const CREATE_FLAGS: OFlags = OFlags::WRONLY
    .union(OFlags::CREATE)
    .union(OFlags::EXCL)
    .union(OFlags::NOFOLLOW)
    .union(OFlags::CLOEXEC);

const PACKAGE_MODE: Mode = Mode::RUSR
    .union(Mode::WUSR)
    .union(Mode::RGRP)
    .union(Mode::ROTH);

const PACKAGE_SUFFIX: &str = ".pkg.tar";

/// The endings `PKGEXT` may give a package. A signature or a half written
/// file beside it has another ending and is no package.
const COMPRESSIONS: [&str; 9] = [
    "", ".zst", ".xz", ".gz", ".bz2", ".lz4", ".lzo", ".lz", ".Z",
];

#[derive(Clone, Copy, Debug)]
pub struct Install<'step> {
    pub run: &'step BuildRun,
    pub packages: &'step TargetList<PackageName>,
    pub reason: InstallReason,
}

#[derive(Debug, thiserror::Error)]
pub enum StageError {
    #[error("{0} does not belong to the user who asked")]
    Foreign(String),
    #[error("{0} may be written by other users")]
    Shared(String),
    #[error("{0} is no regular file")]
    NotRegular(String),
    #[error("another install of built packages is using /{AUR_STORE}")]
    Busy,
    #[error("{0} in /{AUR_STORE} is no folder of a build run")]
    NoRunFolder(String),
    #[error("no package file was built for {0}")]
    NotBuilt(PackageName),
    #[error("more than one package file was built for {0}")]
    Ambiguous(PackageName),
    #[error("user id {0} has no account in /etc/passwd")]
    NoAccount(u32),
    /// The helper learns the caller from its stdin socket. Started any other
    /// way it does not know whose home to read.
    #[error("the helper does not know who asked, so it reads no built package")]
    NoCaller,
    #[error("{name}: {error}")]
    At { name: String, error: io::Error },
}

impl StageError {
    fn at<E>(name: &str) -> impl FnOnce(E) -> Self
    where
        E: Into<io::Error>,
    {
        move |error| Self::At {
            name: name.to_owned(),
            error: error.into(),
        }
    }
}

/// The package a file of makepkg holds, from `<name>-<pkgver>-<pkgrel>-<arch>.pkg.tar`
/// and one of [`COMPRESSIONS`].
/// pkgver, pkgrel and arch hold no `-`, so the name is all before them.
fn package_of(file: &str) -> Option<&str> {
    let stem = COMPRESSIONS
        .iter()
        .find_map(|compression| file.strip_suffix(compression)?.strip_suffix(PACKAGE_SUFFIX))?;

    let mut fields = stem.rsplitn(4, '-');
    let (_arch, _rel, _version) = (fields.next()?, fields.next()?, fields.next()?);

    fields.next().filter(|name| !name.is_empty())
}

/// Stages what `caller` built, hands the copies to `pacman`, and removes
/// them again whatever pacman did.
///
/// # Errors
///
/// [`StageError`] when there is no caller or staging fails.
pub fn install(
    root: &Path,
    caller: Option<Caller>,
    built: Install<'_>,
    pacman: impl FnOnce(&Command) -> Outcome,
) -> Result<Outcome, StageError> {
    let caller = caller.ok_or(StageError::NoCaller)?;
    let home = route::home_entry(root, caller.account())?;
    let _held = hold_store(root)?;
    let copies = stage(root, caller, &home, built.run, built.packages).inspect_err(|_| {
        // A copy that failed halfway leaves a part of it.
        if let Err(error) = unstage(root, built.run) {
            tracing::warn!("the copies of build run {} stay: {error}", built.run);
        }
    })?;

    let command = Command::new(Program::Pacman)
        .arg("-U")
        .args(built.reason.pacman_flag())
        .args(["--noconfirm", "--"])
        .args(copies.iter().map(|copy| copy.display().to_string()));

    let outcome = pacman(&command);

    if let Err(error) = unstage(root, built.run) {
        tracing::warn!("the copies of build run {} stay: {error}", built.run);
    }

    Ok(outcome)
}

/// The store, locked until the descriptor closes. Every stage empties the
/// whole store, so a second helper would take the first one's copies away
/// before pacman read them.
///
/// The store is root's alone: whoever can open a folder can lock it, and a
/// lock held by any user would keep every install out.
fn hold_store(root: &Path) -> Result<OwnedFd, StageError> {
    let shown = format!("/{AUR_STORE}");
    let store = secure::create_dirs(root, Path::new(AUR_STORE)).map_err(StageError::at(&shown))?;
    rustix::fs::fchmod(&store, Mode::RWXU).map_err(StageError::at(&shown))?;

    match rustix::fs::flock(&store, FlockOperation::NonBlockingLockExclusive) {
        Ok(()) => Ok(store),
        Err(Errno::WOULDBLOCK) => Err(StageError::Busy),
        Err(error) => Err(StageError::at(&shown)(error)),
    }
}

/// Copies the one file `run` built per package from the run's folder below
/// `home` into root's store, and returns the copies as seen from `root`.
///
/// # Errors
///
/// [`StageError`] when a folder or file is not `caller`'s own, is writable
/// by others or is a link, or a package has no single file.
pub fn stage(
    root: &Path,
    caller: Caller,
    home: &Path,
    run: &BuildRun,
    packages: &TargetList<PackageName>,
) -> Result<Vec<PathBuf>, StageError> {
    let uid = caller.account();
    let built = built_folder(root, uid, home, run)?;
    let files = secure::regular_files(&built).map_err(StageError::at(run.as_str()))?;

    // Every file is opened and checked before the first copy is made, so a
    // refusal leaves nothing in root's store.
    let chosen = packages
        .iter()
        .map(|package| {
            let name = only_file(&files, package)?;
            Ok((name, checked(&built, name, uid)?))
        })
        .collect::<Result<Vec<(&String, OwnedFd)>, StageError>>()?;

    empty_store(root)?;
    let relative = Path::new(AUR_STORE).join(run.as_str());
    let shown = Path::new("/").join(&relative);
    let store = secure::create_dirs(root, &relative)
        .map_err(StageError::at(&shown.display().to_string()))?;

    chosen
        .into_iter()
        .map(|(name, source)| {
            copy(source, &store, name)?;
            Ok(shown.join(name))
        })
        .collect()
}

/// Removes the copies of `run` and their folder. Nothing to remove is fine.
///
/// # Errors
///
/// When the store or a copy cannot be removed.
fn unstage(root: &Path, run: &BuildRun) -> Result<(), StageError> {
    let Some(store) = open_store(root)? else {
        return Ok(());
    };

    let name = CString::new(run.as_str())
        .map_err(io::Error::other)
        .map_err(StageError::at(run.as_str()))?;

    remove_run_folder(&store, &name)
}

/// Removes every run folder of the store, also those of other runs a crash
/// left behind.
///
/// # Errors
///
/// [`StageError`] when the store holds anything but run folders of regular
/// files, or removal fails.
fn empty_store(root: &Path) -> Result<(), StageError> {
    let Some(store) = open_store(root)? else {
        return Ok(());
    };

    for name in entries(&store).map_err(StageError::at(&format!("/{AUR_STORE}")))? {
        remove_run_folder(&store, &name)?;
    }

    Ok(())
}

fn open_store(root: &Path) -> Result<Option<OwnedFd>, StageError> {
    match secure::open_dir(root, Path::new(AUR_STORE)) {
        Ok(store) => Ok(Some(store)),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(StageError::at(&format!("/{AUR_STORE}"))(error)),
    }
}

/// The names in `dir` but `.` and `..`, as bytes: a name that is no UTF-8
/// is removed or refused too.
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

fn remove_run_folder(store: &OwnedFd, name: &CStr) -> Result<(), StageError> {
    let shown = name.to_string_lossy();

    match rustix::fs::statat(store, name, AtFlags::SYMLINK_NOFOLLOW) {
        Ok(stat) if FileType::from_raw_mode(stat.st_mode) == FileType::Directory => {}
        Ok(_) => return Err(StageError::NoRunFolder(shown.into_owned())),
        Err(Errno::NOENT) => return Ok(()),
        Err(error) => return Err(StageError::at(&shown)(error)),
    }

    let folder = rustix::fs::openat(store, name, DIR_FLAGS, Mode::empty())
        .map_err(StageError::at(&shown))?;

    let files = entries(&folder).map_err(StageError::at(&shown))?;

    for file in &files {
        let stat = rustix::fs::statat(&folder, file, AtFlags::SYMLINK_NOFOLLOW)
            .map_err(StageError::at(&file.to_string_lossy()))?;

        if FileType::from_raw_mode(stat.st_mode) != FileType::RegularFile {
            return Err(StageError::NotRegular(file.to_string_lossy().into_owned()));
        }
    }

    for file in &files {
        rustix::fs::unlinkat(&folder, file, AtFlags::empty())
            .map_err(StageError::at(&file.to_string_lossy()))?;
    }

    rustix::fs::unlinkat(store, name, AtFlags::REMOVEDIR).map_err(StageError::at(&shown))?;
    rustix::fs::fsync(store).map_err(StageError::at(&shown))?;
    Ok(())
}

fn built_folder(
    root: &Path,
    uid: AccountId,
    home: &Path,
    run: &BuildRun,
) -> Result<OwnedFd, StageError> {
    let route = route::walk(root, home, home, uid)?;
    let mut folder = route.folder;

    for part in route.missing {
        folder = open_part(&folder, part, uid)?;
    }

    open_part(&folder, run.as_str(), uid)
}

fn open_part(folder: &OwnedFd, part: &str, uid: AccountId) -> Result<OwnedFd, StageError> {
    let next =
        rustix::fs::openat(folder, part, DIR_FLAGS, Mode::empty()).map_err(StageError::at(part))?;

    owned_and_closed(&next, uid, part)?;

    Ok(next)
}

fn only_file<'files>(
    files: &'files [String],
    package: &PackageName,
) -> Result<&'files String, StageError> {
    let mut found = files
        .iter()
        .filter(|file| package_of(file) == Some(package.as_str()));

    match (found.next(), found.next()) {
        (Some(file), None) => Ok(file),
        (None, _) => Err(StageError::NotBuilt(package.clone())),
        (Some(_), Some(_)) => Err(StageError::Ambiguous(package.clone())),
    }
}

/// The package file `name`, opened once: the checks and the copy read the
/// same file, whatever the name points at later.
fn checked(built: &OwnedFd, name: &str, uid: AccountId) -> Result<OwnedFd, StageError> {
    let source = rustix::fs::openat(built, name, PACKAGE_READ, Mode::empty())
        .map_err(StageError::at(name))?;

    let stat = rustix::fs::fstat(&source).map_err(StageError::at(name))?;

    if FileType::from_raw_mode(stat.st_mode) != FileType::RegularFile {
        return Err(StageError::NotRegular(name.to_owned()));
    }

    owned_and_closed(&source, uid, name)?;
    Ok(source)
}

fn copy(source: OwnedFd, store: &OwnedFd, name: &str) -> Result<(), StageError> {
    let target = rustix::fs::openat(store, name, CREATE_FLAGS, PACKAGE_MODE)
        .map_err(StageError::at(name))?;

    rustix::fs::fchmod(&target, PACKAGE_MODE).map_err(StageError::at(name))?;

    let mut target = File::from(target);
    io::copy(&mut File::from(source), &mut target).map_err(StageError::at(name))?;
    target.sync_all().map_err(StageError::at(name))?;
    Ok(())
}
