//! What another window, or a command that cannot reach this one, did to the
//! queue's file.

use toolbox_core::domains;

use super::edit::QueueEdit;
use super::{Queue, Storage};

/// What the queue's file says right before a plan is made of the queue.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[must_use]
pub enum Looked {
    /// The writer task has the file for a moment. Ask again soon.
    Busy,
    /// `queue apply` runs in a terminal and settles the file itself.
    Applied,
    /// Another writer changed it, and the queue took the change.
    Changed,
    Same,
}

impl Queue {
    /// Looks off the frame whether another window or a command that cannot
    /// reach this one changed the file. [`Queue::take_outside`] then has it.
    pub fn look(&self) {
        if let Storage::File(writer) = &self.storage {
            writer.look();
        }
    }

    /// [`Queue::look`] and [`Queue::take_outside`] at once, before Apply
    /// makes a plan. A held queue counts as applied until [`Queue::freed`]
    /// took the file back. A queue in memory has no file.
    pub fn look_now(&mut self) -> Looked {
        let (looked, found) = match &self.storage {
            Storage::Memory => return Looked::Same,
            Storage::Held(_) => return Looked::Applied,
            Storage::File(writer) => writer.look_now(),
        };

        self.take_found(&found);
        looked
    }

    /// Holds the file as the writer task does while it writes.
    #[cfg(any(test, feature = "testing"))]
    pub fn writing(&self) -> Option<super::file::Writing> {
        match &self.storage {
            Storage::File(writer) => Some(writer.writing()),
            Storage::Memory | Storage::Held(_) => None,
        }
    }

    /// Takes what other writers did to the file, as [`Queue::take`] does.
    /// Returns whether they changed anything.
    pub fn take_outside(&mut self) -> bool {
        let found = match &self.storage {
            Storage::File(writer) => writer.found(),
            Storage::Memory | Storage::Held(_) => return false,
        };

        self.take_found(&found);
        !found.is_empty()
    }

    fn take_found(&mut self, found: &[QueueEdit]) {
        if found.is_empty() {
            return;
        }

        match domains::all() {
            Ok(domains) => {
                for edit in found {
                    self.take(edit, &domains);
                }
            }
            Err(error) => tracing::error!("the change domains are broken: {error}"),
        }
    }
}
