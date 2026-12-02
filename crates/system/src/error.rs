//! How a probe fails.

#[cfg(test)]
mod tests;

use core::error::Error;
use core::fmt::{self, Display};
use core::mem::discriminant;
use core::time::Duration;
use std::ffi::OsString;
use std::io;
use std::path::PathBuf;
use std::process::ExitStatus;
use std::sync::Arc;

use toolbox_plan::{InvalidName, NameKind, PackageName, Reason};
use toolbox_state::aur::order::InvalidOrder;
use toolbox_state::bootrepair::InvalidListing;

/// A [`ProbeError::Failed`] reads `probe failed: ` and its
/// [`ProbeError::reason`].
#[derive(Clone, Debug)]
pub enum ProbeError {
    /// The program or file does not exist on this system, for example
    /// pacman on a distribution without it. The app shows the part as not
    /// available instead of as an error.
    Unavailable,
    Failed(Failure),
}

/// Why a source that exists gave no answer.
#[derive(Clone, Debug, thiserror::Error)]
pub enum Failure {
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
    #[error("{command_line}: {why}")]
    Stopped { command_line: String, why: Stop },
    /// Shared so the error stays `Clone`.
    #[error("{what}: {error}")]
    Json {
        what: Subject,
        #[source]
        error: Arc<serde_json::Error>,
    },
    #[error("{what}: {error}")]
    Invalid {
        what: Subject,
        #[source]
        error: InvalidValue,
    },
    #[error("{what}: {error}")]
    Alpm {
        what: Subject,
        #[source]
        error: alpm::Error,
    },
    #[error("{what}: {error}")]
    Syscall {
        what: Subject,
        #[source]
        error: rustix::io::Errno,
    },
    #[error("{what} is not UTF-8: {}", raw.display())]
    NotUtf8 { what: Subject, raw: OsString },
    /// A source that exists names nothing where it should.
    #[error("{0}")]
    Missing(MissingFact),
    #[error("{} is no file", path.display())]
    NotAFile { path: PathBuf },
    /// libalpm takes C strings, which end at a NUL.
    #[error("{}: NUL in the path", path.display())]
    NulInPath { path: PathBuf },
    /// The thread or task that read the part panicked.
    #[error("the probe panicked")]
    Panicked,
    /// Reading `what` failed. Shared so the error stays `Clone`.
    #[error("{what}: {error}")]
    Io {
        what: Subject,
        #[source]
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
    /// The build order of an AUR package from the sample listing.
    SampleBuildOrder { package: PackageName },
}

/// Why a program was stopped before its end.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stop {
    Cancelled,
    TooLarge,
}

/// What a source that exists lacks. Each reads as a whole sentence.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum MissingFact {
    /// The effective user id is not in the process status file.
    #[error("{} names no user id", path.display())]
    UserId { path: PathBuf },
    /// The mount table lists no root filesystem.
    #[error("{} lists no root", path.display())]
    Root { path: PathBuf },
    /// The kernel statistics have no boot time.
    #[error("no boot time in /proc/stat")]
    BootTime,
    /// The OS release file names no kernel release.
    #[error("the kernel names no release")]
    KernelRelease,
}

/// A value the source printed that the workspace's parsers refuse.
#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum InvalidValue {
    #[error(transparent)]
    Name(#[from] InvalidName),
    #[error(transparent)]
    Listing(#[from] InvalidListing),
    #[error(transparent)]
    Order(#[from] InvalidOrder),
}

/// The parts of an [`InvalidValue`]'s sentence, for the window to word.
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

impl InvalidValue {
    pub fn cause(&self) -> InvalidCause {
        match self {
            Self::Name(name) | Self::Order(InvalidOrder::Name(name)) => name_cause(name),
            Self::Listing(listing) => InvalidCause::Listing {
                words: listing.words(),
            },
            Self::Order(InvalidOrder::Line(line)) => InvalidCause::OrderLine {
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
        Self::Failed(Failure::Io {
            what: Subject::Data(what.into()),
            error: Arc::new(io::Error::other("fake source")),
        })
    }
}

impl From<Failure> for ProbeError {
    fn from(failure: Failure) -> Self {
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

/// The failure's words are already in the message, so its own cause is
/// the source.
impl Error for ProbeError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::Unavailable => None,
            Self::Failed(failure) => failure.source(),
        }
    }
}

impl Display for Subject {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Data(text) => f.write_str(text),
            Self::LocalDatabase => f.write_str("the local database"),
            Self::Disks => f.write_str("the disks"),
            Self::RunningKernel => f.write_str("the running kernel"),
            Self::RouteList => f.write_str("ip printed no route list"),
            Self::BuildOrder { package } => write!(f, "the build order of {package}"),
            Self::SampleBuildOrder { package } => {
                write!(f, "the sample build order of {package}")
            }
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

/// An I/O or JSON error has no equality of its own, so two failures count
/// as equal when they are of one kind and read the same.
impl PartialEq for Failure {
    fn eq(&self, other: &Self) -> bool {
        let kinds = match (self, other) {
            (
                Self::Io { what: _, error },
                Self::Io {
                    what: _,
                    error: theirs,
                },
            ) => error.kind() == theirs.kind(),
            (ours, theirs) => discriminant(ours) == discriminant(theirs),
        };

        kinds && self.to_string() == other.to_string()
    }
}

impl Eq for Failure {}

/// Sorts an I/O error into the two kinds a caller tells apart.
pub fn from_io<W>(what: W, error: io::Error) -> ProbeError
where
    W: Display,
{
    if error.kind() == io::ErrorKind::NotFound {
        ProbeError::Unavailable
    } else {
        ProbeError::Failed(Failure::Io {
            what: Subject::Data(what.to_string()),
            error: Arc::new(error),
        })
    }
}

fn name_cause(name: &InvalidName) -> InvalidCause {
    InvalidCause::Name {
        kind: name.kind(),
        value: name.shown_value(),
        reason: name.reason(),
    }
}
