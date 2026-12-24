//! Which file an edit is of, and the write that ends it. A root-owned
//! file goes back through the helper, a file of the user is written by
//! the app as the user.

use std::fmt;

use toolbox_plan::{
    ConfigText, ConfigWrite, Fingerprint, HomePath, HomeWrite, WritableConfigPath, home_backup,
};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum EditedFile {
    /// Proven writable when the edit starts, so the refusal shows before
    /// the user edits a copy the helper would never write.
    Root(WritableConfigPath),
    Home(HomePath),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum EditWrite {
    Root(ConfigWrite),
    Home(HomeWrite),
}

impl EditedFile {
    /// The last component, which names the private copy.
    pub fn file_name(&self) -> &str {
        let path = match self {
            Self::Root(path) => path.path().as_str(),
            Self::Home(path) => path.as_str(),
        };

        path.rsplit_once('/').map_or(path, |(_, name)| name)
    }

    pub fn backup(&self) -> String {
        match self {
            Self::Root(path) => format!("/{}", path.path().backup()),
            Self::Home(path) => {
                format!("~/{}", home_backup(path))
            }
        }
    }

    pub fn write(&self, content: ConfigText, original: Fingerprint) -> EditWrite {
        match self {
            Self::Root(path) => EditWrite::Root(ConfigWrite::new(path.clone(), content, original)),
            Self::Home(path) => EditWrite::Home(HomeWrite {
                path: path.clone(),
                content,
                original,
            }),
        }
    }
}

impl From<WritableConfigPath> for EditedFile {
    fn from(path: WritableConfigPath) -> Self {
        Self::Root(path)
    }
}

impl From<HomePath> for EditedFile {
    fn from(path: HomePath) -> Self {
        Self::Home(path)
    }
}

/// The path as the user reads it: absolute, or below `~/`.
impl fmt::Display for EditedFile {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Root(path) => path.path().fmt(f),
            Self::Home(path) => path.fmt(f),
        }
    }
}
