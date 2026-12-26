//! What still needs a package that is to go.

use std::collections::BTreeSet;

use toolbox_core::ChangeSet;
use toolbox_core::domains::Packages;
use toolbox_core::features::packages::graph::Graph;
use toolbox_plan::PackageName;
use toolbox_state::Snapshot;
use toolbox_state::packages::PackageGraph;

use crate::change::Refused;
use crate::out::quoted;

/// Refuses a removal pacman would refuse, as the page does.
///
/// # Errors
///
/// [`Refused::Rule`] with the packages that still need one of `packages`.
pub fn none_needed(packages: &[PackageName], snapshot: &Snapshot) -> Result<(), Refused> {
    let notes = still_needed(packages, snapshot, &ChangeSet::default());
    if notes.is_empty() {
        return Ok(());
    }

    // One line, as what follows the first is printed as a hint.
    Err(Refused::Rule(notes.join(". ")))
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
                    "`{package}` is still needed by {}, remove that first or both together",
                    quoted(users)
                )
            })
        })
        .collect()
}
