//! Resets application configs to Garuda's defaults by copying them from
//! `/etc/skel` into the home, as listed in the skel catalog.
//!
//! What a reset overwrites is renamed to `<name>.bak-<YYYYMMDD-HHMMSS>`
//! first, in local time. A file equal to its skel copy is left alone.
//!
//! Runs as the user and blocks. The app calls it inside `spawn_blocking`.
//! Both roots are parameters, so tests use temporary folders.

pub mod shelf;
mod stamp;
#[cfg(test)]
mod tests;

use std::ffi::OsString;
use std::os::unix::fs::{PermissionsExt as _, symlink};
use std::path::{Path, PathBuf};
use std::{fs, io};

use jiff::ZonedDateTime;
use toolbox_catalog::SkelEntry;

/// How many files and folders a reset wrote in the home, and how many of
/// them replaced one it backed up.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct ResetReport {
    pub copied: usize,
    pub backups: usize,
}

#[derive(Debug, thiserror::Error)]
pub(crate) enum SkelError {
    /// A folder on the way to a target is a link that leads out of the home
    /// or nowhere. Checked for every file before anything changes.
    #[error("{}: link leads out of the home folder", path.display())]
    LinkLeavesHome { path: PathBuf },
    #[error("{}: {error}", path.display())]
    Io { path: PathBuf, error: io::Error },
}

pub(crate) fn available<'specs>(
    specs: &'specs [SkelEntry],
    skel_root: &Path,
) -> Vec<&'specs SkelEntry> {
    specs
        .iter()
        .filter(|entry| {
            entry
                .files()
                .iter()
                .any(|file| fs::symlink_metadata(skel_root.join(file)).is_ok())
        })
        .collect()
}

/// Creates missing folders. An existing target is renamed to
/// `<target>.bak-<YYYYMMDD-HHMMSS>` (`now` on its clock) first. Skel files
/// that do not exist are skipped, targets equal to them are left alone.
///
/// # Errors
///
/// [`SkelError::LinkLeavesHome`] before anything changes, when a folder on
/// the way to a target is a link out of `home`. [`SkelError::Io`] when a
/// file operation fails, which can leave the targets before it reset.
pub(crate) fn reset(
    entry: &SkelEntry,
    skel_root: &Path,
    home: &Path,
    now: &ZonedDateTime,
) -> Result<ResetReport, SkelError> {
    let real_home = fs::canonicalize(home).map_err(|error| io_error(home, error))?;
    let mut report = ResetReport::default();
    let mut present = Vec::new();

    for relative in entry.files() {
        let source = skel_root.join(relative);

        match fs::symlink_metadata(&source) {
            Ok(_) => {
                check_inside(home, &real_home, relative)?;
                present.push(relative);
            }
            Err(error) if error.kind() == io::ErrorKind::NotFound => {}
            Err(error) => return Err(io_error(&source, error)),
        }
    }

    let stamp = stamp::backup_stamp(now);

    for relative in present {
        let target = home.join(relative);

        if same(&skel_root.join(relative), &target) {
            continue;
        }

        if back_up(&target, &stamp)? {
            report.backups += 1;
        }

        if let Some(parent) = target.parent() {
            fs::create_dir_all(parent).map_err(|error| io_error(parent, error))?;
        }

        copy(&skel_root.join(relative), &target)?;
        tracing::info!("reset {} from the skel defaults", target.display());
        report.copied += 1;
    }

    Ok(report)
}

/// Fails when a folder on the way from `home` to `relative` is a link that
/// leads out of `real_home` or nowhere. The last component may be a link:
/// the reset renames it instead of following it.
fn check_inside(home: &Path, real_home: &Path, relative: &Path) -> Result<(), SkelError> {
    let mut path = home.to_path_buf();
    let mut folders = relative.components().peekable();

    while let Some(component) = folders.next() {
        if folders.peek().is_none() {
            break;
        }

        path.push(component);

        match fs::symlink_metadata(&path) {
            Ok(metadata) if metadata.file_type().is_symlink() => {
                let inside = fs::canonicalize(&path).is_ok_and(|real| real.starts_with(real_home));

                if !inside {
                    return Err(SkelError::LinkLeavesHome { path });
                }
            }
            Ok(_) => {}
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(()),
            Err(error) => return Err(io_error(&path, error)),
        }
    }

    Ok(())
}

