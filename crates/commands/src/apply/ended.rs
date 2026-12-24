//! How a run of the command line ended.

use toolbox_cli::Exit;
use toolbox_core::StepEnd;
use toolbox_plan::StepId;

/// How a run ended, and the steps that succeeded on the way.
pub struct Ended {
    pub exit: Exit,
    /// pkexec could not even ask for the password: no agent, a broken
    /// pkexec or none. A run through sudo may follow, after this note.
    pub pkexec_could_not_ask: Option<&'static str>,
    pub succeeded: Vec<StepId>,
    /// Steps that found nothing to do, which ended well too.
    pub skipped: Vec<StepId>,
    pub started: Vec<StepId>,
    /// The step the run was stopped in or before.
    pub cancelled: Option<StepId>,
}

impl Ended {
    pub(super) const fn early(exit: Exit) -> Self {
        Self {
            exit,
            pkexec_could_not_ask: None,
            succeeded: Vec::new(),
            skipped: Vec::new(),
            started: Vec::new(),
            cancelled: None,
        }
    }

    /// This run with the steps of `first`, a try at the same plan before it.
    #[must_use = "returns the new value, the old one stays as it was"]
    pub(super) fn after(mut self, first: Self) -> Self {
        self.succeeded.extend(first.succeeded);
        self.skipped.extend(first.skipped);
        self.started.extend(first.started);
        self
    }

    pub fn end_of(&self, step: StepId) -> StepEnd {
        if self.succeeded.contains(&step) || self.skipped.contains(&step) {
            StepEnd::Well
        } else if self.started.contains(&step) {
            StepEnd::Badly
        } else {
            StepEnd::NeverRan
        }
    }

    /// The steps that ended well, in the order they ran.
    pub(super) fn ended_well_steps(&self) -> Vec<StepId> {
        self.succeeded
            .iter()
            .chain(&self.skipped)
            .copied()
            .collect()
    }
}

pub(super) const fn exit_of(succeeded: bool, stopped: Option<Exit>) -> Exit {
    match (succeeded, stopped) {
        (true, _) => Exit::Success,
        (false, Some(signal)) => signal,
        (false, None) => Exit::Failure,
    }
}
