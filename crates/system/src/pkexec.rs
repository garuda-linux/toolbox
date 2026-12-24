//! What it means when `pkexec` did not run the root helper. Every caller
//! of the helper asks here, so a closed dialog reads the same everywhere.

mod error;
#[cfg(test)]
mod tests;

use core::sync::atomic::AtomicBool;
use std::fmt;
use std::process::Command;
use std::sync::Arc;
use std::time::Instant;

use toolbox_exec::{CaptureError, Captured, Environment, Policy, capture};
use toolbox_state::diagnostics;

pub use self::error::HelperError;

const DISMISSED: i32 = 126;
/// Every other failure of pkexec, told apart by its words on stderr.
const FAILED: i32 = 127;

/// The textual fallback agent never runs without a terminal, and without
/// a session agent no dialog appears at all.
const NO_AGENT_MARKS: [&str; 6] = [
    "no authentication agent",
    "textual authentication agent",
    "local authentication agent",
    "error getting authority",
    "error checking for authorization",
    "no session",
];

/// pkexec says "Error accessing" for a missing absolute path and
/// "Cannot run program" for a name it could not find.
const HELPER_MISSING_MARKS: [&str; 2] = ["error accessing", "cannot run program"];
/// A wrong password or a user who is no administrator.
const DENIED_MARK: &str = "not authorized";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refusal {
    Dismissed,
    /// polkit said no: wrong password, no administrator, or a Cancel in
    /// Plasma's dialog, which answers it the same way.
    Denied,
    NoAgent,
    HelperMissing,
    /// pkexec itself cannot work here, for example a copy that is not
    /// setuid root. Its own words say why, see [`reason`].
    Broken,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum HelperRun {
    /// Its answer line, as lossy UTF-8.
    Answered(String),
    /// A broken pkexec is a [`Self::Failed`] with its own words instead.
    Refused(diagnostics::Refusal),
    /// It could not start, failed or printed more than the limit.
    Failed(HelperError),
    Cancelled,
}

impl From<diagnostics::Refusal> for Refusal {
    fn from(refused: diagnostics::Refusal) -> Self {
        match refused {
            diagnostics::Refusal::Dismissed => Self::Dismissed,
            diagnostics::Refusal::Denied => Self::Denied,
            diagnostics::Refusal::NoAgent => Self::NoAgent,
            diagnostics::Refusal::HelperMissing => Self::HelperMissing,
        }
    }
}

impl Refusal {
    pub const fn not_authorized(self) -> bool {
        matches!(self, Self::Dismissed | Self::Denied)
    }
}

impl fmt::Display for Refusal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Dismissed => "the password dialog was dismissed",
            Self::Denied => "the password dialog was closed or the password was not accepted",
            Self::NoAgent => "no password dialog could appear",
            Self::HelperMissing => "the helper of Garuda Toolbox is not installed",
            Self::Broken => "pkexec cannot run on this system",
        })
    }
}

/// At most `limit` bytes of its answer are kept, a longer one fails. No
/// deadline: an unanswered password dialog waits for its user, and only
/// `cancel` ends that wait.
pub(crate) fn ask(command: &mut Command, limit: usize, cancel: &Arc<AtomicBool>) -> HelperRun {
    ask_with(command, &Policy::tail(limit), cancel)
}

/// [`ask`] with a policy of the caller, which sets no deadline either.
pub(crate) fn ask_with(
    command: &mut Command,
    policy: &Policy<'_>,
    cancel: &Arc<AtomicBool>,
) -> HelperRun {
    let started = Instant::now();
    let result = capture(
        command,
        Environment::Inherited,
        &[],
        &policy.in_foreground(),
        cancel,
    );

    tracing::debug!(
        "helper {}: {} after {} ms",
        command
            .get_args()
            .map(|argument| argument.to_string_lossy())
            .collect::<Vec<_>>()
            .join(" "),
        describe(&result),
        started.elapsed().as_millis()
    );

    sorted(result)
}

/// A capture's end for the log: its exit code or why it did not run.
pub(crate) fn describe(result: &Result<Captured, CaptureError>) -> String {
    match result {
        Ok(captured) => captured.code.map_or_else(
            || "ended by a signal".to_owned(),
            |code| format!("exit code {code}"),
        ),
        Err(error) => error.to_string(),
    }
}

/// What a run of the helper came to.
fn sorted(result: Result<Captured, CaptureError>) -> HelperRun {
    let captured = match result {
        Ok(captured) => captured,
        Err(CaptureError::Missing) => return HelperRun::Failed(HelperError::Missing),
        // No policy here has a deadline, so only a start fails.
        Err(error @ (CaptureError::Failed(_) | CaptureError::TimedOut)) => {
            return HelperRun::Failed(HelperError::Start(Arc::new(error.into())));
        }
        Err(CaptureError::TooLarge) => return HelperRun::Failed(HelperError::TooLong),
        Err(CaptureError::Cancelled) => return HelperRun::Cancelled,
    };

    let refused = match refusal(captured.code, &captured.errors) {
        Some(Refusal::Broken) => {
            return HelperRun::Failed(HelperError::Pkexec {
                words: reason(&captured.errors).to_owned(),
            });
        }
        Some(Refusal::Dismissed) => diagnostics::Refusal::Dismissed,
        Some(Refusal::Denied) => diagnostics::Refusal::Denied,
        Some(Refusal::NoAgent) => diagnostics::Refusal::NoAgent,
        Some(Refusal::HelperMissing) => diagnostics::Refusal::HelperMissing,
        None => return ran(captured),
    };

    HelperRun::Refused(refused)
}

/// The helper ran, so its exit code and answer line tell how it went.
fn ran(captured: Captured) -> HelperRun {
    match captured.code {
        Some(0) if captured.truncated => HelperRun::Failed(HelperError::TooLong),
        Some(0) => HelperRun::Answered(captured.output),
        code => HelperRun::Failed(HelperError::Ended {
            code,
            words: captured.errors.trim().to_owned(),
        }),
    }
}

/// `None` when the helper ran. Silence with 127 is a denial, which polkit
/// keeps quiet about. Unknown words mean pkexec itself failed.
pub fn refusal(code: Option<i32>, stderr: &str) -> Option<Refusal> {
    match code? {
        DISMISSED => Some(Refusal::Dismissed),
        FAILED => {
            let words = stderr.to_lowercase();

            Some(if NO_AGENT_MARKS.iter().any(|mark| words.contains(mark)) {
                Refusal::NoAgent
            } else if HELPER_MISSING_MARKS.iter().any(|mark| words.contains(mark)) {
                Refusal::HelperMissing
            } else if words.trim().is_empty() || words.contains(DENIED_MARK) {
                Refusal::Denied
            } else {
                Refusal::Broken
            })
        }
        _ => None,
    }
}

pub fn reason(stderr: &str) -> &str {
    stderr
        .lines()
        .map(str::trim)
        .find(|line| !line.is_empty())
        .unwrap_or_default()
}
