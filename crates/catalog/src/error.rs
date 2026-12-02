use std::io;
use std::mem::discriminant;
use std::path::PathBuf;
use std::sync::Arc;

use toolbox_plan::{
    InvalidConfigFilePath, InvalidConfigText, InvalidConfigWord, InvalidHomePath, InvalidName,
    InvalidRgb,
};

use crate::toggles::Check;

#[cfg(test)]
mod tests;

/// Every variant names the file, so the log line points at what to fix.
#[derive(Debug, thiserror::Error)]
pub enum CatalogError {
    /// Shared, so a [`FileProblem`] can keep it.
    #[error("{}: {error}", path.display())]
    Read {
        path: PathBuf,
        #[source]
        error: Arc<io::Error>,
    },
    #[error("{source_name}: {error}")]
    Syntax {
        source_name: String,
        #[source]
        error: toml::de::Error,
    },
    #[error("{source_name}: entry {id:?}: {problem}")]
    Invalid {
        source_name: String,
        id: String,
        problem: Problem,
    },
}

impl CatalogError {
    /// The kind of failure, which the pages put in their own words.
    pub const fn code(&self) -> LoadCode {
        match self {
            Self::Read { path: _, error: _ } => LoadCode::Unreadable,
            Self::Syntax {
                source_name: _,
                error: _,
            } => LoadCode::Syntax,
            Self::Invalid {
                source_name: _,
                id: _,
                problem: _,
            } => LoadCode::Invalid,
        }
    }
}

/// The kind of a failed load, the pages' text is picked by it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LoadCode {
    Unreadable,
    Syntax,
    Invalid,
}

/// The files that failed to load, each with the parts of its message.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LoadProblem {
    pub code: LoadCode,
    /// Every file that failed, in the order the catalogs were loaded.
    pub problems: Vec<FileProblem>,
}

/// A file that failed to load. Its text is the [`CatalogError`] message,
/// the parts are kept apart so the pages can word each one.
#[derive(Clone, Debug, thiserror::Error)]
pub enum FileProblem {
    #[error("{}: {error}", path.display())]
    Read {
        path: PathBuf,
        /// The system's words for why the file cannot be read.
        #[source]
        error: Arc<io::Error>,
    },
    #[error("{source_name}: {error}")]
    Syntax {
        source_name: String,
        /// The parser's words for the damage.
        #[source]
        error: toml::de::Error,
    },
    #[error("{source_name}: entry {id:?}: {problem}")]
    Invalid {
        source_name: String,
        id: String,
        problem: Problem,
    },
}

impl From<&CatalogError> for FileProblem {
    fn from(error: &CatalogError) -> Self {
        match error {
            CatalogError::Read { path, error: cause } => Self::Read {
                path: path.clone(),
                error: Arc::clone(cause),
            },
            CatalogError::Syntax {
                source_name,
                error: cause,
            } => Self::Syntax {
                source_name: source_name.clone(),
                error: cause.clone(),
            },
            CatalogError::Invalid {
                source_name,
                id,
                problem,
            } => Self::Invalid {
                source_name: source_name.clone(),
                id: id.clone(),
                problem: problem.clone(),
            },
        }
    }
}

/// An I/O error has no equality of its own, so two problems count as equal
/// when they are of one kind and read the same.
impl PartialEq for FileProblem {
    fn eq(&self, other: &Self) -> bool {
        discriminant(self) == discriminant(other) && self.to_string() == other.to_string()
    }
}

impl Eq for FileProblem {}

impl From<&CatalogError> for LoadProblem {
    fn from(error: &CatalogError) -> Self {
        Self {
            code: error.code(),
            problems: vec![FileProblem::from(error)],
        }
    }
}

impl LoadProblem {
    /// Every message on its own line, in English.
    pub fn detail(&self) -> String {
        let lines: Vec<String> = self.problems.iter().map(ToString::to_string).collect();
        lines.join("\n")
    }

    /// The first one's code, every failed file kept, `None` when all loaded.
    pub fn joined(loads: Vec<Self>) -> Option<Self> {
        let code = loads.first()?.code;
        let problems = loads.into_iter().flat_map(|load| load.problems).collect();

        Some(Self { code, problems })
    }
}

/// The entry `id` breaks a rule of its catalog, before the catalog's name
/// is added to make a [`CatalogError::Invalid`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EntryProblem {
    pub id: String,
    pub problem: Problem,
}

impl EntryProblem {
    pub fn new(id: impl Into<String>, problem: Problem) -> Self {
        Self {
            id: id.into(),
            problem,
        }
    }

