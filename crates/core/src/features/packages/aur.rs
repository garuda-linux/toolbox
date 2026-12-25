//! The Packages page's AUR list and how its rows stand against the queue.
//!
//! The search looks in names, descriptions and keywords. Installs are builds of
//! the AUR domain, on the split path or by paru, removals are the packages
//! domain's.

pub mod build;
#[cfg(test)]
mod tests;
pub mod upgrade;

use std::collections::{BTreeMap, BTreeSet};

use toolbox_plan::{PackageName, Toggle};
use toolbox_state::aur::{AurIndex, AurPackage, AurRoute, RouteKind};
use toolbox_state::parts::InstalledPackages;
use toolbox_text::OutsideText;

use super::clash;
pub use super::clash::{Room, make_room};
use super::graph::dependency_name;
use super::list::RowState;
use super::queue::{Refusal, part_for};
use crate::domains::{AurPackages, AurWish, BuildOrder, Packages, queued_builds};
use crate::features::search::ranked::Rank as SearchRank;
use crate::features::search::{Needle, folded};
use crate::features::toggles::Subject;
use crate::features::{Refused, Rejected, Why, reject_refused};
use crate::{ChangeSet, Snapshot};

/// The dump with its texts folded once, so a keystroke compares without
/// a new string per package.
#[derive(Clone, Debug, Default)]
pub struct AurCatalog {
    index: AurIndex,
    names: Vec<String>,
    texts: Vec<String>,
    /// The places in the most popular first, so a search needs no sort.
    popular: Vec<usize>,
}

/// The names and conflicts of the AUR's copy, a part added to the snapshot once
/// the copy is read, for [`recheck`] and the conflicts of [`toggle`].
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct AurNames {
    pub names: BTreeSet<PackageName>,
    /// The names each package's `conflicts` list names, without versions.
    /// Only packages that name one are listed.
    pub conflicts: BTreeMap<PackageName, Vec<PackageName>>,
}

impl toolbox_state::Part for AurNames {}

impl AurCatalog {
    /// Folding a hundred thousand texts takes a while, so this runs where
    /// the dump is read, off the frame.
    pub fn new(mut index: AurIndex) -> Self {
        index
            .packages
            .sort_by(|left, right| left.name.cmp(&right.name));

        let names = index
            .packages
            .iter()
            .map(|package| folded(package.name.as_str()))
            .collect();

        let texts = index
            .packages
            .iter()
            .map(|package| {
                format!(
                    "{}\n{}\n{}",
                    folded(package.name.as_str()),
                    folded(&package.description),
                    folded(&keywords(&package.keywords))
                )
            })
            .collect();

        let mut popular: Vec<usize> = (0..index.packages.len()).collect();
        let popularity = |place: &usize| {
            index
                .packages
                .get(*place)
                .map_or(0.0_f64, |package| package.popularity)
        };

        popular.sort_by(|left, right| popularity(right).total_cmp(&popularity(left)));

        Self {
            index,
            names,
            texts,
            popular,
        }
    }

    /// Every package, sorted by name.
    pub fn entries(&self) -> &[AurPackage] {
        &self.index.packages
    }

    pub fn entry(&self, name: &PackageName) -> Option<&AurPackage> {
        let packages = &self.index.packages;
        let place = packages
            .binary_search_by(|package| package.name.cmp(name))
            .ok()?;

        packages.get(place)
    }

    /// Every package's name and conflicts, for the snapshot's [`AurNames`].
    pub fn names(&self) -> AurNames {
        let conflicts = self
            .index
            .packages
            .iter()
            .filter_map(|package| {
                let names: Vec<PackageName> = package
                    .conflicts
                    .iter()
                    .filter_map(|conflict| {
                        PackageName::new(dependency_name(conflict.as_str()).trim()).ok()
                    })
                    .collect();

                (!names.is_empty()).then(|| (package.name.clone(), names))
            })
            .collect();

        AurNames {
            names: self
                .index
                .packages
                .iter()
                .map(|package| package.name.clone())
                .collect(),
            conflicts,
        }
    }

    pub const fn downloaded(&self) -> jiff::Timestamp {
        self.index.downloaded
    }

    /// The last download of a newer copy failed.
    pub const fn stale(&self) -> bool {
        self.index.stale
    }

