//! How a program is started in its terminal and how its end becomes an
//! outcome.

use std::io;
use std::path::Path;
use std::sync::mpsc::RecvTimeoutError;
use std::time::Instant;

use toolbox_plan::procedure::{Command, Program};
use toolbox_plan::protocol::{Event, Outcome};
use toolbox_plan::{Caller, LOCALE_CONF, LocaleName, StepId};
use toolbox_pty::{Chunk, Exit, PtyCommand, Session, TerminalSize};

use super::{Environment, LAST_OUTPUT};
use crate::apply::EventSink;
use crate::builtin::SYSTEM_ROOT;
use crate::report::{ended, note};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Cancel {
    Absent,
    /// Sent to the running program.
    Came,
    /// Read after the program had ended.
    Late,
}

impl Cancel {
    /// The cancel as a step of `program` takes it. Closing an editor
    /// commits nothing, and the app drops the copy of a cancelled edit, so
    /// there a late cancel is as good as one in time.
    pub(super) fn of(self, program: Program) -> Self {
        match self {
            Self::Late if program.is_editor() => Self::Came,
            Self::Absent | Self::Came | Self::Late => self,
        }
    }
}

/// `filled` joins the command's own variables, after the environment's.
pub(super) fn pty_command(
    program: &Path,
    command: &Command,
    size: TerminalSize,
    environment: Environment,
    filled: &[(&'static str, String)],
) -> PtyCommand {
    let base = PtyCommand::new(program)
        .args(command.arguments())
        .size(size);

    let variables: Vec<(&str, &str)> = command
        .variables()
        .iter()
        .copied()
        .chain(filled.iter().map(|(key, value)| (*key, value.as_str())))
        .collect();

    environment.apply_to_pty(base, &variables)
}

/// The variables of `command` that come from outside the request: the
/// caller's uid in the one it names, and `LANG` from `system_lang` when
/// it takes the system language. Every other command gets neither.
pub(super) fn filled(
    command: &Command,
    caller: Option<Caller>,
    system_lang: impl FnOnce() -> Option<LocaleName>,
) -> Vec<(&'static str, String)> {
    let uid = command
        .caller_variable()
        .zip(caller)
        .map(|(key, caller)| (key, caller.account().to_string()));

    let lang = command
        .takes_system_lang()
        .then(system_lang)
        .flatten()
        .map(|lang| ("LANG", lang.as_str().to_owned()));

    uid.into_iter().chain(lang).collect()
}

/// The `LANG` of `/etc/locale.conf`, `None` when the file is unreadable or
/// names no valid locale.
pub(super) fn read_system_lang() -> Option<LocaleName> {
    let path = Path::new(SYSTEM_ROOT).join(LOCALE_CONF);
    match std::fs::read_to_string(&path) {
        Ok(config) => toolbox_plan::system_lang(&config),
        Err(error) => {
            tracing::warn!("{} could not be read: {error}", path.display());
            None
        }
    }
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

/// A program that got the cancel is cancelled whatever its exit code:
/// pacman ends an interrupted transaction with 0. A cancel read after the
/// program had ended came too late, `pacman -S` may have committed.
pub(super) fn after(step: StepId, exit: Exit, cancel: Cancel, sink: &mut dyn EventSink) -> Outcome {
    match (exit, cancel) {
        (Exit::Code(0), Cancel::Late) => note(
            step,
            sink,
            "the cancel came after the program had finished",
            Outcome::Succeeded,
        ),
        (_, Cancel::Came | Cancel::Late) => Outcome::Cancelled,
        (Exit::Code(0), Cancel::Absent) => Outcome::Succeeded,
        (exit, Cancel::Absent) => ended(exit),
    }
}

/// systemctl waits for the job it started, and a cancel ends only the
/// wait: systemd carries on with the job, which no step here can stop.
pub(super) fn left_running(
    step: StepId,
    program: Program,
    outcome: Outcome,
    sink: &mut dyn EventSink,
) -> Outcome {
    if outcome == Outcome::Cancelled && program == Program::Systemctl {
        note(
            step,
            sink,
            "systemctl stopped waiting, systemd may still carry out the job",
            outcome,
        )
    } else {
        outcome
    }
}
