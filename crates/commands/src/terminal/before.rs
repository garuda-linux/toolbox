//! The terminal as it was before a program asked for a password on it.

use std::fs::File;
use std::os::fd::AsFd as _;

use rustix::termios::{OptionalActions, QueueSelector, Termios, tcflush, tcgetattr, tcsetattr};

use super::in_foreground;

/// Puts a terminal back as it was when dropped, after a program that may
/// be stopped at its password question.
#[derive(Debug)]
pub struct AsBefore {
    tty: File,
    saved: Termios,
}

impl AsBefore {
    pub fn of(tty: File) -> Option<Self> {
        let saved = tcgetattr(&tty).ok()?;
        Some(Self { tty, saved })
    }

    /// Text typed before a question opens must not answer it. pkttyagent
    /// drops it before a password, but not before the choice of an identity.
    pub fn drop_typed_ahead(&self) {
        if let Err(error) = tcflush(&self.tty, QueueSelector::IFlush) {
            tracing::warn!("text typed ahead may answer the password question: {error}");
        }
    }
}

impl Drop for AsBefore {
    fn drop(&mut self) {
        // From the background the change would stop the command instead.
        if in_foreground(self.tty.as_fd())
            && let Err(error) = tcsetattr(&self.tty, OptionalActions::Now, &self.saved)
        {
            tracing::warn!("the terminal could not be put back as it was: {error}");
        }
    }
}
