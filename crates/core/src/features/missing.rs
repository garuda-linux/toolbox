//! The guards of the domains whose page refuses every change while their part
//! is missing: new groups (the account files), hblock and the Wi-Fi backend.
//! With the part known these guards drop nothing.

#[cfg(test)]
mod tests;

use toolbox_state::probes::{FailedProbes, Probe};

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

/// `None` before the first probe: a part that was not read yet is no part
/// the system lacks.
fn drop_without_part<D>(
    changes: &mut ChangeSet,
    snapshot: &Snapshot,
    probe: Probe,
) -> Option<Vec<Rejected>>
where
    D: Domain,
{
    let failed = snapshot.part::<FailedProbes>()?;

    if D::state(snapshot).is_some() {
        return Some(Vec::new());
    }

    let text = if failed.contains(probe) {
        "changes-why-part-unread"
    } else {
        "changes-why-part-missing"
    };

    Some(reject_refused::<D>(changes, |_, _, _| {
        Some(Why::text(text, probe.as_str()))
    }))
}
