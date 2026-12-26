//! What a guard does without its part: it waits for the first probe, then
//! drops its changes with a reason. The guards here do nothing else: hblock
//! and the Wi-Fi backend.

#[cfg(test)]
mod tests;

use toolbox_state::probes::{Probe, Read};

use super::{ReadPart, ReadState, Rejected, Why, reject_refused};
use crate::domains::{Hblock, WifiBackends};
use crate::{ChangeSet, Domain, Snapshot};

/// Why a guard could not check its changes yet. It runs again with the next
/// snapshot, and until then Apply is held.
///
/// A part the system lacks never comes, so its lack is no wait but a
/// [`Why`] of [`part_or_why`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Wait {
    FirstProbe(NotYet),
    /// A part no probe reads.
    OnDemand(ReadPart),
    /// The last read of the accounts, the unit files or the packages failed, the
    /// next may bring them.
    Unread,
}

/// The first probe has not ended. Only [`ended`] makes one.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NotYet(());

impl From<NotYet> for Wait {
    fn from(not_yet: NotYet) -> Self {
        Self::FirstProbe(not_yet)
    }
}

pub(crate) fn recheck_hblock(
    changes: &mut ChangeSet,
    snapshot: &Snapshot,
) -> Result<Vec<Rejected>, Wait> {
    drop_without_part::<Hblock>(changes, snapshot, Probe::Hblock)
}

pub(crate) fn recheck_wifi_backend(
    changes: &mut ChangeSet,
    snapshot: &Snapshot,
) -> Result<Vec<Rejected>, Wait> {
    drop_without_part::<WifiBackends>(changes, snapshot, Probe::WifiBackend)
}

/// `current` as `snapshot` holds it, or why `probes` delivered none.
///
/// # Errors
///
/// [`NotYet`] before the first probe: a part that was not read yet is no part
/// the system lacks.
pub(super) fn part_or_why<'part, T>(
    snapshot: &Snapshot,
    current: Option<&'part T>,
    probes: &[Probe],
) -> Result<Result<&'part T, Why>, NotYet> {
    let read = Read::of(snapshot, current, probes);
    ended(read)?;

    if let Some(part) = current {
        return Ok(Ok(part));
    }

    let text = if read == Read::Failed {
        "changes-why-part-unread"
    } else {
        "changes-why-part-missing"
    };

    let names: Vec<&str> = probes.iter().map(|probe| probe.as_str()).collect();
    Ok(Err(Why::text(text, names.join(", "))))
}

/// [`part_or_why`] of a part whose failed read passes.
///
/// # Errors
///
/// [`Wait`] before the first probe and after a failed read.
pub(super) fn part_or_wait<'part, T>(
    snapshot: &Snapshot,
    current: Option<&'part T>,
    probe: Probe,
) -> Result<Result<&'part T, Why>, Wait> {
    if Read::of(snapshot, current, &[probe]) == Read::Failed {
        return Err(Wait::Unread);
    }

    Ok(part_or_why(snapshot, current, &[probe])?)
}

/// Whether a part [`part_or_wait`] waits for could not be read.
pub fn read_state(snapshot: &Snapshot) -> ReadState {
    let waited = [Probe::MaskedUnits, Probe::MaskedUserUnits, Probe::Packages];

    if Read::of(snapshot, None::<&()>, &waited) == Read::Failed {
        ReadState::Failed
    } else {
        ReadState::Waiting
    }
}

/// # Errors
///
/// [`NotYet`] for a `read` the first probe may still bring.
pub(super) const fn ended(read: Read) -> Result<(), NotYet> {
    match read {
        Read::NotYet => Err(NotYet(())),
        Read::Known | Read::Failed | Read::Absent => Ok(()),
    }
}

pub(super) fn reject_all<D>(changes: &mut ChangeSet, why: &Why) -> Vec<Rejected>
where
    D: Domain,
{
    reject_refused::<D>(changes, |_, _, _| Some(why.clone()))
}

fn drop_without_part<D>(
    changes: &mut ChangeSet,
    snapshot: &Snapshot,
    probe: Probe,
) -> Result<Vec<Rejected>, Wait>
where
    D: Domain,
{
    Ok(match part_or_why(snapshot, D::state(snapshot), &[probe])? {
        Ok(_) => Vec::new(),
        Err(why) => reject_all::<D>(changes, &why),
    })
}
