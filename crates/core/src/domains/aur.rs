//! Packages built from the AUR. Removing one is a removal of the packages
//! domain, as for any other installed package.

#[cfg(test)]
mod tests;

use std::borrow::Cow;
use std::collections::BTreeSet;

use serde::de::IgnoredAny;
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use toolbox_plan::{BuildRun, PackageName, PlannedAction, UserAction};
use toolbox_state::aur::order::AurOrder;
use toolbox_state::parts::InstalledPackages;

use super::{batch, staged};
use crate::domain::{Domain, Stage, Staged, Summary};
use crate::features::packages::aur::build;
use crate::features::packages::clash::{Room, with_rooms};
use crate::features::{Guard, Guarded};
use crate::{ChangeSet, SummaryCode};

#[derive(Debug)]
pub struct AurPackages;

/// What the user wishes for an AUR package. `Paru` installs through paru's
/// own build. `Waiting` and `Built` are the split path, where the user builds
/// and the helper installs.
///
/// Only `paru` and `waiting` are ever written. The order of a `Built` wish is
/// read by the app itself, so a `built` wish from a file or the session bus
/// comes back as `Waiting`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AurWish {
    Paru,
    /// Its build order is not read yet, so it plans nothing.
    Waiting,
    Built(BuildOrder),
}

/// The order of a package, read for one apply.
///
/// `installed` holds the names of the order that were installed when it was
/// read, so an upgrade keeps their install reason. `room` holds the queued
/// removals that wait for its builds.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BuildOrder {
    pub order: AurOrder,
    pub run: BuildRun,
    pub installed: BTreeSet<PackageName>,
    pub room: Vec<Room>,
}

impl AurWish {
    /// Whether the build takes the split path: its own review and makepkg
    /// instead of paru's install.
    pub(crate) const fn is_split(&self) -> bool {
        match self {
            Self::Paru => false,
            Self::Waiting | Self::Built(_) => true,
        }
    }

    pub(crate) const fn built(&self) -> Option<&BuildOrder> {
        match self {
            Self::Built(built) => Some(built),
            Self::Paru | Self::Waiting => None,
        }
    }
}

impl BuildOrder {
    /// What the build does, for the package's row in the list of changes.
    pub fn outline(&self) -> build::Outline {
        build::outline(&self.order)
    }
}

/// The forms a wish is written in.
#[derive(Serialize)]
#[serde(rename_all = "kebab-case")]
enum Written {
    Paru,
    Waiting,
}

/// The forms a wish is read from. The body of `built` is dropped, so no
/// order from outside the app ever becomes a wish.
#[derive(Deserialize)]
#[serde(rename_all = "kebab-case")]
enum Read {
    Paru,
    Waiting,
    Built(IgnoredAny),
}

impl Serialize for AurWish {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        match self {
            Self::Paru => Written::Paru.serialize(serializer),
            Self::Waiting | Self::Built(_) => Written::Waiting.serialize(serializer),
        }
    }
}

impl<'de> Deserialize<'de> for AurWish {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        Ok(match Read::deserialize(deserializer)? {
            Read::Paru => Self::Paru,
            Read::Waiting | Read::Built(_) => Self::Waiting,
        })
    }
}

impl Domain for AurPackages {
    type Item = PackageName;
    type Wish = AurWish;
    type State = InstalledPackages;

    const ID: &'static str = "aur-packages";
    const STAGE: Stage = Stage::AUR_BUILDS;
    const SHOWN_IS_DONE: bool = true;
    const CODES: &'static [SummaryCode] = &[SummaryCode::AurInstall];
    const GUARDS: Guarded = Guarded::By(&[Guard::AurPackages]);

    fn fits(item: &PackageName, wish: &AurWish) -> bool {
        match wish {
            AurWish::Built(built) => build::mentions(&built.order, item),
            AurWish::Paru | AurWish::Waiting => true,
        }
    }

