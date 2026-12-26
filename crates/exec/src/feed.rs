//! Running a program that takes a secret on its standard input. No
//! pseudo-terminal here: a terminal echoes what is written to it, which
//! would send the secret back as output. The program gets plain pipes,
//! and what it prints is scrubbed before it becomes an event.

#[cfg(test)]
mod tests;

use core::time::Duration;
use std::ffi::OsStr;
use std::sync::Arc;

use toolbox_plan::procedure::Command;
use toolbox_plan::protocol::Outcome;
use toolbox_plan::{SecretInput, StepId};

use crate::apply::EventSink;
use crate::capture::{self, CaptureError, Exited, Policy};
use crate::pty_runner::Environment;

/// How long a fed program may take. chpasswd and `cryptsetup open` end
/// within seconds. One that waits for a device or a second prompt would
/// hold the helper, which no cancel reaches here.
pub const FEED_DEADLINE: Duration = Duration::from_secs(120);

/// Runs `command`, writes `input` to it and closes the pipe. A cancel does
/// not reach it: these programs finish in a moment, and a half-set
/// password is worse than a late stop. Only [`FEED_DEADLINE`] ends one
/// that hangs.
pub fn feed(
    step: StepId,
    command: &Command,
    environment: Environment,
    input: &SecretInput,
    sink: &mut dyn EventSink,
) -> Outcome {
    let result = run(
        crate::located::program(command.program(), environment),
        command,
        environment,
        input,
        FEED_DEADLINE,
    );

    report(step, command, FEED_DEADLINE, result, input, sink)
}

fn report(
    step: StepId,
    command: &Command,
    deadline: Duration,
    result: Result<Exited, CaptureError>,
    input: &SecretInput,
    sink: &mut dyn EventSink,
) -> Outcome {
    crate::report::captured(
        step,
        command,
        deadline,
        result,
        |printed| input.scrub(printed),
        sink,
    )
}

/// `program` and `deadline` are parameters so tests can run a stand-in.
/// The whole output is kept, since it is scrubbed before anyone sees it.
fn run(
    program: impl AsRef<OsStr>,
    command: &Command,
    environment: Environment,
    input: &SecretInput,
    deadline: Duration,
) -> Result<Exited, CaptureError> {
    capture::run_planned(
        program,
        command,
        environment,
        &Policy::whole().within(deadline).fed(input.expose()),
        &Arc::default(),
    )
}
