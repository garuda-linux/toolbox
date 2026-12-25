//! The guard of queued At boot changes. Their unit file may be deleted
//! outside the app at any time, and `systemctl enable` could only fail.

use toolbox_plan::UnitName;
use toolbox_state::SetPart;
use toolbox_state::packages::template_of;
use toolbox_state::parts::{ListedUnits, ListedUserUnits};
use toolbox_state::probes::FailedProbes;

use crate::domains::{SystemUnits, UserUnits};
use crate::features::packages::queue::brings_packages;
use crate::features::{Rejected, Why, reject_refused};
use crate::{ChangeSet, Domain, Snapshot};

/// Drops the At boot changes of units without a file. All stay while a
/// queued package may still bring the unit.
///
/// A mask stays, as systemd masks a unit without a file too.
///
/// `None` before the first probe. A listing that failed drops nothing.
pub fn recheck(changes: &mut ChangeSet, snapshot: &Snapshot) -> Option<Vec<Rejected>> {
    // toolbox-lint: allow(guard-without-reason) Every probe run leaves this part, so only the first is waited for.
    snapshot.part::<FailedProbes>()?;

    if brings_packages(changes) {
        return Some(Vec::new());
    }

    let mut dropped = unlisted::<SystemUnits, ListedUnits>(changes, snapshot);
    dropped.extend(unlisted::<UserUnits, ListedUserUnits>(changes, snapshot));
    Some(dropped)
}

fn unlisted<D, P>(changes: &mut ChangeSet, snapshot: &Snapshot) -> Vec<Rejected>
where
    D: Domain<Item = UnitName>,
    P: SetPart<Of = UnitName>,
{
    let Some(listed) = snapshot
        .part::<P>()
        .map(SetPart::set)
        .filter(|listed| !listed.is_empty())
    else {
        return Vec::new();
    };

    reject_refused::<D>(changes, |unit, _, _| {
        let has_file = listed.contains(unit)
            || template_of(unit).is_some_and(|template| listed.contains(&template));

        (!has_file).then(|| Why::text("changes-why-unit-gone", unit.as_str()))
    })
}