/// Whether there was a file or folder to back up.
fn back_up(target: &Path, stamp: &str) -> Result<bool, SkelError> {
    match fs::symlink_metadata(target) {
        Ok(_) => {}
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(false),
        Err(error) => return Err(io_error(target, error)),
    }

    let mut base = OsString::from(target.as_os_str());

    base.push(format!(".bak-{stamp}"));

    let mut backup = PathBuf::from(&base);
    let mut counter = 0_u32;

    // A second reset within the same second must not replace the first backup.
    while fs::symlink_metadata(&backup).is_ok() {
        counter += 1;

        let mut name = base.clone();

        name.push(format!("-{counter}"));
        backup = PathBuf::from(name);
    }

    fs::rename(target, &backup).map_err(|error| io_error(target, error))?;
    tracing::info!("backed up {} to {}", target.display(), backup.display());
    Ok(true)
}

fn copy(source: &Path, target: &Path) -> Result<(), SkelError> {
    let metadata = fs::symlink_metadata(source).map_err(|error| io_error(source, error))?;
    let kind = metadata.file_type();

    if kind.is_symlink() {
        let link = fs::read_link(source).map_err(|error| io_error(source, error))?;

        symlink(link, target).map_err(|error| io_error(target, error))?;
    } else if kind.is_dir() {
        fs::create_dir_all(target).map_err(|error| io_error(target, error))?;

        for item in fs::read_dir(source).map_err(|error| io_error(source, error))? {
            let child = item.map_err(|error| io_error(source, error))?;

            copy(&child.path(), &target.join(child.file_name()))?;
        }

        fs::set_permissions(target, metadata.permissions())
            .map_err(|error| io_error(target, error))?;
    } else if metadata.is_file() {
        fs::copy(source, target).map_err(|error| io_error(target, error))?;
    } else {
        tracing::warn!(
            "skipped {}: neither file, folder nor link",
            source.display()
        );
    }

    Ok(())
}

/// Whether `target` holds what `source` holds: the same link, or the same
/// permissions and the same bytes, or a folder with the same names that
/// are the same each. A read that fails counts as different, so the reset
/// goes on.
fn same(source: &Path, target: &Path) -> bool {
    let (Ok(from), Ok(to)) = (fs::symlink_metadata(source), fs::symlink_metadata(target)) else {
        return false;
    };

    if from.is_symlink() && to.is_symlink() {
        return fs::read_link(source)
            .is_ok_and(|link| fs::read_link(target).is_ok_and(|other| other == link));
    }

    if from.permissions().mode() & 0o7777 != to.permissions().mode() & 0o7777 {
        return false;
    }

    if from.is_file() && to.is_file() {
        return fs::read(source)
            .is_ok_and(|bytes| fs::read(target).is_ok_and(|other| other == bytes));
    }

    from.is_dir() && to.is_dir() && same_folders(source, target)
}

fn same_folders(source: &Path, target: &Path) -> bool {
    let names = |folder: &Path| -> Option<Vec<OsString>> {
        // toolbox-lint: allow(lost-read-error) A folder that cannot be read counts as different, so the reset goes on.
        let mut names = fs::read_dir(folder)
            .ok()?
            .map(|item| item.map(|item| item.file_name()))
            .collect::<io::Result<Vec<_>>>()
            .ok()?;

        names.sort();
        Some(names)
    };

    let Some(from) = names(source) else {
        return false;
    };

    names(target).is_some_and(|to| to == from)
        && from
            .iter()
            .all(|name| same(&source.join(name), &target.join(name)))
}

fn io_error(path: &Path, error: io::Error) -> SkelError {
    SkelError::Io {
        path: path.to_path_buf(),
        error,
    }
}