    fn is_satisfied(item: &PackageName, _wish: &AurWish, state: &InstalledPackages) -> bool {
        state.0.contains(item)
    }

    fn plan(changes: &[(&PackageName, &AurWish)]) -> Vec<Staged> {
        let names = changes
            .iter()
            .filter(|(_, wish)| !wish.is_split())
            .map(|(item, _)| (*item).clone())
            .collect();

        let mut planned = staged([batch(Self::STAGE, names, |packages| {
            PlannedAction::User(UserAction::InstallAur { packages })
        })]);

        planned.extend(split(changes));
        planned
    }

    fn key(item: &Self::Item) -> Cow<'_, str> {
        super::named_key(item)
    }

    fn summary(item: &PackageName, _wish: &AurWish) -> Summary {
        Summary::of(SummaryCode::AurInstall, item.as_str())
    }
}

/// The review comes before the first change: a "no" must leave the system as
/// it is.
const fn stage_of(action: &PlannedAction) -> Stage {
    match action {
        PlannedAction::User(UserAction::ReviewAur { bases: _ }) => Stage::REVIEWS,
        PlannedAction::User(_) | PlannedAction::Root(_) => AurPackages::STAGE,
    }
}

pub fn drop_build(changes: &mut ChangeSet, package: &PackageName) {
    changes.remove::<AurPackages>(package);
}

/// The queued packages whose build order is not read yet. A plan holds
/// back until they are read or taken out of the queue.
pub fn waiting_orders(changes: &ChangeSet) -> Vec<PackageName> {
    queued_builds(changes, |wish| matches!(wish, AurWish::Waiting))
}

/// The queued packages whose wish `keep` takes.
pub fn queued_builds(changes: &ChangeSet, keep: impl Fn(&AurWish) -> bool) -> Vec<PackageName> {
    changes
        .queued_iter::<AurPackages>()
        .filter(|(_, wish)| keep(wish))
        .map(|(item, _)| item.clone())
        .collect()
}

/// The changes the split builds of `changes` carry out beside their own, by
/// domain and key. None while a build waits for its order.
pub fn carried_by_builds(changes: &ChangeSet) -> BTreeSet<(&'static str, &str)> {
    if !waiting_orders(changes).is_empty() {
        return BTreeSet::new();
    }

    changes
        .queued_iter::<AurPackages>()
        .filter_map(|(_, wish)| wish.built())
        .flat_map(|built| &built.room)
        .flat_map(Room::changes)
        .collect()
}

/// The split path. One `Waiting` wish holds all of it back, so a queue never
/// builds half. Built wishes of two runs plan nothing, as the run folder is
/// one per apply.
fn split(changes: &[(&PackageName, &AurWish)]) -> Vec<Staged> {
    let mut names = Vec::new();
    let mut orders = Vec::new();
    let mut installed = BTreeSet::new();
    let mut rooms = Vec::new();
    let mut run: Option<&BuildRun> = None;

    for (item, wish) in changes {
        match wish {
            AurWish::Paru => {}
            AurWish::Waiting => return Vec::new(),
            AurWish::Built(built) => {
                if run.is_some_and(|known| *known != built.run) {
                    return Vec::new();
                }

                run = Some(&built.run);
                names.push((*item).clone());
                orders.push(built.order.clone());
                installed.extend(built.installed.iter().cloned());
                rooms.extend(built.room.iter().cloned());
            }
        }
    }

    let Some(run) = run else {
        return Vec::new();
    };

    match build::plan(&names, &orders, run, &installed) {
        Ok(actions) => with_rooms(actions, &rooms)
            .into_iter()
            .map(|action| Staged::at(stage_of(&action), action))
            .collect(),
        Err(missing) => {
            tracing::error!(
                paru = ?missing.paru,
                unordered = ?missing.unordered,
                "planned no AUR build: {missing}"
            );
            Vec::new()
        }
    }
}
