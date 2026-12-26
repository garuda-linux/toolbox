//! The domains the core ships. A feature adds its own next to these.

mod accounts;
mod aur;
mod boot;
mod dkms;
mod garuda_update;
mod groups;
mod hblock;
mod locales;
mod masks;
mod merges;
mod modules;
mod network;
mod packages;
mod shells;
mod units;
mod user_configs;
mod users;

pub(crate) mod sealed {
    /// What only the `domains!` list implements. The planner, the saved file and
    /// the registry trust what a domain gives.
    #[diagnostic::on_unimplemented(
        message = "the domain `{Self}` is not listed",
        note = "add it to `domains!` in `crates/core/src/domains.rs`"
    )]
    pub trait Sealed {
        const LISTED: Listed;
    }

    #[derive(Clone, Copy, Debug)]
    pub struct Listed(pub(super) ());

    #[cfg(test)]
    impl Listed {
        /// For a domain of a test, which no saved file names.
        pub const fn for_a_test() -> Self {
            Self(())
        }
    }
}

use std::borrow::Cow;
use std::collections::BTreeSet;

pub use aur::{AurPackages, AurWish, BuildOrder, drop_build, waiting_orders};
pub(crate) use aur::{carried_by_builds, queued_builds};
pub use boot::{
    GrubDefaults, KernelKey, KernelSetting, LoaderSettingsDomain, PlymouthThemes,
    SdBootKernelDomain,
};
pub use dkms::DkmsBuilds;
pub use garuda_update::GarudaUpdateFlags;
pub use groups::{Groups, Membership};
pub use hblock::Hblock;
pub use locales::{Locales, SystemLocales};
pub use masks::{SystemUnitMasks, UserUnitMasks};
pub use merges::ConfigMerges;
pub use modules::ModuleBlacklist;
pub use network::{Dns, WifiBackends};
pub use packages::Packages;
pub use shells::LoginShells;
use toolbox_plan::{PackageName, PlannedAction, RootAction, TargetList, Toggle};
pub use units::{SystemUnits, UserUnits};
pub use user_configs::{UserConfigWish, UserConfigs};
pub use users::{AccountLocks, FullNames, HomeFolders, NewGroups, RemovedGroups, RemovedUsers};

use crate::domain::{Domain, Stage, Staged};

#[cfg(test)]
mod tests;

/// Registers every domain. One that is not listed does not compile, nor do two
/// with one id, which would send the saved changes of one back as the
/// other's, or with one stage.
macro_rules! domains {
    ($($domain:ty),+ $(,)?) => {
        const LISTED: &[(&str, Stage)] = &[$((<$domain>::ID, <$domain>::STAGE)),+];

        $(impl sealed::Sealed for $domain {
            const LISTED: sealed::Listed = sealed::Listed(());
        })+

        $(const _: () = assert!(
            is_alone((<$domain>::ID, <$domain>::STAGE), LISTED),
            concat!(
                "the domain `",
                stringify!($domain),
                "` shares its id or its stage with another one"
            )
        );)+

        /// Every domain the app knows, for restoring saved changes.
        pub fn all() -> crate::Domains {
            crate::Domains::default()$(.with::<$domain>())+
        }

        /// The codes of every domain, in the order of the list.
        #[cfg(test)]
        fn codes() -> Vec<crate::SummaryCode> {
            [$(<$domain>::CODES),+].concat()
        }
    };
}

domains![
    Packages,
    AurPackages,
    Groups,
    SystemUnits,
    UserUnits,
    SystemUnitMasks,
    UserUnitMasks,
    LoginShells,
    Dns,
    Hblock,
    WifiBackends,
    GarudaUpdateFlags,
    UserConfigs,
    DkmsBuilds,
    Locales,
    SystemLocales,
    NewGroups,
    AccountLocks,
    FullNames,
    HomeFolders,
    RemovedUsers,
    RemovedGroups,
    ModuleBlacklist,
    ConfigMerges,
    GrubDefaults,
    LoaderSettingsDomain,
    SdBootKernelDomain,
    PlymouthThemes,
    crate::features::maintenance::Operations,
];

