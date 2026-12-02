//! The end of a run: whether everything reached its reader, and the
//! errors kept for the end.

#[cfg(test)]
mod tests;

use std::io::{self, Write as _};

use toolbox_cli::Exit;

use crate::out::{Ended, OutputSettings, kept_errors, lost};

/// The command's own code, or what lost the output. A reader that
/// stopped early (`| head`) chose to, so that ends quietly.
///
/// # Errors
///
/// The kind of the first write or flush that failed.
pub const fn finished(exit: Exit, failed: Option<io::ErrorKind>) -> Result<Exit, io::ErrorKind> {
    match failed {
        None | Some(io::ErrorKind::BrokenPipe) => Ok(exit),
        Some(kind) => Err(kind),
    }
}

/// The exit code of a run that `ended`, with the kept errors written.
pub fn ended(exit: Exit, ended: Ended, settings: OutputSettings) -> Exit {
    let Ended { mut kept, failed } = ended;
    let exit = finished(exit, failed).unwrap_or_else(|kind| {
        kept.extend(lost(settings, kind));
        Exit::Failure
    });

    write!(io::stderr(), "{}", kept_errors(&kept, exit)).ok();
    exit
}
