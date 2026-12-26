use std::path::Path;

use toolbox_fs::Backup;
use toolbox_plan::procedure::CHAOTIC_MIRRORLIST;
use toolbox_plan::protocol::Outcome;
use toolbox_plan::{Mirrorlist, StepId};

use super::unsynced;
use crate::apply::EventSink;
use crate::report::{failure, note};
use crate::secure::{self, SaveError};

/// Writes the Chaotic-AUR mirrorlist below `root` and keeps the old one as
/// `chaotic-mirrorlist.bak`.
///
/// # Errors
///
/// When `etc/pacman.d` below `root` is missing or reached through a
/// symlink, or the write fails.
pub(super) fn install_mirrorlist(
    root: &Path,
    mirrorlist: &Mirrorlist,
) -> Result<Backup, SaveError> {
    let (dir, name) = secure::open_parent(root, CHAOTIC_MIRRORLIST)?;
    let backup = format!("{name}.bak");

    secure::replace_unread(&dir, name, mirrorlist.as_str().as_bytes(), Some(&backup))
}

pub(super) fn mirrorlist_written(
    step: StepId,
    result: Result<Backup, SaveError>,
    sink: &mut dyn EventSink,
) -> Outcome {
    match result {
        Ok(Backup::Kept) => note(
            step,
            sink,
            "wrote the Chaotic-AUR mirrorlist, the old one is chaotic-mirrorlist.bak",
            Outcome::Succeeded,
        ),
        Ok(Backup::None) => note(
            step,
            sink,
            "wrote the Chaotic-AUR mirrorlist",
            Outcome::Succeeded,
        ),
        Err(SaveError::Unsynced(error)) => {
            failure(step, sink, unsynced("the Chaotic-AUR mirrorlist", error))
        }
        Err(SaveError::NotWritten(error)) => failure(
            step,
            sink,
            format!("cannot write the Chaotic-AUR mirrorlist: {error}"),
        ),
    }
}
