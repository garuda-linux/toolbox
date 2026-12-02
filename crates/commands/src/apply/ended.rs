//! How a run of the command line ended.

use toolbox_cli::Exit;
use toolbox_plan::StepId;

/// How a run ended, and the steps that succeeded on the way.
pub struct Ended {
    pub exit: Exit,
    pub asked_not: bool,
    pub succeeded: Vec<StepId>,
    /// Steps that found nothing to do, which ended well too.
    pub skipped: Vec<StepId>,
}

impl Ended {
    pub(super) const fn early(exit: Exit) -> Self {
        Self {
            exit,
            asked_not: false,
            succeeded: Vec::new(),
            skipped: Vec::new(),
        }
    }

    pub fn ended_well(&self, step: StepId) -> bool {
        self.succeeded.contains(&step) || self.skipped.contains(&step)
    }
}
