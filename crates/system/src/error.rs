//! How a probe fails.

#[cfg(test)]
mod tests;

use core::error::Error;
use core::fmt::{self, Display};
use core::time::Duration;
use std::ffi::OsString;
use std::io;
use std::path::PathBuf;
use std::process::ExitStatus;
use std::sync::Arc;

use toolbox_plan::{InvalidNameError, NameKind, PackageName, Reason};
use toolbox_state::aur::order::OrderError;
use toolbox_state::bootrepair::ListingError;

/// A [`ProbeError::Failed`] reads `probe failed: ` and its
/// [`ProbeError::reason`].
#[derive(Clone, Debug)]
pub enum ProbeError {
    /// The program or file does not exist on this system, for example
    /// pacman on a distribution without it. The app shows the part as not
    /// available instead of as an error.
    Unavailable,
    Failed(SourceError),
}

/// Why a source that exists gave no answer.
#[derive(Clone, Debug, thiserror::Error)]
pub enum SourceError {
    /// The program ended with an error.
    #[error("{command_line} {status}: {stderr}")]
    Command {
        command_line: String,
        status: ExitStatus,
        /// Its first line, without escape sequences.
        stderr: String,
    },
    /// The program gave no answer within `after` and was stopped.
    #[error("{command_line}: no answer within {} s, stopped", after.as_secs_f32())]
    TimedOut {
        command_line: String,
        after: Duration,
    },
    /// The program ended well and printed nothing its reader knows. `line`
    /// is the start of what it said.
    #[error("{command_line} printed something that could not be read: {line}")]
    UnreadableOutput { command_line: String, line: String },
    #[error("{command_line}: {why}")]
    Stopped { command_line: String, why: Stop },
    /// Shared so the error stays `Clone`.
    #[error("{what}: {error}")]
    Json {
        what: Subject,
        error: Arc<serde_json::Error>,
    },
    #[error("{what}: {error}")]
    Invalid { what: Subject, error: ValueError },
    #[error("{what}: {error}")]
    Alpm { what: Subject, error: alpm::Error },
    #[error("{what}: {error}")]
    Syscall {
        what: Subject,
        error: rustix::io::Errno,
    },
    #[error("{what} is not UTF-8: {}", raw.display())]
    NotUtf8 { what: Subject, raw: OsString },
    /// A source that exists names nothing where it should.
    #[error("{0}")]
    Missing(MissingFactError),
    #[error("{} is no file", path.display())]
    NotAFile { path: PathBuf },
    /// libalpm takes C strings, which end at a NUL.
    #[error("{}: NUL in the path", path.display())]
    NulInPath { path: PathBuf },
    /// What was read depends on every configured repository, and the
    /// database of these is missing or broken.
    #[error("the package database is missing or broken for: {names}")]
    UnreadRepositories { names: String },
    /// The thread or task that read the part panicked.
    #[error("the probe panicked")]
    Panicked,
    /// Reading `what` failed. Shared so the error stays `Clone`.
    #[error("{what}: {error}")]
    Io {
        what: Subject,
        error: Arc<io::Error>,
    },
}

/// What a failed read was of.
///
/// Paths, commands and keys are [`Subject::Data`] as the system printed
/// them. The other variants are phrases of this workspace, so the window
/// can word them in each language.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Subject {
    /// A path, a command line, a key or a package name as it came in.
    Data(String),
    /// The local package database of pacman.
    LocalDatabase,
    /// The disks of the system, as the bootloader repair lists them.
    Disks,
    /// The kernel the system runs, named by its release file.
    RunningKernel,
    /// The output of `ip route` that no route list could be read from.
    RouteList,
    /// The build order of an AUR package as paru gave it.
    BuildOrder { package: PackageName },
}

/// Why a program was stopped before its end.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stop {
    Cancelled,
    TooLarge,
}

/// What a source that exists lacks. Each reads as a whole sentence.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum MissingFactError {
    /// The effective user id is not in the process status file.
    #[error("{} names no user id", path.display())]
    UserId { path: PathBuf },
    /// The mount table lists no root filesystem.
    #[error("{} lists no root", path.display())]
    Root { path: PathBuf },
    /// The account file has no line that is an account or a group, though
    /// every system has root in both.
    #[error("{} has no readable line", path.display())]
    Entries { path: PathBuf },
    /// The clock was wrong during the update, or is wrong now.
    #[error("the last update in {} lies in the future", path.display())]
    UpdateAhead { path: PathBuf },
    /// The kernel statistics have no boot time.
    #[error("no boot time in /proc/stat")]
    BootTime,
    /// The OS release file names no kernel release.
    #[error("the kernel names no release")]
    KernelRelease,
}

