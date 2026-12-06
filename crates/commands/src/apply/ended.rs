//! How a run of the command line ended.

use toolbox_cli::Exit;
use toolbox_plan::StepId;
use toolbox_services::apply::Report;

/// How a run ended, and the steps that succeeded on the way.
pub struct Ended {
    pub exit: Exit,
    /// pkexec could not even ask for the password: no agent, a broken
    /// pkexec or none. A run through sudo may follow.
    pub pkexec_could_not_ask: bool,
    pub succeeded: Vec<StepId>,
    /// Steps that found nothing to do, which ended well too.
    pub skipped: Vec<StepId>,
}

impl Ended {
    pub(super) const fn early(exit: Exit) -> Self {
        Self {
            exit,
            pkexec_could_not_ask: false,
            succeeded: Vec::new(),
            skipped: Vec::new(),
        }
    }

    pub fn ended_well(&self, step: StepId) -> bool {
        self.succeeded.contains(&step) || self.skipped.contains(&step)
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

/// A signal in the last step skipped none, the run still stopped on it.
pub(super) fn stopped(report: Report, signalled: bool) -> Report {
    match report {
        Report::PlanFinished {
            plan,
            succeeded: true,
        } if signalled => Report::PlanFinished {
            plan,
            succeeded: false,
        },
        other @ (Report::PlanStarted { plan: _, steps: _ }
        | Report::Step(_)
        | Report::Problem(_)
        | Report::PlanFinished {
            plan: _,
            succeeded: _,
        }
        | Report::Busy { plan: _ }
        | Report::CancelWaits) => other,
    }
}

pub(super) const fn exit_of(succeeded: bool, stopped: Option<Exit>) -> Exit {
    match (succeeded, stopped) {
        (true, _) => Exit::Success,
        (false, Some(signal)) => signal,
        (false, None) => Exit::Failure,
    }
}
