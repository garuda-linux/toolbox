use toolbox_plan::procedure::{Command, Invocation, RootBuiltin, UserBuiltin};
use toolbox_plan::protocol::{Event, Outcome};
use toolbox_plan::{Caller, ConfigText, RootAction, SecretInput, StepId, UserAction};

use super::RunBuiltin;
use crate::{QueryError, QueryKind};

pub trait Procedure {
    /// The builtins of the side the action runs on.
    type Builtin: RunBuiltin;

    fn procedure(&self) -> Vec<Invocation<Self::Builtin>>;

    /// See [`RootAction::refills`].
    fn refills(&self, _removal: &Self) -> bool {
        false
    }
}

impl Procedure for RootAction {
    type Builtin = RootBuiltin;

    fn procedure(&self) -> Vec<Invocation> {
        Self::procedure(self)
    }

    fn refills(&self, removal: &Self) -> bool {
        Self::refills(self, removal)
    }
}

impl Procedure for UserAction {
    type Builtin = UserBuiltin;

    fn procedure(&self) -> Vec<Invocation<UserBuiltin>> {
        Self::procedure(self)
    }
}

pub trait EventSink {
    fn send(&mut self, event: Event);
}

pub trait Runner {
    fn run(&mut self, step: StepId, command: &Command, sink: &mut dyn EventSink) -> Outcome;

    /// Like [`Runner::run`], but also after a cancel, and a cancel while
    /// it runs does not stop it ([`Invocation::Always`]).
    fn run_always(&mut self, step: StepId, command: &Command, sink: &mut dyn EventSink) -> Outcome;

    /// # Errors
    ///
    /// When the command cannot start or ends in a way `kind` takes as no answer.
    fn query(&mut self, command: &Command, kind: QueryKind) -> Result<Vec<String>, QueryError>;

    /// Whatever the program prints is reported with the secret taken out.
    fn feed(
        &mut self,
        step: StepId,
        command: &Command,
        input: &SecretInput,
        sink: &mut dyn EventSink,
    ) -> Outcome;

    /// Without a PTY and without a secret, so what it prints is reported as it is.
    fn check(
        &mut self,
        step: StepId,
        command: &Command,
        text: &ConfigText,
        sink: &mut dyn EventSink,
    ) -> Outcome;

    fn finish_requested(&mut self) -> bool;

    /// Reports the wait as [`Event::Waiting`] and holds until the app goes
    /// on. `false` ends the run: a cancel, a closed answer channel or the
    /// stop flag. Answers that came before the wait are not kept for it.
    fn wait_to_proceed(&mut self, step: StepId, sink: &mut dyn EventSink) -> bool;

    /// Only the helper knows the account whose built AUR packages it may install.
    fn caller(&self) -> Option<Caller> {
        None
    }
}

/// A [`Runner`] that does the work of the builtins `B` itself.
pub trait BuiltinRunner<B>: Runner {
    fn builtin(&mut self, step: StepId, builtin: &B, sink: &mut dyn EventSink) -> Outcome;
}