/// A value the source printed that the workspace's parsers refuse.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum ValueError {
    #[error(transparent)]
    Name(#[from] InvalidNameError),
    #[error(transparent)]
    Listing(#[from] ListingError),
    #[error(transparent)]
    Order(#[from] OrderError),
}

/// The parts of a [`ValueError`]'s sentence, for the window to word.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum InvalidCause {
    /// A name the workspace's rules refuse.
    Name {
        kind: NameKind,
        value: String,
        reason: Reason,
    },
    /// What the device list decoder said.
    Listing { words: String },
    /// An order line that is cut short or not a line of `paru -Po`.
    OrderLine { line: String },
}

impl ValueError {
    pub fn cause(&self) -> InvalidCause {
        match self {
            Self::Name(name) | Self::Order(OrderError::Name(name)) => name_cause(name),
            Self::Listing(listing) => InvalidCause::Listing {
                words: listing.words(),
            },
            Self::Order(OrderError::Line(line)) => InvalidCause::OrderLine {
                line: line.as_str().to_owned(),
            },
        }
    }
}

impl ProbeError {
    /// What went wrong in words, `None` when the source is not there.
    pub fn reason(&self) -> Option<String> {
        match self {
            Self::Unavailable => None,
            Self::Failed(failure) => Some(failure.to_string()),
        }
    }

    pub const fn is_failure(&self) -> bool {
        !matches!(self, Self::Unavailable)
    }

    /// A failed read of `what`, for fakes that stand in for a source.
    #[cfg(any(test, feature = "testing"))]
    pub fn fake(what: impl Into<String>) -> Self {
        Self::Failed(SourceError::Io {
            what: Subject::Data(what.into()),
            error: Arc::new(io::Error::other("fake source")),
        })
    }
}

impl From<SourceError> for ProbeError {
    fn from(failure: SourceError) -> Self {
        Self::Failed(failure)
    }
}

impl Display for ProbeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Unavailable => f.write_str("not available on this system"),
            Self::Failed(failure) => write!(f, "probe failed: {failure}"),
        }
    }
}

/// The failure's words are in the message already, so there is no
/// source.
impl Error for ProbeError {}

impl Display for Subject {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Data(text) => f.write_str(text),
            Self::LocalDatabase => f.write_str("the local database"),
            Self::Disks => f.write_str("the disks"),
            Self::RunningKernel => f.write_str("the running kernel"),
            Self::RouteList => f.write_str("ip printed no route list"),
            Self::BuildOrder { package } => write!(f, "the build order of {package}"),
        }
    }
}

impl Display for Stop {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Cancelled => "cancelled",
            Self::TooLarge => "the program printed too much",
        })
    }
}

impl PartialEq for ProbeError {
    fn eq(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::Unavailable, Self::Unavailable) => true,
            (Self::Failed(ours), Self::Failed(theirs)) => ours == theirs,
            (Self::Unavailable, Self::Failed(_)) | (Self::Failed(_), Self::Unavailable) => false,
        }
    }
}

impl Eq for ProbeError {}

/// An I/O or JSON error has no equality of its own, so an I/O error's kind
/// and a JSON error's category and place decide.
impl PartialEq for SourceError {
    fn eq(&self, other: &Self) -> bool {
        match (self, other) {
            (
                Self::Command {
                    command_line,
                    status,
                    stderr,
                },
                Self::Command {
                    command_line: their_line,
                    status: their_status,
                    stderr: their_stderr,
                },
            ) => command_line == their_line && status == their_status && stderr == their_stderr,
            (
                Self::TimedOut {
                    command_line,
                    after,
                },
                Self::TimedOut {
                    command_line: their_line,
                    after: their_after,
                },
            ) => command_line == their_line && after == their_after,
            (
                Self::Stopped { command_line, why },
                Self::Stopped {
                    command_line: their_line,
                    why: their_why,
                },
            ) => command_line == their_line && why == their_why,
            (
                Self::Json { what, error },
                Self::Json {
                    what: their_what,
                    error: theirs,
                },
            ) => {
                what == their_what
                    && error.classify() == theirs.classify()
                    && error.line() == theirs.line()
                    && error.column() == theirs.column()
            }
            (
                Self::Io { what, error },
                Self::Io {
                    what: their_what,
                    error: theirs,
                },
            ) => what == their_what && error.kind() == theirs.kind(),
            (ours, theirs) => same_values(ours, theirs),
        }
    }
}

impl Eq for SourceError {}

/// The variants whose fields all have an equality of their own.
fn same_values(ours: &SourceError, theirs: &SourceError) -> bool {
    match (ours, theirs) {
        (
            SourceError::Invalid { what, error },
            SourceError::Invalid {
                what: their_what,
                error: theirs,
            },
        ) => what == their_what && error == theirs,
        (
            SourceError::Alpm { what, error },
            SourceError::Alpm {
                what: their_what,
                error: theirs,
            },
        ) => what == their_what && error == theirs,
        (
            SourceError::Syscall { what, error },
            SourceError::Syscall {
                what: their_what,
                error: theirs,
            },
        ) => what == their_what && error == theirs,
        (
            SourceError::NotUtf8 { what, raw },
            SourceError::NotUtf8 {
                what: their_what,
                raw: their_raw,
            },
        ) => what == their_what && raw == their_raw,
        (SourceError::Missing(ours), SourceError::Missing(theirs)) => ours == theirs,
        (SourceError::NotAFile { path }, SourceError::NotAFile { path: theirs })
        | (SourceError::NulInPath { path }, SourceError::NulInPath { path: theirs }) => {
            path == theirs
        }
        (
            SourceError::UnreadableOutput { command_line, line },
            SourceError::UnreadableOutput {
                command_line: their_command,
                line: their_line,
            },
        ) => command_line == their_command && line == their_line,
        (
            SourceError::UnreadRepositories { names },
            SourceError::UnreadRepositories { names: theirs },
        ) => names == theirs,
        (SourceError::Panicked, SourceError::Panicked) => true,
        _ => false,
    }
}

/// Sorts an I/O error into the two kinds a caller tells apart.
pub fn from_io<W>(what: W, error: io::Error) -> ProbeError
where
    W: Display,
{
    if error.kind() == io::ErrorKind::NotFound {
        ProbeError::Unavailable
    } else {
        ProbeError::Failed(SourceError::Io {
            what: Subject::Data(what.to_string()),
            error: Arc::new(error),
        })
    }
}

fn name_cause(name: &InvalidNameError) -> InvalidCause {
    InvalidCause::Name {
        kind: name.kind(),
        value: name.shown_value(),
        reason: name.reason(),
    }
}
