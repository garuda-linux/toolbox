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

use core::fmt::Display;
use std::borrow::Cow;

pub use accounts::{AccountLockFlags, Accounts, CurrentUser, Group, User};
pub(crate) use aur::queued_builds;
pub use aur::{AurPackages, AurWish, BuildOrder, drop_build, waiting_orders};
pub use boot::{
    BootLoader, CmdlineSource, CurrentGrub, CurrentLoader, GrubDefaults, KernelCmdline, KernelKey,
    KernelSetting, LoaderSettingsDomain, PlymouthState, PlymouthThemes, SdBootKernel,
    SdBootKernelDomain,
};
pub use dkms::DkmsBuilds;
pub use garuda_update::{GarudaUpdateConfig, GarudaUpdateFlags};
pub use groups::{Groups, Membership};
pub use hblock::{Hblock, HblockState};
pub use locales::{CurrentSystemLocale, EnabledLocales, Locales, SystemLocales};
pub use masks::{SystemUnitMasks, UserUnitMasks};
pub use merges::{ConfigMerges, MergeCopies};
pub use modules::{ModuleBlacklist, OwnBlacklist};
pub use network::{CurrentDns, CurrentWifiBackend, Dns, WifiBackends};
pub use packages::{InstalledPackages, Packages, SyncPackages};
pub use shells::{AvailableShells, CurrentShells, LoginShells};
use toolbox_plan::{PackageName, PlannedAction, RootAction, TargetList, Toggle};
use toolbox_state::SetPart;
pub use units::{EnabledUnits, EnabledUserUnits, SystemUnits, UserUnits};
pub use user_configs::{UserConfigStates, UserConfigWish, UserConfigs};
pub use users::{AccountLocks, FullNames, HomeFolders, NewGroups, RemovedGroups, RemovedUsers};

use crate::domain::{Domain, Stage, Staged};

#[cfg(test)]
mod tests;

/// Every domain the app knows, for restoring saved changes.
///
/// # Errors
///
/// When two of them share an id, a stage or a change code.
pub fn all() -> Result<crate::Domains, crate::RegistryError> {
    crate::Domains::default()
        .with::<Packages>()?
        .with::<AurPackages>()?
        .with::<Groups>()?
        .with::<SystemUnits>()?
        .with::<UserUnits>()?
        .with::<SystemUnitMasks>()?
        .with::<UserUnitMasks>()?
        .with::<LoginShells>()?
        .with::<Dns>()?
        .with::<Hblock>()?
        .with::<WifiBackends>()?
        .with::<GarudaUpdateFlags>()?
        .with::<UserConfigs>()?
        .with::<DkmsBuilds>()?
        .with::<Locales>()?
        .with::<SystemLocales>()?
        .with::<NewGroups>()?
        .with::<AccountLocks>()?
        .with::<FullNames>()?
        .with::<HomeFolders>()?
        .with::<RemovedUsers>()?
        .with::<RemovedGroups>()?
        .with::<ModuleBlacklist>()?
        .with::<ConfigMerges>()?
        .with::<GrubDefaults>()?
        .with::<LoaderSettingsDomain>()?
        .with::<SdBootKernelDomain>()?
        .with::<PlymouthThemes>()?
        .with::<crate::features::maintenance::Operations>()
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

/// Whether `state` has `item` as `wish` asks, for a toggle domain whose
/// state is the set of what is on.
fn toggled<S>(item: &S::Of, wish: Toggle, state: &S) -> bool
where
    S: SetPart,
{
    state.set().contains(item) == wish.is_on()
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
pub(crate) fn named_key<T>(item: &T) -> Cow<'static, str>
where
    T: Display,
{
    Cow::Owned(item.to_string())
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
