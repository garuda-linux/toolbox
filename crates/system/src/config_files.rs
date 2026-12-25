//! A root-owned file is read as the user when the user may read it, with
//! the code the helper uses, so both refuse the same files. Only when the
//! system denies the read does the helper hand the text out, after an
//! administrator's password.

mod copies;
mod editing;
#[cfg(test)]
mod tests;

use core::sync::atomic::AtomicBool;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Arc;
use std::{fs, io};

pub use copies::{EditFolder, EditFolderError};
pub use editing::{DryRunEditor, Editing, SystemEditor};
use toolbox_exec::{ConfigRead, MAX_FOLDER_FILES, ReadError, inspect, read_config_file};
use toolbox_plan::protocol::MAX_LINE_BYTES;
use toolbox_plan::{
    ConfigEntryLocation, ConfigFileName, ConfigFilePath, Editor, FetchAnswer, FetchRefusal,
    HomePath,
};
use toolbox_state::configs::{ConfigEntrySpec, Found, Link, Listing};

use crate::files;
use crate::pkexec::{self, HelperError, HelperRun};
use crate::user_configs::env_home;

pub trait HelperFetch: Send + Sync {
    /// The command that prints one [`FetchAnswer`] line for `path`.
    fn fetch_command(&self, path: &ConfigFilePath) -> Command;
}

impl<H> HelperFetch for Arc<H>
where
    H: HelperFetch + ?Sized,
{
    fn fetch_command(&self, path: &ConfigFilePath) -> Command {
        H::fetch_command(self, path)
    }
}

#[derive(Clone, Debug, thiserror::Error)]
pub enum ConfigReadError {
    #[error("the file is refused ({})", .0.into_str())]
    Refused(FetchRefusal),
    #[error("the helper did not run: {0}")]
    NotRun(pkexec::Refusal),
    #[error("the helper brought no answer")]
    Failed(#[source] HelperError),
    /// The user may read the file, yet it could not be read.
    #[error("the file is unreadable")]
    Unreadable(#[source] Arc<io::Error>),
    #[error("the read was cancelled")]
    Cancelled,
}

/// A read error compares by its kind, as `std::io::Error` has no equality
/// of its own.
impl PartialEq for ConfigReadError {
    fn eq(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::Refused(one), Self::Refused(two)) => one == two,
            (Self::NotRun(one), Self::NotRun(two)) => one == two,
            (Self::Failed(one), Self::Failed(two)) => one == two,
            (Self::Unreadable(one), Self::Unreadable(two)) => one.kind() == two.kind(),
            (Self::Cancelled, Self::Cancelled) => true,
            (
                Self::Refused(_)
                | Self::NotRun(_)
                | Self::Failed(_)
                | Self::Unreadable(_)
                | Self::Cancelled,
                _,
            ) => false,
        }
    }
}

impl Eq for ConfigReadError {}

/// Every call blocks.
pub trait ConfigFileSource: Send + Sync {
    fn listing(&self, entries: &[ConfigEntrySpec]) -> Listing;

    /// The real path it was read at, where its symlinks lead.
    ///
    /// # Errors
    ///
    /// [`ConfigReadError`] when the file is refused, the user is not
    /// authorized, the read fails or `cancel` ended it.
    fn read(
        &self,
        path: &ConfigFilePath,
        cancel: &Arc<AtomicBool>,
    ) -> Result<ConfigRead, ConfigReadError>;

    fn installed(&self, editor: Editor) -> bool;

    fn home_file(&self, path: &HomePath) -> Option<PathBuf>;
}

#[derive(Debug)]
pub struct SystemConfigFiles<H> {
    root: PathBuf,
    home: Option<PathBuf>,
    helper: H,
}

impl<H> SystemConfigFiles<H> {
    #[must_use = "the adapter does nothing until asked"]
    pub fn system(helper: H) -> Self {
        Self {
            root: PathBuf::from("/"),
            home: env_home(),
            helper,
        }
    }

    /// Reads below `root` and `home`, for tests.
    #[must_use = "the adapter does nothing until asked"]
    pub fn new(root: impl Into<PathBuf>, home: impl Into<PathBuf>, helper: H) -> Self {
        Self {
            root: root.into(),
            home: Some(home.into()),
            helper,
        }
    }

    fn found(&self, entry: &ConfigEntrySpec) -> Option<Found> {
        match &entry.location {
            ConfigEntryLocation::Home(path) => home_entry(
                &self.home.as_ref()?.join(path.as_str()),
                path,
                entry.directory,
            ),
            ConfigEntryLocation::Root(path) => root_entry(&self.root, path, entry.directory),
        }
    }
}

