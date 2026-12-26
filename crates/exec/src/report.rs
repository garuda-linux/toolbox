//! Messages the runner and the builtins show in the Console beside a
//! step's outcome.

use core::fmt::Display;
use core::time::Duration;

use toolbox_plan::StepId;
use toolbox_plan::procedure::Command;
use toolbox_plan::protocol::{Event, Failure, Outcome};
use toolbox_pty::Exit;

use crate::apply::EventSink;
use crate::capture::{CaptureError, Exited};

pub fn note(
    step: StepId,
    sink: &mut dyn EventSink,
    message: impl Display,
    outcome: Outcome,
) -> Outcome {
    sink.send(Event::Output {
        step,
        data: format!("{message}\r\n"),
    });

    outcome
}

/// The Console is a terminal: a bare line feed would not return the cursor
/// to the first column.
pub fn output(step: StepId, sink: &mut dyn EventSink, text: &str) {
    if !text.is_empty() {
        sink.send(Event::Output {
            step,
            data: text.replace("\r\n", "\n").replace('\n', "\r\n"),
        });
    }
}

pub fn failure(step: StepId, sink: &mut dyn EventSink, message: impl Display) -> Outcome {
    note(
        step,
        sink,
        message,
        Outcome::Failed {
            cause: Failure::Unknown,
            cleanup_failed: Vec::new(),
        },
    )
}

/// How a program ended, `None` after a signal.
pub fn ending(code: Option<i32>) -> String {
    code.map_or_else(|| "a signal".to_owned(), |code| format!("exit code {code}"))
}

pub const fn ended(exit: Exit) -> Outcome {
    Outcome::Failed {
        cause: match exit {
            Exit::Code(code) => Failure::ExitCode { code },
            Exit::Signal(signal) => Failure::Signal { signal },
        },
        cleanup_failed: Vec::new(),
    }
}

/// The end of a program that ran captured. All it printed goes through
/// `shown` first, which scrubs a secret. After the deadline none of it is
/// told.
pub fn captured(
    step: StepId,
    command: &Command,
    deadline: Duration,
    result: Result<Exited, CaptureError>,
    shown: impl FnOnce(&str) -> String,
    sink: &mut dyn EventSink,
) -> Outcome {
    let program = command.program();
    let exited = match result {
        Ok(exited) => exited,
        Err(CaptureError::Cancelled) => return Outcome::Cancelled,
        Err(CaptureError::TimedOut) => {
            return failure(
                step,
                sink,
                format!(
                    "{}: it did not end within {} seconds and was stopped",
                    program.name(),
                    deadline.as_secs()
                ),
            );
        }
        Err(CaptureError::Missing) => {
            return failure(
                step,
                sink,
                format!("cannot run {command}: {} is not installed", program.path()),
            );
        }
        Err(error @ (CaptureError::Failed(_) | CaptureError::TooLarge)) => {
            return failure(step, sink, format!("cannot run {command}: {error}"));
        }
    };

    let printed = [exited.output.as_slice(), exited.errors.as_slice()].concat();
    output(step, sink, &shown(&String::from_utf8_lossy(&printed)));

    if exited.status.success() {
        Outcome::Succeeded
    } else {
        ended(exited.status.into())
    }
}
