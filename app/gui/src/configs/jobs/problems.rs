//! What a failed step of the page tells the user, and the read of a file
//! in the user's home, which needs no helper.

use std::sync::Arc;

use toolbox_core::features::configs::session::{Problem, ProblemCode};
use toolbox_plan::{ConfigText, FetchRefusal, InvalidConfigText, MAX_CONFIG_BYTES};
use toolbox_system::{ReadProblem, pkexec};

/// A step that panicked, in the words of a failed read.
pub(in crate::configs) fn stopped() -> Problem {
    Problem::new(ProblemCode::Failed, "")
}

pub(in crate::configs) fn problem_of(problem: ReadProblem) -> Problem {
    match problem {
        ReadProblem::Refused(reason) => refused(reason),
        ReadProblem::NotRun(refusal) => Problem::new(not_run(refusal), ""),
        ReadProblem::Failed(error) => {
            tracing::warn!("the helper failed a config read: {error}");
            helper_problem(&error)
        }
        ReadProblem::Unreadable(error) => Problem::caused_by(ProblemCode::ReadFailed, error),
        ReadProblem::Cancelled => Problem::new(ProblemCode::Cancelled, ""),
    }
}

/// The sentence names what the helper failed at, and the helper's own words
/// follow it.
fn helper_problem(error: &pkexec::HelperError) -> Problem {
    match error {
        pkexec::HelperError::Missing => Problem::new(ProblemCode::HelperMissing, ""),
        pkexec::HelperError::Start(start) => Problem::caused_by(
            ProblemCode::HelperStart,
            Arc::<std::io::Error>::clone(start),
        ),
        pkexec::HelperError::TimedOut => Problem::new(ProblemCode::HelperTimedOut, ""),
        pkexec::HelperError::TooLong => Problem::new(ProblemCode::HelperTooLong, ""),
        pkexec::HelperError::Pkexec { words } => Problem::new(ProblemCode::HelperPkexec, words),
        pkexec::HelperError::Ended { code: _, words } => {
            Problem::new(ProblemCode::HelperEnded, words)
        }
        pkexec::HelperError::Unreadable => Problem::new(ProblemCode::HelperUnreadable, ""),
        pkexec::HelperError::Stopped => Problem::new(ProblemCode::HelperStopped, ""),
    }
}

/// Links are followed, as any program of the user would.
pub(super) fn read_home(file: &std::path::Path) -> Result<ConfigText, Problem> {
    let bytes = std::fs::File::open(file)
        .and_then(|opened| toolbox_fs::read_capped::<Vec<u8>>(opened, MAX_CONFIG_BYTES))
        .map_err(|error| {
            if error.kind() == std::io::ErrorKind::NotFound {
                refused(FetchRefusal::Missing)
            } else {
                Problem::caused_by(ProblemCode::ReadFailed, Arc::new(error))
            }
        })?
        .ok_or_else(|| refused(FetchRefusal::TooLarge))?;

    let text = String::from_utf8(bytes).map_err(|error| {
        tracing::debug!("not UTF-8: {error}");
        refused(FetchRefusal::NotText)
    })?;

    ConfigText::new(text).map_err(|invalid| match invalid {
        InvalidConfigText::TooLarge { max: _ } => refused(FetchRefusal::TooLarge),
        InvalidConfigText::NotText => refused(FetchRefusal::NotText),
    })
}

pub(super) fn refused(reason: FetchRefusal) -> Problem {
    // The page's own sentence names every refusal, see `texts::restated`.
    Problem::new(reason.into(), "")
}

const fn not_run(refusal: pkexec::Refusal) -> ProblemCode {
    match refusal {
        pkexec::Refusal::Dismissed => ProblemCode::Dismissed,
        pkexec::Refusal::Denied => ProblemCode::Denied,
        pkexec::Refusal::NoAgent => ProblemCode::NoAgent,
        pkexec::Refusal::HelperMissing => ProblemCode::HelperMissing,
        pkexec::Refusal::Broken => ProblemCode::Broken,
    }
}
