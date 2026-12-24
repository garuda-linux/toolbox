//! Stops that come from outside the answers: the helper's own signals,
//! counted as the command line counts Ctrl+C.

use core::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

/// The first signal finishes as [`toolbox_plan::protocol::Answer::Finish`]
/// does, the second cancels as `Answer::Cancel` does.
#[derive(Clone, Debug, Default)]
pub struct Stops {
    finish: Arc<AtomicBool>,
    cancel: Arc<AtomicBool>,
}

impl Stops {
    pub fn signal(&self) {
        if self.finish.swap(true, Ordering::Relaxed) {
            self.cancel.store(true, Ordering::Relaxed);
        }
    }

    pub fn finishing(&self) -> bool {
        self.finish.load(Ordering::Relaxed)
    }

    pub fn cancelled(&self) -> bool {
        self.cancel.load(Ordering::Relaxed)
    }

    /// Queries and checks read no answers while they wait, so only a
    /// second signal ends them.
    pub(super) fn cancel_flag(&self) -> Arc<AtomicBool> {
        Arc::clone(&self.cancel)
    }
}
