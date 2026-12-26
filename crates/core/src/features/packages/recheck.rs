//! The guard of every queued package removal, whether a click, a
//! command, the session bus or a saved queue brought it.
//!
//! The Kernels guard keeps the kernels, this one the protected list and
//! what `pacman -Rns` takes along.

#[cfg(test)]
mod tests;

use toolbox_plan::{PackageName, Toggle};
use toolbox_state::packages::PackageGraph;
use toolbox_state::probes::Probe;

use super::queue;
use crate::domains::Packages;
use crate::features::missing::{Wait, part_or_why};
use crate::features::{Rejected, Why, reject, reject_refused};
use crate::{ChangeSet, Snapshot};

/// Drops the removals the package rules refuse, and each of them without the
/// graph.
///
/// The removals are checked by name against the batch so far, so of two that
/// free a protected dependency only together the second by name loses its place
/// in the queue.
///
/// # Errors
///
/// [`Wait`] while a removal waits for the first probe.
pub(crate) fn recheck(changes: &mut ChangeSet, snapshot: &Snapshot) -> Result<Vec<Rejected>, Wait> {
    let removals = queue::queued_removals(changes);

    if removals.is_empty() {
        return Ok(Vec::new());
    }

    let graph = snapshot.part::<PackageGraph>();
    if let Err(why) = part_or_why(snapshot, graph, &[Probe::PackageGraph])? {
        return Ok(reject_refused::<Packages>(changes, |_, wish, _| {
            (!wish.is_on()).then(|| why.clone())
        }));
    }

    let mut kept: Vec<PackageName> = Vec::new();
    let mut dropped = Vec::new();

    for package in removals {
        let mut batch = kept.clone();
        batch.push(package.clone());

        let allowed = queue::protection_over(core::slice::from_ref(&package), &batch, snapshot);

        match allowed {
            Ok(()) => kept = batch,
            Err(refused) => {
                let why = Why::of(refused.refusal, refused.subject.as_str());
                dropped.push(reject::<Packages>(changes, &package, &Toggle::Off, why));
            }
        }
    }

    Ok(dropped)
}
