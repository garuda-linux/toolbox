//! What a guard does without its part: it waits for the first probe, then
//! drops its changes with a reason. The guards here do nothing else: new
//! groups (the account files), hblock and the Wi-Fi backend.

#[cfg(test)]
mod tests;

use toolbox_state::probes::{Probe, Read};

use super::{Rejected, Why, reject_refused};
use crate::domains::{Hblock, NewGroups, WifiBackends};
use crate::{ChangeSet, Domain, Snapshot};

pub(crate) fn recheck_new_groups(
    changes: &mut ChangeSet,
    snapshot: &Snapshot,
) -> Option<Vec<Rejected>> {
    drop_without_part::<NewGroups>(changes, snapshot, Probe::Accounts)
}

pub(crate) fn recheck_hblock(
    changes: &mut ChangeSet,
    snapshot: &Snapshot,
) -> Option<Vec<Rejected>> {
    drop_without_part::<Hblock>(changes, snapshot, Probe::Hblock)
}

pub(crate) fn recheck_wifi_backend(
    changes: &mut ChangeSet,
    snapshot: &Snapshot,
) -> Option<Vec<Rejected>> {
    drop_without_part::<WifiBackends>(changes, snapshot, Probe::WifiBackend)
}

/// `current` as `snapshot` holds it, or why `probes` delivered none. `None`
/// before the first probe: a part that was not read yet is no part the system
/// lacks.
pub(super) fn part_or_why<'part, T>(
    snapshot: &Snapshot,
    current: Option<&'part T>,
    probes: &[Probe],
) -> Option<Result<&'part T, Why>> {
    let text = match Read::of(snapshot, current, probes) {
        Read::NotYet => return None,
        Read::Known => return current.map(Ok),
        Read::Failed => "changes-why-part-unread",
        Read::Absent => "changes-why-part-missing",
    };

    let names: Vec<&str> = probes.iter().map(|probe| probe.as_str()).collect();
    Some(Err(Why::text(text, names.join(", "))))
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
) -> Option<Vec<Rejected>>
where
    D: Domain,
{
    Some(match part_or_why(snapshot, D::state(snapshot), &[probe])? {
        Ok(_) => Vec::new(),
        Err(why) => reject_all::<D>(changes, &why),
    })
}
