//! Runs a checker that reads a configuration text on its standard input, as
//! `visudo -c -f -` does before a merge. The text is no secret, so the
//! checker's words reach the Console as they are. A secret is fed apart, in
//! `crate::feed`.

#[cfg(test)]
mod tests;

use core::sync::atomic::AtomicBool;
use core::time::Duration;
use std::sync::Arc;

use toolbox_plan::ConfigText;
use toolbox_plan::procedure::Command;

use crate::capture::{self, CaptureError, Exited, MAX_ERROR_BYTES, Policy};
use crate::feed::FEED_DEADLINE;
use crate::pty_runner::Environment;

/// A hung check would hold the helper, so it gets a feed's deadline.
pub const CHECK_DEADLINE: Duration = FEED_DEADLINE;

/// `cancel` stops it, as it stops a query.
///
/// # Errors
///
/// As [`capture::run_planned`].
pub fn check(
    command: &Command,
    environment: Environment,
    text: &ConfigText,
    cancel: &Arc<AtomicBool>,
) -> Result<Exited, CaptureError> {
    capture::run_planned(
        crate::located::program(command.program(), environment),
        command,
        environment,
        &policy(text, CHECK_DEADLINE),
        cancel,
    )
}

/// The checker's words are short, a flood of them is cut.
fn policy(text: &ConfigText, deadline: Duration) -> Policy<'_> {
    Policy::tail(MAX_ERROR_BYTES)
        .within(deadline)
        .written_apart(text.as_str().as_bytes())
}
