//! What became of a click on Stop.

use super::Console;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Stop {
    No,
    Asked,
    /// A stop cannot close the password dialog, so it waits for its answer.
    AfterDialog,
}

impl Console {
    pub fn cancel_waits(&self) -> bool {
        self.stop == Stop::AfterDialog
    }

    /// The user pressed Stop. A step that must not be cut goes on to its end.
    pub fn ask_stop(&mut self) {
        if self.running() && self.stop == Stop::No {
            self.stop = Stop::Asked;
        }
    }

    pub fn stopping(&self) -> bool {
        self.stop != Stop::No
    }
}
