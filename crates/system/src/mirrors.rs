//! `rate-mirrors` runs as the user into a temporary file, and the result
//! is validated as a [`Mirrorlist`] before the helper may install it as
//! root. Blocks, so call it off the GUI thread.

#[cfg(test)]
mod tests;

use core::mem::discriminant;
use core::sync::atomic::AtomicBool;
use core::time::Duration;
use std::io;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Arc;

use toolbox_exec::{CaptureError, Environment, Policy, run_captured};
use toolbox_plan::{InvalidMirrorlist, Mirrorlist};

const PROGRAM: &str = "/usr/bin/rate-mirrors";

/// Ranking tests every mirror. It may take a while, never forever.
const RANKING_DEADLINE: Duration = Duration::from_mins(5);

/// What `rate-mirrors` prints while it measures. Only the saved file
/// counts, so a little of its output is plenty.
const KEPT_OUTPUT_BYTES: usize = 64 << 10;

#[derive(Clone, Debug, thiserror::Error)]
pub enum RankProblem {
    #[error("rate-mirrors took too long")]
    TimedOut,
    /// The user stopped the ranking, so nothing is wrong.
    #[error("rate-mirrors was stopped")]
    Cancelled,
    #[error("cannot start rate-mirrors: {0}")]
    NotStarted(#[source] StartProblem),
    /// Its exit status and the end of its complaint.
    #[error("rate-mirrors ended with {0}")]
    Failed(String),
    #[error("rate-mirrors printed more than it may")]
    TooLarge,
    /// Shared so the problem stays `Clone`.
    #[error("cannot read the ranked mirrors: {0}")]
    Unreadable(#[source] Arc<io::Error>),
    #[error("the ranked mirrors are unusable: {0}")]
    Invalid(#[source] InvalidMirrorlist),
}

/// Why rate-mirrors did not start. The window words each case, and only
/// [`StartProblem::Failed`] carries the system's own words.
#[derive(Clone, Debug, thiserror::Error)]
pub enum StartProblem {
    /// The program is not installed.
    #[error("the program is not installed")]
    Missing,
    /// The program or the folder that did not start. Shared so the
    /// problem stays `Clone`.
    #[error(transparent)]
    Failed(Arc<io::Error>),
    /// The task that waited for the ranking panicked.
    #[error("the ranking task panicked")]
    Panicked,
}

pub trait MirrorRanking: Send + Sync {
    /// Blocks for minutes, so call it off the GUI thread. Setting `cancel`
    /// kills rate-mirrors and returns [`RankProblem::Cancelled`].
    ///
    /// # Errors
    fn rank(&self, cancel: &Arc<AtomicBool>) -> Result<Mirrorlist, RankProblem>;
}

#[derive(Debug)]
pub struct RateMirrors {
    program: PathBuf,
}

impl RateMirrors {
    #[must_use = "the ranking does nothing until it is asked"]
    pub fn system() -> Self {
        Self::new(PathBuf::from(PROGRAM))
    }

    /// `program` is a stand-in in tests.
    #[must_use = "the ranking does nothing until it is asked"]
    pub(crate) const fn new(program: PathBuf) -> Self {
        Self { program }
    }
}

impl MirrorRanking for RateMirrors {
    fn rank(&self, cancel: &Arc<AtomicBool>) -> Result<Mirrorlist, RankProblem> {
        rank_within(&self.program, RANKING_DEADLINE, cancel)
    }
}

/// An I/O error has no equality of its own, so two problems count as equal
/// when they are of one kind and read the same.
impl PartialEq for RankProblem {
    fn eq(&self, other: &Self) -> bool {
        discriminant(self) == discriminant(other) && self.to_string() == other.to_string()
    }
}

impl Eq for RankProblem {}

/// As [`RankProblem`]'s.
impl PartialEq for StartProblem {
    fn eq(&self, other: &Self) -> bool {
        discriminant(self) == discriminant(other) && self.to_string() == other.to_string()
    }
}

impl Eq for StartProblem {}

/// `deadline` is a parameter so tests need not wait minutes.
fn rank_within(
    program: &Path,
    deadline: Duration,
    cancel: &Arc<AtomicBool>,
) -> Result<Mirrorlist, RankProblem> {
    let folder = tempfile::tempdir()
        .map_err(|error| RankProblem::NotStarted(StartProblem::Failed(Arc::new(error))))?;

    let file = folder.path().join("chaotic-mirrorlist");

    let mut command = Command::new(program);

    command.arg("--save").arg(&file).arg("chaotic-aur");

    let exited = run_captured(
        &mut command,
        Environment::Inherited,
        &[],
        &Policy::tail(KEPT_OUTPUT_BYTES).within(deadline),
        cancel,
    )
    .map_err(|error| match error {
        CaptureError::TimedOut => RankProblem::TimedOut,
        CaptureError::Cancelled => RankProblem::Cancelled,
        CaptureError::Missing => RankProblem::NotStarted(StartProblem::Missing),
        CaptureError::Failed(start) => {
            RankProblem::NotStarted(StartProblem::Failed(Arc::new(start)))
        }
        CaptureError::TooLarge => RankProblem::TooLarge,
    })?;

    if !exited.status.success() {
        return Err(RankProblem::Failed(format!(
            "{}: {}",
            exited.status,
            stderr_tail(&exited.errors)
        )));
    }

    let text =
        std::fs::read_to_string(&file).map_err(|error| RankProblem::Unreadable(Arc::new(error)))?;

    Mirrorlist::new(text).map_err(RankProblem::Invalid)
}

/// The end of stderr, where the reason for a failure usually is. The
/// whole stream may hold a mirror per line, so only the last part is
/// kept for the page.
fn stderr_tail(stderr: &[u8]) -> String {
    const KEEP: usize = 2048;

    let start = stderr.len().saturating_sub(KEEP);
    let kept = stderr.get(start..).unwrap_or(stderr);

    String::from_utf8_lossy(kept).into_owned()
}
