//! The rows the Maintenance page offers from `/etc/skel`, and the reset
//! that copies them. `toolbox_services::shelf::Shelf` holds the choice.

#[cfg(test)]
mod tests;

use std::path::{Path, PathBuf};
use std::{fs, io};

use jiff::ZonedDateTime;
use toolbox_catalog::{SkelCatalog, SkelEntry};
use toolbox_plan::EntryId;

/// `files` are full skel paths, for the confirmation that lists what gets replaced.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SkelRow {
    pub entry: EntryId,
    pub name: String,
    pub files: Vec<String>,
    /// The same files in the home folder, such as `~/.bashrc`, which a
    /// reset replaces and backs up.
    pub targets: Vec<String>,
}

/// What the last reset did. `done` is false until one ran. `failed` holds
/// the names of the entries that could not be reset.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Outcome {
    pub done: bool,
    pub copied: usize,
    /// The copied files the home lacked, so no backup was made of them.
    pub created: usize,
    pub failed: Vec<String>,
}

/// A file a reset copies, relative to the skel folder and the home.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Pending {
    pub file: PathBuf,
    pub copying: Copying,
}

/// What a reset does to the home's copy of a file.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Copying {
    /// The home lacks the file.
    New,
    /// The home's own file is kept as a backup first.
    Replacing,
}

impl Outcome {
    /// A reset that ended without copying: every entry counts as failed.
    pub fn stopped(entries: &[SkelEntry]) -> Self {
        Self {
            done: true,
            copied: 0,
            created: 0,
            failed: entries
                .iter()
                .map(|entry| entry.name().to_owned())
                .collect(),
        }
    }
}

/// Copies `entries` from `skel_root` into `home`. Blocks while it copies
/// whole folders, so it runs off the GUI thread.
pub fn reset(entries: &[SkelEntry], skel_root: &Path, home: &Path) -> Outcome {
    let mut outcome = Outcome {
        done: true,
        ..Outcome::default()
    };

    let now = ZonedDateTime::now();
    for entry in entries {
        match super::reset(entry, skel_root, home, &now) {
            Ok(report) => {
                let created = report.copied.len().saturating_sub(report.backups.len());
                outcome.copied = outcome.copied.saturating_add(report.copied.len());
                outcome.created = outcome.created.saturating_add(created);
            }
            Err(error) => {
                tracing::error!("cannot reset {}: {error}", entry.id());
                outcome.failed.push(entry.name().to_owned());
            }
        }
    }

    tracing::info!(
        "reset {} settings files from {}",
        outcome.copied,
        skel_root.display()
    );
    outcome
}

/// Whether a reset of `files` replaces a file of the home, so it keeps a
/// backup.
pub fn replaces_any<'a>(files: impl IntoIterator<Item = &'a Pending>) -> bool {
    files
        .into_iter()
        .any(|file| file.copying == Copying::Replacing)
}

/// The files of `entry` a reset would copy: those the skel folder has and
/// the home lacks or holds otherwise.
pub fn pending(entry: &SkelEntry, skel_root: &Path, home: &Path) -> Vec<Pending> {
    entry
        .files()
        .iter()
        .filter(|file| {
            let source = skel_root.join(file);
            fs::symlink_metadata(&source).is_ok() && !super::same(&source, &home.join(file))
        })
        .map(|file| {
            let lacking = fs::symlink_metadata(home.join(file))
                .is_err_and(|error| error.kind() == io::ErrorKind::NotFound);

            let copying = if lacking {
                Copying::New
            } else {
                Copying::Replacing
            };

            Pending {
                file: file.clone(),
                copying,
            }
        })
        .collect()
}

pub fn offered(catalog: &SkelCatalog, skel_root: &Path) -> Vec<SkelRow> {
    super::available(catalog.entries(), skel_root)
        .into_iter()
        .map(|entry| SkelRow {
            entry: entry.id().clone(),
            name: entry.name().to_owned(),
            files: entry
                .files()
                .iter()
                .map(|file| skel_root.join(file).display().to_string())
                .collect(),
            targets: entry
                .files()
                .iter()
                .map(|file| format!("~/{}", file.display()))
                .collect(),
        })
        .collect()
}
