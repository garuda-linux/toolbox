//! How a program is started in its terminal and how its end becomes an
//! outcome.

use std::io;
use std::path::Path;
use std::sync::mpsc::RecvTimeoutError;
use std::time::Instant;

use toolbox_plan::procedure::Command;
use toolbox_plan::protocol::{Event, Outcome};
use toolbox_plan::{Caller, StepId};
use toolbox_pty::{Chunk, Exit, PtyCommand, Session, TerminalSize};

use super::{Environment, LAST_OUTPUT};
use crate::apply::EventSink;
use crate::report::{ended, note};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Cancel {
    Absent,
    Came,
}

/// `caller` fills the variable the command names for its uid, and stays
/// out of every other command.
pub(super) fn pty_command(
    program: &Path,
    command: &Command,
    size: TerminalSize,
    environment: Environment,
    caller: Option<Caller>,
) -> PtyCommand {
    let base = PtyCommand::new(program)
        .args(command.arguments())
        .size(size);

    let uid = caller.map(|caller| caller.account().to_string());
    let mut variables = command.variables().to_vec();
    if let (Some(key), Some(uid)) = (command.caller_variable(), uid.as_deref()) {
        variables.push((key, uid));
    }

    environment.apply_to_pty(base, &variables)
}

/// The last lines of a failing program say why. They are read until the
/// terminal closes, but a program that left a child holding it open does
/// not hold the step longer than [`LAST_OUTPUT`].
pub(super) fn forward_rest(step: StepId, session: &Session, sink: &mut dyn EventSink) {
    let end = Instant::now() + LAST_OUTPUT;

    loop {
        let left = end.saturating_duration_since(Instant::now());

        match session.output().recv_timeout(left) {
            Ok(Chunk::Text(data)) => sink.send(Event::Output { step, data }),
            Ok(Chunk::Closed) | Err(RecvTimeoutError::Disconnected) => return,
            Err(RecvTimeoutError::Timeout) => {
                tracing::warn!("the terminal stayed open after the program ended");
                return;
            }
        }
    }
}

pub(super) fn report(result: io::Result<()>, what: &str) {
    if let Err(error) = result {
        tracing::warn!("cannot {what} the running program: {error}");
    }
}

/// A cancel read in the same pass as a clean exit came too late: the
/// program finished its work, `pacman -S` may have committed.
pub(super) fn after(step: StepId, exit: Exit, cancel: Cancel, sink: &mut dyn EventSink) -> Outcome {
    match (exit, cancel) {
        (Exit::Code(0), Cancel::Came) => note(
            step,
            sink,
            "the cancel came after the program had finished",
            Outcome::Succeeded,
        ),
        (_, Cancel::Came) => Outcome::Cancelled,
        (Exit::Code(0), Cancel::Absent) => Outcome::Succeeded,
        (exit, Cancel::Absent) => ended(exit),
    }
}
