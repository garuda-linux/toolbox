//! The Apply that was clicked and cannot be sent yet.
//!
//! Each frame App takes edits from outside first, then tries the file
//! again, then lands build orders and at last asks for new ones. So a wait
//! meets the queue as it is, and one that ends in a frame is sent in that
//! frame.

#[cfg(test)]
mod tests;

use toolbox_core::features::services::Answer;
use toolbox_services::aur_orders::Ask;

/// `revision` is the queue's when Apply was clicked, so an edit meanwhile
/// drops the Apply.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) enum ApplyWait {
    #[default]
    None,
    /// A fresh read of every build order comes first.
    Orders { revision: u64 },
    /// The queue's file is being written, which takes a frame or two.
    File {
        revision: u64,
        focus: Focus,
        answer: Answer,
    },
    /// The queue would stop what the session lives on, which its dialog
    /// asks about.
    Question { revision: u64, focus: Focus },
}

/// Whether the Console takes the keyboard focus once it opens.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Focus {
    Taken,
    Left,
}

impl ApplyWait {
    /// Whether every build order is read again for this Apply. Another
    /// click on Apply adds nothing then.
    pub const fn for_orders(self) -> bool {
        matches!(self, Self::Orders { revision: _ })
    }

    /// Ends the wait for the file. Returns the focus of the plan to try
    /// again and the answer it got, `None` when nothing waited or the queue
    /// is another one now.
    pub fn file_again(&mut self, queue: u64) -> Option<(Focus, Answer)> {
        let Self::File {
            revision,
            focus,
            answer,
        } = *self
        else {
            return None;
        };

        *self = Self::None;
        (revision == queue).then_some((focus, answer))
    }

    /// The focus of the plan whose question is open. The question ends once
    /// the queue is another one than it asks about.
    pub const fn question(&mut self, queue: u64) -> Option<Focus> {
        let Self::Question { revision, focus } = *self else {
            return None;
        };

        if revision != queue {
            *self = Self::None;
            return None;
        }

        Some(focus)
    }

    /// A read of build orders landed, or `None` for one that failed, and
    /// its orders took the queue from the revision `before` to `after`.
    /// Returns whether the plan goes out now.
    pub fn landed(&mut self, read: Option<Ask>, before: u64, after: u64) -> bool {
        let Self::Orders { revision } = *self else {
            return false;
        };

        // The window's own fill changed the queue, which is no edit of the
        // user, so an Apply that still waits for its read keeps its place.
        *self = match read {
            Some(Ask::Waiting) if revision == before => Self::Orders { revision: after },
            Some(Ask::Waiting | Ask::Every) | None => Self::None,
        };

        read == Some(Ask::Every) && revision == before
    }
}