    /// Places in [`AurCatalog::entries`], the most popular first.
    pub fn ranked<'a>(
        &'a self,
        needle: &'a Needle,
    ) -> impl Iterator<Item = (SearchRank, usize)> + 'a {
        self.popular.iter().filter_map(|&place| {
            let rank = needle.rank_folded(self.names.get(place)?, self.texts.get(place)?)?;
            Some((rank, place))
        })
    }

    /// The places in [`AurCatalog::entries`] that `search` matches, in
    /// the order of [`SearchRank`], each rank the most popular first.
    /// Without a search every package, the most popular first.
    pub fn view(&self, search: &str) -> Vec<usize> {
        let needle = Needle::new(search);

        if needle.is_empty() {
            return self.popular.clone();
        }

        let mut hits: Vec<(SearchRank, usize)> = self.ranked(&needle).collect();
        hits.sort_by_key(|(rank, _)| *rank);
        hits.into_iter().map(|(_, place)| place).collect()
    }
}

fn keywords(keywords: &[OutsideText]) -> String {
    keywords
        .iter()
        .map(OutsideText::as_str)
        .collect::<Vec<_>>()
        .join("\n")
}

/// How `package` of the AUR list stands: installed as the snapshot says,
/// a queued build as `On`, a queued removal as `Off`.
pub fn row_state(package: &PackageName, snapshot: &Snapshot, changes: &ChangeSet) -> RowState {
    let build = changes
        .wish::<AurPackages>(package)
        .map(|_queued| Toggle::On);

    let removal = changes
        .wish::<Packages>(package)
        .copied()
        .filter(|wish| !wish.is_on());

    RowState {
        installed: snapshot
            .part::<InstalledPackages>()
            .is_some_and(|installed| installed.0.contains(package)),
        queued: build.or(removal),
    }
}

/// A click on an AUR row: `On` queues a build or takes a removal back,
/// `Off` queues a removal or takes a build back.
///
/// # Errors
///
/// [`Refusal::Unread`] while the installed packages are not known, or why
/// the build cannot go together with an installed package or another change.
pub fn toggle(
    package: &PackageName,
    wish: Toggle,
    snapshot: &Snapshot,
    changes: &mut ChangeSet,
) -> Result<(), Refused<Refusal, Subject>> {
    let installed = part_for::<InstalledPackages>(snapshot, package)?
        .0
        .contains(package);

    let mut next = changes.clone();
    match (wish, installed) {
        (Toggle::On, true) => next.remove::<Packages>(package),
        (Toggle::On, false) => {
            let queued = build_wish(package, snapshot, changes)?;
            next.want::<AurPackages>(package.clone(), queued, snapshot);
        }
        (Toggle::Off, true) => {
            super::queue::may_remove(package, changes, snapshot)?;
            next.want::<Packages>(package.clone(), Toggle::Off, snapshot);
        }
        (Toggle::Off, false) => next.remove::<AurPackages>(package),
    }

    clash::commit(changes, next, snapshot)
}

/// What [`toggle`] checks before it queues a build, for a page that asks
/// a question first: a build that is refused is not asked about.
///
/// # Errors
///
/// As [`toggle`] of a package that is not installed.
pub fn may_build(
    package: &PackageName,
    snapshot: &Snapshot,
    changes: &ChangeSet,
) -> Result<(), Refused<Refusal, Subject>> {
    let wish = build_wish(package, snapshot, changes)?;
    let mut next = changes.clone();
    next.want::<AurPackages>(package.clone(), wish, snapshot);
    clash::allowed(changes, &next, snapshot)
}

/// Whether a new AUR build takes the split path: the helper accepts the
/// calling user's build folder. A build that waits for its order is then
/// built by the app, else by paru.
pub fn takes_split_path(snapshot: &Snapshot) -> bool {
    matches!(snapshot.part::<AurRoute>(), Some(AurRoute::Accepted))
}

/// The reason the helper refuses the calling user's build folder, which is
/// why a setup takes paru's own path. `None` while the route is accepted or
/// not read.
pub fn route_refusal(snapshot: &Snapshot) -> Option<RouteKind> {
    match snapshot.part::<AurRoute>() {
        Some(AurRoute::Refused(kind)) => Some(*kind),
        Some(AurRoute::Accepted) | None => None,
    }
}