impl<H> ConfigFileSource for SystemConfigFiles<H>
where
    H: HelperFetch,
{
    fn listing(&self, entries: &[ConfigEntrySpec]) -> Listing {
        let mut listing = Listing::default();

        for entry in entries {
            if let Some(found) = self.found(entry) {
                listing.insert(entry.id.clone(), found);
            }
        }

        listing
    }

    fn read(
        &self,
        path: &ConfigFilePath,
        cancel: &Arc<AtomicBool>,
    ) -> Result<ConfigRead, ConfigReadError> {
        match read_config_file(&self.root, path) {
            Ok(read) => Ok(read),
            Err(ReadError::Refused(reason)) => Err(ConfigReadError::Refused(reason)),
            Err(ReadError::Failed(error)) if error.kind() == io::ErrorKind::PermissionDenied => {
                tracing::info!("{path} is kept from the user, asking the helper");
                fetch(self.helper.fetch_command(path), cancel)
            }
            Err(ReadError::Failed(error)) => Err(ConfigReadError::Unreadable(Arc::new(error))),
        }
    }

    fn installed(&self, editor: Editor) -> bool {
        // The real system also finds an editor in the user's PATH, as the
        // Console runs it. A test root has only its own files.
        if self.root == Path::new("/") {
            return toolbox_exec::locate_editor(editor.program()).is_some();
        }

        editor.program().below(&self.root).is_file()
    }

    fn home_file(&self, path: &HomePath) -> Option<PathBuf> {
        self.home.as_ref().map(|home| home.join(path.as_str()))
    }
}

/// Symlinks are followed: dotfile managers link the files in `~/.config`,
/// and the user's own rights are the only limit.
fn home_entry(path: &Path, relative: &HomePath, directory: bool) -> Option<Found> {
    let metadata = files::present(path, fs::metadata(path))?;

    if metadata.is_file() {
        return Some(Found::File { link: None });
    }

    if !metadata.is_dir() || !directory {
        return None;
    }

    let mut names: Vec<ConfigFileName> = files::present(path, fs::read_dir(path))?
        .flatten()
        .filter(|file| file.path().is_file())
        .filter_map(|file| file.file_name().into_string().ok())
        .filter(|name| HomePath::new(format!("{}/{name}", relative.as_str())).is_ok())
        .filter_map(|name| ConfigFileName::new(name).ok())
        .collect();

    names.sort();
    names.truncate(MAX_FOLDER_FILES);
    Some(Found::Folder(names))
}

/// A path the user cannot see counts as missing, as existence cannot be told.
/// A symlink shows where it leads, the way the helper follows it.
fn root_entry(root: &Path, path: &ConfigFilePath, directory: bool) -> Option<Found> {
    match inspect(root, path) {
        toolbox_exec::Found::File { link } => Some(Found::File {
            link: link.as_ref().map(Link::to),
        }),
        toolbox_exec::Found::Link { target, reason } => Some(Found::File {
            link: Some(Link {
                target,
                refusal: Some(reason),
            }),
        }),
        toolbox_exec::Found::Folder { files, link: _ } if directory => Some(Found::Folder(
            files
                .into_iter()
                .filter(|name| path.join(name).is_ok())
                .filter_map(|name| ConfigFileName::new(name).ok())
                .collect(),
        )),
        // A link where the catalog has a file is worth a line that says
        // why it cannot be edited. A plain folder there is just no file.
        toolbox_exec::Found::Folder {
            files: _,
            link: Some(target),
        } => Some(Found::File {
            link: Some(Link::refused(target.as_str(), FetchRefusal::NotRegular)),
        }),
        toolbox_exec::Found::Folder {
            files: _,
            link: None,
        }
        | toolbox_exec::Found::Missing
        | toolbox_exec::Found::Hidden
        | toolbox_exec::Found::Other => None,
    }
}

/// The content is validated while decoding, so anything else is refused whole.
fn fetch(mut command: Command, cancel: &Arc<AtomicBool>) -> Result<ConfigRead, ConfigReadError> {
    let line = match pkexec::ask(&mut command, MAX_LINE_BYTES, cancel) {
        HelperRun::Answered(line) => line,
        HelperRun::Refused(refusal) => return Err(ConfigReadError::NotRun(refusal.into())),
        HelperRun::Failed(reason) => return Err(ConfigReadError::Failed(reason)),
        HelperRun::Cancelled => return Err(ConfigReadError::Cancelled),
    };

    let answer = FetchAnswer::parse(line.trim_end())
        .inspect_err(|error| tracing::warn!("the config file answer skipped: {error}"))
        .map_err(|_not_a_file| ConfigReadError::Failed(HelperError::Unreadable))?;

    match answer {
        FetchAnswer::Text { path, content } => Ok(ConfigRead { path, content }),
        FetchAnswer::Refused { reason } => Err(ConfigReadError::Refused(reason)),
    }
}