/// Whether `domains` holds the id and the stage of `domain` only once.
const fn is_alone(domain: (&str, Stage), domains: &[(&str, Stage)]) -> bool {
    let mut rest = domains;
    let mut found = 0_usize;

    while let [(id, stage), tail @ ..] = rest {
        if same(id, domain.0) || stage.rank() == domain.1.rank() {
            found += 1;
        }

        rest = tail;
    }

    found == 1
}

const fn same(left: &str, right: &str) -> bool {
    let mut texts = (left.as_bytes(), right.as_bytes());

    while let ([first, left_rest @ ..], [second, right_rest @ ..]) = texts {
        if *first != *second {
            return false;
        }

        texts = (left_rest, right_rest);
    }

    texts.0.is_empty() && texts.1.is_empty()
}

/// `pacman -S --needed` of one package.
pub(crate) fn install(package: &PackageName) -> RootAction {
    RootAction::InstallPackages {
        packages: TargetList::one(package.clone()),
    }
}

/// One root action per change, each at `stage`.
fn each<I, W>(
    stage: Stage,
    changes: &[(&I, &W)],
    action: impl Fn(&I, &W) -> RootAction,
) -> Vec<Staged> {
    changes
        .iter()
        .map(|(item, wish)| Staged::at(stage, PlannedAction::Root(action(item, wish))))
        .collect()
}

/// One action for all of `items` at `stage`, none for no items.
fn batch<T>(
    stage: Stage,
    items: Vec<T>,
    action: impl FnOnce(TargetList<T>) -> PlannedAction,
) -> Option<Staged>
where
    T: Ord,
{
    TargetList::new(items)
        .ok()
        .map(|targets| Staged::at(stage, action(targets)))
}

/// Items to switch on and items to switch off, for toggle domains.
fn split<T>(changes: &[(&T, &Toggle)]) -> (Vec<T>, Vec<T>)
where
    T: Clone,
{
    let (on, off): (Vec<_>, Vec<_>) = changes.iter().partition(|(_, wish)| wish.is_on());
    let items = |part: Vec<&(&T, &Toggle)>| -> Vec<T> {
        part.into_iter().map(|(item, _)| (*item).clone()).collect()
    };

    (items(on), items(off))
}

/// Whether `item` is as `wish` asks, for a toggle domain whose state is the
/// set of what is `on`.
fn toggled<T>(item: &T, wish: Toggle, on: &BTreeSet<T>) -> bool
where
    T: Ord,
{
    on.contains(item) == wish.is_on()
}

/// The batches of a toggle domain: what goes off, then what comes on,
/// each as one action at its own stage.
fn on_off<T, Off, On>(
    changes: &[(&T, &Toggle)],
    (off_stage, off): (Stage, Off),
    (on_stage, on): (Stage, On),
) -> Vec<Staged>
where
    T: Clone + Ord,
    Off: FnOnce(TargetList<T>) -> PlannedAction,
    On: FnOnce(TargetList<T>) -> PlannedAction,
{
    let (switched_on, switched_off) = split(changes);

    staged([
        batch(off_stage, switched_off, off),
        batch(on_stage, switched_on, on),
    ])
}

/// The key of a domain whose items name themselves, such as packages.
pub(crate) fn named_key<T>(item: &T) -> Cow<'_, str>
where
    T: AsRef<str>,
{
    Cow::Borrowed(item.as_ref())
}

/// The key of a domain with one item, its id.
pub(crate) const fn single_key<D>() -> Cow<'static, str>
where
    D: Domain,
{
    Cow::Borrowed(D::ID)
}

/// The batches a toggle domain planned, in the order its `plan` lists
/// them, without the empty ones.
fn staged(parts: impl IntoIterator<Item = Option<Staged>>) -> Vec<Staged> {
    parts.into_iter().flatten().collect()
}
