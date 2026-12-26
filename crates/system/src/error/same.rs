//! When two errors count as the same, so an unchanged failure is no news.

use super::{ProbeError, SourceError};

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
        (
            SourceError::Bus { what, error },
            SourceError::Bus {
                what: their_what,
                error: theirs,
            },
        ) => what == their_what && error == theirs,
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
