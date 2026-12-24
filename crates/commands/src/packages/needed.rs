//! What still needs a package that is to go.

use std::collections::BTreeSet;

use toolbox_core::ChangeSet;
use toolbox_core::domains::Packages;
use toolbox_core::features::packages::graph::Graph;
use toolbox_plan::{PackageName, Plan};
use toolbox_state::Snapshot;
use toolbox_state::packages::PackageGraph;

use crate::change::Refused;
use crate::out::{OutputSettings, quoted, warn};

/// A warning for each note of [`still_needed`] of a removal that `planned`.
pub(super) fn warn_still_needed(
    planned: &Result<Plan, Refused>,
    packages: &[PackageName],
    snapshot: &Snapshot,
    settings: OutputSettings,
) {
    if planned.is_err() {
        return;
    }

    for note in still_needed(packages, snapshot, &ChangeSet::default()) {
        warn(settings, &note);
    }
}

/// A note for each of `packages` that an installed package needs, as the
/// page's question before a removal has it. The others of `packages` and
/// the removals of `queued` go in the same `pacman -Rns`, so they count as
/// gone.
pub fn still_needed(
    packages: &[PackageName],
    snapshot: &Snapshot,
    queued: &ChangeSet,
) -> Vec<String> {
    let Some(local) = snapshot.part::<PackageGraph>() else {
        return Vec::new();
    };

    let graph = Graph::new(&local.0);
    let leaving: BTreeSet<&PackageName> = queued
        .queued_iter::<Packages>()
        .filter(|(_, wish)| !wish.is_on())
        .map(|(package, _)| package)
        .chain(packages)
        .collect();

    packages
        .iter()
        .filter_map(|package| {
            let users: Vec<_> = graph
                .required_by(package)
                .into_iter()
                .filter(|user| !leaving.contains(user))
                .collect();

            (!users.is_empty()).then(|| {
                format!(
                    "`{package}` is needed by {}, pacman removes nothing while that stays",
                    quoted(users)
                )
            })
        })
        .collect()
}
