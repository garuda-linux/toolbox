//! How a run of the command line ended.

use toolbox_cli::Exit;
use toolbox_plan::StepId;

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
}
