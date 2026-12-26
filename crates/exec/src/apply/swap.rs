//! The two steps that replace a package. A stop between them, or one that
//! cuts either off, would leave neither package installed.

use toolbox_plan::procedure::Command;
use toolbox_plan::protocol::Outcome;
use toolbox_plan::{Caller, ConfigText, SecretInput, Step, StepId};

use super::{BuiltinRunner, EventSink, Procedure, Runner};
use crate::{QueryError, QueryKind};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Part {
    Outside,
    Removal,
    Install,
}

impl Part {
    pub(super) fn of<A>(steps: &[Step<A>], at: usize) -> Self
    where
        A: Procedure,
    {
        let swaps = |removal: Option<&Step<A>>, install: Option<&Step<A>>| {
            removal
                .zip(install)
                .is_some_and(|(removal, install)| install.action.refills(&removal.action))
        };

        let step = steps.get(at);
        if swaps(at.checked_sub(1).and_then(|before| steps.get(before)), step) {
            Self::Install
        } else if swaps(step, steps.get(at + 1)) {
            Self::Removal
        } else {
            Self::Outside
        }
    }
}

/// Runs every program to its end, also after a cancel.
pub(super) struct Unstopped<'runner, B>(pub(super) &'runner mut dyn BuiltinRunner<B>);

impl<B> Runner for Unstopped<'_, B> {
    fn run(&mut self, step: StepId, command: &Command, sink: &mut dyn EventSink) -> Outcome {
        self.0.run_always(step, command, sink)
    }

    fn run_always(&mut self, step: StepId, command: &Command, sink: &mut dyn EventSink) -> Outcome {
        self.0.run_always(step, command, sink)
    }

    fn query(&mut self, command: &Command, kind: QueryKind) -> Result<Vec<String>, QueryError> {
        self.0.query(command, kind)
    }

    fn feed(
        &mut self,
        step: StepId,
        command: &Command,
        input: &SecretInput,
        sink: &mut dyn EventSink,
    ) -> Outcome {
        self.0.feed(step, command, input, sink)
    }

    fn check(
        &mut self,
        step: StepId,
        command: &Command,
        text: &ConfigText,
        sink: &mut dyn EventSink,
    ) -> Outcome {
        self.0.check(step, command, text, sink)
    }

    fn finish_requested(&mut self) -> bool {
        self.0.finish_requested()
    }

    fn wait_to_proceed(&mut self, step: StepId, sink: &mut dyn EventSink) -> bool {
        self.0.wait_to_proceed(step, sink)
    }

    fn caller(&self) -> Option<Caller> {
        self.0.caller()
    }
}

impl<B> BuiltinRunner<B> for Unstopped<'_, B> {
    fn builtin(&mut self, step: StepId, builtin: &B, sink: &mut dyn EventSink) -> Outcome {
        self.0.builtin(step, builtin, sink)
    }
}
