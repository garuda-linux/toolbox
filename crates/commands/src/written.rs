//! The end of a run: whether everything reached its reader, and the
//! errors kept for the end.

#[cfg(test)]
mod tests;

use std::io::{self, Write as _};

use toolbox_cli::Exit;

use crate::out::{Ended, OutputSettings, kept_errors, lost};
use crate::start::CLOSED;

/// The command's own code, or what lost the output. A reader that
/// stopped early (`| head`) chose to, and a hangup took the terminal, so
/// those end quietly.
///
/// # Errors
///
/// The kind of the first write or flush that failed.
pub const fn finished(exit: Exit, failed: Option<io::ErrorKind>) -> Result<Exit, io::ErrorKind> {
    match (exit, failed) {
        (Exit::HungUp, _) | (_, None | Some(io::ErrorKind::BrokenPipe)) => Ok(exit),
        (_, Some(kind)) => Err(kind),
    }
}

/// The exit code of a run that `ended`, with the kept errors written.
/// `change` is a command that changes the system, not in a dry run.
pub fn ended(exit: Exit, ended: Ended, settings: OutputSettings, change: bool) -> Exit {
    let Ended { mut kept, failed } = ended;
    let exit = finished(exit, failed).unwrap_or_else(|kind| {
        kept.extend(lost(settings, &kind, lost_hint(exit, change)));
        Exit::Failure
    });

    write!(io::stderr(), "{}", kept_errors(&kept, exit)).ok();
    exit
}

/// A run that ends before it starts, its standard output closed.
pub fn ended_closed(settings: OutputSettings) -> Exit {
    let kept = lost(settings, &CLOSED, None).into_iter().collect();
    ended(Exit::Failure, Ended { kept, failed: None }, settings, false)
}

/// The hint under lost output: a change that worked was carried out all
/// the same, which the exit code 1 does not tell.
pub const fn lost_hint(exit: Exit, change: bool) -> Option<&'static str> {
    if change && matches!(exit, Exit::Success) {
        Some("the change itself ended well, only its output is lost")
    } else {
        None
    }
}
