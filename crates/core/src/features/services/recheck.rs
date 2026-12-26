//! The guards of queued At boot and mask changes. A unit file may be deleted
//! outside the app at any time, and `systemctl enable` could only fail.

use std::collections::BTreeSet;

use toolbox_plan::{Toggle, UnitName, UnitScope};
use toolbox_state::packages::template_of;
use toolbox_state::parts::{
    ListedUnits, ListedUserUnits, MaskLimits, SystemMaskLimits, UserMaskLimits,
};
use toolbox_state::probes::{FailedProbes, Probe, Read};
use toolbox_state::services::{UnitMask, is_listed_type};

use super::wish::{UnitWish, queued_wishes, wish_refusal};
use crate::domains::{SystemUnitMasks, SystemUnits, UserUnitMasks, UserUnits};
use crate::features::missing::{Wait, ended, part_or_wait, reject_all};
use crate::features::packages::queue::brings_packages;
use crate::features::{Rejected, Why, reject_refused};
use crate::{ChangeSet, Domain, Snapshot};

/// Drops the At boot changes of units without a file. All stay while a
/// queued package may still bring the unit.
///
/// A listing that failed drops nothing.
///
/// # Errors
///
/// [`Wait`] before the first probe.
pub fn recheck(changes: &mut ChangeSet, snapshot: &Snapshot) -> Result<Vec<Rejected>, Wait> {
    ended(Read::of(snapshot, snapshot.part::<FailedProbes>(), &[]))?;

    if brings_packages(changes) {
        return Ok(Vec::new());
    }

    let system = snapshot.part::<ListedUnits>().map(|units| &units.0);
    let user = snapshot.part::<ListedUserUnits>().map(|units| &units.0);

    let mut dropped = unlisted::<SystemUnits>(changes, system);
    dropped.extend(unlisted::<UserUnits>(changes, user));
    Ok(dropped)
}

pub fn recheck_system_masks(
    changes: &mut ChangeSet,
    snapshot: &Snapshot,
) -> Result<Vec<Rejected>, Wait> {
    let limits = snapshot.part::<SystemMaskLimits>().map(|limits| &limits.0);
    let limits = part_or_wait(snapshot, limits, Probe::MaskedUnits)?;

    Ok(refused_masks::<SystemUnitMasks>(
        changes,
        UnitScope::System,
        limits,
    ))
}

pub fn recheck_user_masks(
    changes: &mut ChangeSet,
    snapshot: &Snapshot,
) -> Result<Vec<Rejected>, Wait> {
    let limits = snapshot.part::<UserMaskLimits>().map(|limits| &limits.0);
    let limits = part_or_wait(snapshot, limits, Probe::MaskedUserUnits)?;

    Ok(refused_masks::<UserUnitMasks>(
        changes,
        UnitScope::User,
        limits,
    ))
}

/// Drops the mask changes the page would refuse, and masks of what it never
/// lists. A mask of a unit the session lives on stays, as Apply asks about it.
///
/// A mask stays without a unit file, as systemd sets it all the same.
fn refused_masks<D>(
    changes: &mut ChangeSet,
    scope: UnitScope,
    limits: Result<&MaskLimits, Why>,
) -> Vec<Rejected>
where
    D: Domain<Item = UnitName, Wish = Toggle>,
{
    let limits = match limits {
        Ok(limits) => limits,
        Err(why) => return reject_all::<D>(changes, &why),
    };

    reject_refused::<D>(changes, |unit, wish, changes| {
        if *wish == Toggle::On
            && let Some(text) = never_listed(unit, limits)
        {
            return Some(Why::text(text, unit.as_str()));
        }

        let wish = UnitWish::Masked(*wish);

        // A lasting mask refuses no wish for a mask.
        let mask = if limits.at_runtime.contains(unit) {
            UnitMask::Runtime
        } else {
            UnitMask::Off
        };

        let (boot, _) = queued_wishes(unit, scope, changes);
        let refusal = wish_refusal(wish, mask, boot, limits.own_files.contains(unit))?;

        Some(Why::text(refusal.text_id(), unit.as_str()))
    })
}

/// Why the page never offers a mask of `unit`, so a queue that holds one was
/// written by hand. Apply asks about units by their own names and would pass
/// both.
fn never_listed(unit: &UnitName, limits: &MaskLimits) -> Option<&'static str> {
    let is_alias = |name: &UnitName| limits.aliases.contains(name);

    if !is_listed_type(unit.as_str()) {
        Some("changes-why-unit-type")
    } else if is_alias(unit) || template_of(unit).is_some_and(|template| is_alias(&template)) {
        Some("changes-why-unit-alias")
    } else {
        None
    }
}

fn unlisted<D>(changes: &mut ChangeSet, listed: Option<&BTreeSet<UnitName>>) -> Vec<Rejected>
where
    D: Domain<Item = UnitName>,
{
    let Some(listed) = listed.filter(|listed| !listed.is_empty()) else {
        return Vec::new();
    };

    reject_refused::<D>(changes, |unit, _, _| {
        let has_file = listed.contains(unit)
            || template_of(unit).is_some_and(|template| listed.contains(&template));

        (!has_file).then(|| Why::text("changes-why-unit-gone", unit.as_str()))
    })
}