/// The wish a new build of `package` queues: the split path when the helper
/// accepts the route, else paru's own build. Only the split path checks
/// conflicts, as paru asks the user itself when a conflict comes up. A
/// package that is queued for removal is no conflict: it goes before the
/// build is installed.
///
/// # Errors
///
/// [`Refusal::Unread`] without the route answer, or without the AUR's
/// names on the split path, [`Refusal::Conflicts`] for an installed package
/// the split path would conflict with.
fn build_wish(
    package: &PackageName,
    snapshot: &Snapshot,
    changes: &ChangeSet,
) -> Result<AurWish, Refused<Refusal, Subject>> {
    match snapshot.part::<AurRoute>() {
        None => Err(Refusal::Unread.of(package)),
        Some(AurRoute::Refused(_)) => Ok(AurWish::Paru),
        Some(AurRoute::Accepted) => {
            part_for::<AurNames>(snapshot, package)?;
            part_for::<InstalledPackages>(snapshot, package)?;

            clash::rival_of_build(package, changes, snapshot).map_or(Ok(AurWish::Waiting), |with| {
                Err(Refusal::Conflicts.of(&with))
            })
        }
    }
}

/// Gives the queued build of `package` its `order`, or waits for it again
/// without one. A paru build and a package that is not queued keep their
/// wish.
pub fn give_order(
    changes: &mut ChangeSet,
    snapshot: &Snapshot,
    package: &PackageName,
    order: Option<BuildOrder>,
) {
    let wish = match (changes.wish::<AurPackages>(package), order) {
        (None | Some(AurWish::Paru), _) => return,
        (Some(_), Some(order)) => AurWish::Built(order),
        (Some(_), None) => AurWish::Waiting,
    };

    changes.want::<AurPackages>(package.clone(), wish, snapshot);
}

/// The queued AUR builds that need a build order read before a plan: the
/// waiting ones and the built ones, as an apply reads every order again.
pub fn needing_orders(changes: &ChangeSet) -> Vec<PackageName> {
    queued_builds(changes, AurWish::is_split)
}

/// Whether the queued build `wish` of `package` can run, once the snapshot
/// holds the AUR's names. Paru asks about a conflict itself, so only a
/// split build counts.
///
/// # Errors
///
/// [`Refusal::NotOffered`] for a name the AUR's copy lacks,
/// [`Refusal::Conflicts`] for an installed package in the way.
pub fn may_run(
    package: &PackageName,
    wish: &AurWish,
    snapshot: &Snapshot,
    changes: &ChangeSet,
) -> Result<(), Refused<Refusal, Subject>> {
    let known = snapshot
        .part::<AurNames>()
        .is_none_or(|names| names.names.contains(package));

    if !known {
        return Err(Refusal::NotOffered.of(package));
    }

    match build_wish(package, snapshot, changes) {
        Err(refused) if wish.is_split() && refused.refusal == Refusal::Conflicts => Err(refused),
        Ok(_) | Err(_) => Ok(()),
    }
}

/// Holds a queued AUR build from the session bus or a saved file to what a
/// click checks. `None` until the snapshot holds the copy's names.
///
/// A name the AUR's copy lacks is dropped, and so is a split build that
/// conflicts with an installed package. A build that waits for an order
/// under a refused route becomes paru's.
pub(crate) fn recheck(changes: &mut ChangeSet, snapshot: &Snapshot) -> Option<Vec<Rejected>> {
    // toolbox-lint: allow(guard-without-reason) No probe reads the copy. `Guard::hold` names its own read, also when it failed.
    snapshot.part::<AurNames>()?;

    let dropped = reject_refused::<AurPackages>(changes, |item, wish, changes| {
        let refused = may_run(item, wish, snapshot, changes).err()?;

        Some(if refused.refusal == Refusal::Conflicts {
            Why::of(refused.refusal, refused.subject.as_str())
        } else {
            Why::text("changes-why-aur-gone", item.as_str())
        })
    });

    if matches!(snapshot.part::<AurRoute>(), Some(AurRoute::Refused(_))) {
        for package in needing_orders(changes) {
            changes.want::<AurPackages>(package, AurWish::Paru, snapshot);
        }
    }

    Some(dropped)
}