    /// The [`CatalogError::Invalid`] of this entry in the catalog file
    /// `source_name`.
    pub fn in_file(self, source_name: &str) -> CatalogError {
        CatalogError::Invalid {
            source_name: source_name.to_owned(),
            id: self.id,
            problem: self.problem,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum Problem {
    #[error("the id must be lowercase words joined by dashes")]
    BadId,
    #[error("the id is used twice")]
    DuplicateId,
    /// Another entry of the same catalog watches the same state, so one
    /// switch would flip the other.
    #[error("another entry watches {0}")]
    DuplicateCheck(Box<Check>),
    /// Another config file entry points at the same path, so an edit in
    /// one would show in the other.
    #[error("another entry points at {0:?}")]
    DuplicatePath(String),
    /// A group toggle names a group whose members may become root. Joining
    /// and leaving it belongs on the Users page, behind its guards.
    #[error("the group {0:?} grants root, it is changed on the Users page only")]
    AdminGroup(String),
    #[error("empty name")]
    EmptyName,
    #[error("empty title")]
    EmptyTitle,
    #[error("empty description")]
    EmptyDescription,
    /// A bidi override or zero-width character would make the page read
    /// otherwise than the catalog file looks in review.
    #[error("{0:?} holds a hidden character")]
    HiddenCharacter(String),
    #[error("empty icon")]
    EmptyIcon,
    /// A section without entries would show an empty group.
    #[error("no entries")]
    NoEntries,
    #[error(transparent)]
    BadName(#[from] InvalidName),
    #[error("the requires list is empty")]
    EmptyRequirement,
    #[error("requires {0:?}, which is no entry of this catalog")]
    UnknownRequirement(String),
    #[error("requires {0:?} twice")]
    RequirementRepeats(String),
    /// `requires` names the entry's own id, so it could never be changed.
    #[error("the entry requires itself")]
    RequiresItself,
    /// Following `requires` leads back to the start. Holds the ids along the
    /// cycle, starting with the reported entry.
    #[error(
        "the requirements form a cycle: {} -> {}",
        .0.join(" -> "),
        .0.first().map_or("", String::as_str)
    )]
    RequirementCycle(Vec<String>),
    #[error("no files")]
    NoFiles,
    #[error("{0:?} is not below /etc/skel/")]
    OutsideSkel(String),
    #[error("{0:?} contains \"..\"")]
    ParentComponent(String),
    /// A user config path is absolute, climbs out of the home or is empty.
    #[error(transparent)]
    BadHomePath(#[from] InvalidHomePath),
    /// A root-owned config file is relative, climbs, or lies outside the
    /// folders the helper edits.
    #[error(transparent)]
    BadConfigPath(#[from] InvalidConfigFilePath),
    /// A writable root-owned entry is not in `toolbox_plan`'s write table as the
    /// kind it is (file or folder), or a line of the table has no entry.
    #[error(
        "{0:?} must be both a root-owned entry without read_only and a line of toolbox_plan::WRITABLE_CONFIG_FILES or WRITABLE_CONFIG_FOLDERS"
    )]
    NotWritable(String),
    /// A `read_only` entry is a line of the write table or a file in one
    /// of its folders.
    #[error(
        "{0:?} is read_only, so it must be neither a line of toolbox_plan::WRITABLE_CONFIG_FILES or WRITABLE_CONFIG_FOLDERS nor a file in one of those folders"
    )]
    ReadOnlyWritable(String),
    /// `read_only` belongs to a file of the user, which the helper never
    /// writes anyway.
    #[error("read_only needs a root-owned path")]
    ReadOnlyHome,
    /// An INI group, key or value or a JSON key breaks the rule of words.
    #[error(transparent)]
    BadConfigWord(#[from] InvalidConfigWord),
    /// A `user-file` holds text the helper would refuse to write.
    #[error(transparent)]
    BadConfigText(#[from] InvalidConfigText),
    /// A `user-file` without content would write an empty file.
    #[error("empty content")]
    EmptyContent,
    #[error("reload needs a user-file, user-ini or user-json check")]
    ReloadWithoutUserConfig,
    #[error("unknown reload {0:?}, known: kwin")]
    UnknownReload(String),
    #[error("restart-user-units needs a user-file, user-ini or user-json check")]
    RestartWithoutUserConfig,
    #[error("restart-user-units names {0:?} twice")]
    RestartRepeats(String),
    /// An entry for no desktop at all would never show, so `desktop` needs
    /// at least one non-blank name.
    #[error("the desktop list is empty or has an empty name")]
    EmptyDesktop,
    /// `also` adds packages to a package, so it needs a package check.
    #[error("also needs a package check")]
    AlsoWithoutPackage,
    /// An `also` list without packages adds nothing.
    #[error("the also list is empty")]
    EmptyAlso,
    /// `also` names the entry's own package, or one package or unit twice.
    #[error("also names {0:?} twice")]
    AlsoRepeats(String),
    /// A `conflicts` list without ids turns nothing off.
    #[error("the conflicts list is empty")]
    EmptyConflicts,
    #[error("conflicts names {0:?} twice")]
    ConflictRepeats(String),
    #[error("conflicts with {0:?}, which is no entry of this catalog")]
    UnknownConflict(String),
    /// `conflicts` names the entry's own id, so it could never be on.
    #[error("the entry conflicts with itself")]
    ConflictsItself,
    /// `conflicts` names an entry the entry also requires, so turning it
    /// on would turn its own requirement off.
    #[error("conflicts with {0:?}, which it also requires")]
    ConflictsRequirement(String),
    /// `icon` is no plain file name of letters, digits, `.`, `_` and `-`.
    #[error("the icon {0:?} is no plain file name")]
    BadIcon(String),
    #[error("the icon {0:?} is missing from the icon folder")]
    MissingIcon(String),
    /// `glyph` is no freedesktop icon name: lower case letters, digits and
    /// inner dashes.
    #[error("the glyph {0:?} is no freedesktop icon name")]
    BadGlyph(String),
    #[error("the `also` package {0:?} is protected, so the entry could never go off")]
    ProtectedAlso(String),
    /// `url` is no `https` link with a host, or has blanks or control
    /// characters, or is longer than 2048 bytes.
    #[error("the url {0:?} is no plain https link")]
    BadUrl(String),
    #[error(transparent)]
    BadColour(#[from] InvalidRgb),
    /// A terminal palette is all 16 colours or none.
    #[error("ansi has {0} colours, it needs 16")]
    AnsiCount(usize),
    #[error("empty licence")]
    EmptyLicence,
}
