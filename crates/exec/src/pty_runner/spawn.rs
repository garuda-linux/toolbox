//! A step's program from its start to its outcome.

use core::fmt;

use toolbox_plan::StepId;
use toolbox_plan::procedure::Command;
use toolbox_plan::protocol::Outcome;
use toolbox_pty::{Exit, PtyCommand, Session};

use super::PtyRunner;
use super::program::{after, filled, left_running, pty_command, read_system_lang};
use crate::apply::EventSink;
use crate::report::failure;

impl PtyRunner {
    pub(super) fn execute(
        &mut self,
        step: StepId,
        command: &Command,
        sink: &mut dyn EventSink,
    ) -> Outcome {
        let program = crate::located::program(command.program(), self.environment);
        let filled = filled(command, self.caller, read_system_lang);
        let pty = pty_command(&program, command, self.size, self.environment, &filled);

        let outcome = match self.run_pty(step, command, &pty, sink) {
            Ok(exit) => {
                let cancel = self.applied_cancel().of(command.program());
                after(step, exit, cancel, sink)
            }
            Err(outcome) => outcome,
        };

        left_running(step, command.program(), outcome, sink)
    }

    /// Runs `pty` in a terminal and reports how it ended. `what` names the
    /// program in the errors.
    pub(super) fn spawn_pty(
        &mut self,
        step: StepId,
        what: &dyn fmt::Display,
        pty: &PtyCommand,
        sink: &mut dyn EventSink,
    ) -> Outcome {
        match self.run_pty(step, what, pty, sink) {
            Ok(exit) => after(step, exit, self.applied_cancel(), sink),
            Err(outcome) => outcome,
        }
    }

    /// [`Self::spawn_pty`] up to the program's exit. A program that did not
    /// run to one is the failure.
    fn run_pty(
        &mut self,
        step: StepId,
        what: &dyn fmt::Display,
        pty: &PtyCommand,
        sink: &mut dyn EventSink,
    ) -> Result<Exit, Outcome> {
        let mut session = Session::spawn(pty)
            .map_err(|error| failure(step, sink, format!("cannot start {what}: {error}")))?;

        self.pump(step, &mut session, sink)
            .map_err(|error| failure(step, sink, format!("lost track of {what}: {error}")))
    }
}
