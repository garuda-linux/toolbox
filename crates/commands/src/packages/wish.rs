use toolbox_aur::AurSource;
use toolbox_cli::args::{PackageArgs, PackageInstall};
use toolbox_core::ChangeSet;
use toolbox_core::features::packages::queue::{Refusal, toggle};
use toolbox_plan::{PackageName, Plan, Toggle};
use toolbox_state::Snapshot;
use toolbox_state::parts::{InstalledPackages, SyncPackages};

use super::{aur, kept_package};
use crate::change::{Refused, fresh};
use crate::out::{OutputSettings, warn};

/// An install of the repository packages, or the AUR builds with
/// `--aur`, as the page queues them.
///
/// # Errors
///
/// As [`change_onto`] and [`aur::install_onto`].
pub fn install(
    args: &PackageInstall,
    aur: &dyn AurSource,
    snapshot: &Snapshot,
) -> Result<Plan, Refused> {
    fresh(|changes| install_onto(args, aur, snapshot, changes))
}

/// The wishes of [`install`] added to a queue, for `queue add`.
///
/// # Errors
///
/// As [`install`].
pub fn install_onto(
    args: &PackageInstall,
    aur: &dyn AurSource,
    snapshot: &Snapshot,
    changes: &mut ChangeSet,
) -> Result<(), Refused> {
    if args.aur {
        return aur::install_onto(&args.packages, aur, snapshot, changes);
    }

    wishes_onto(&args.packages, Toggle::On, snapshot, changes)
}

/// An install or a removal of packages, as the page queues them.
///
/// # Errors
///
/// [`Refused`] for a package no repository offers, one installed or
/// missing already, or a system whose packages could not be read.
pub fn change(args: &PackageArgs, want: Toggle, snapshot: &Snapshot) -> Result<Plan, Refused> {
    fresh(|changes| change_onto(args, want, snapshot, changes))
}

/// The wish of [`change`] added to a queue, for `queue add`.
///
/// # Errors
///
/// As [`change`].
pub fn change_onto(
    args: &PackageArgs,
    want: Toggle,
    snapshot: &Snapshot,
    changes: &mut ChangeSet,
) -> Result<(), Refused> {
    wishes_onto(&args.packages, want, snapshot, changes)
}

/// A warning for each of `packages` that [`left_out_of`] names.
pub fn warn_left_out(
    planned: &Result<Plan, Refused>,
    packages: &[PackageName],
    want: Toggle,
    snapshot: &Snapshot,
    settings: OutputSettings,
) {
    for note in left_out_of(planned, packages, want, snapshot) {
        warn(settings, &note);
    }
}

/// [`left_out`] of a change that `planned`. A refusal says what is wrong,
/// so it names none.
pub fn left_out_of(
    planned: &Result<Plan, Refused>,
    packages: &[PackageName],
    want: Toggle,
    snapshot: &Snapshot,
) -> Vec<String> {
    if planned.is_err() {
        return Vec::new();
    }

    left_out(packages, want, snapshot)
}

/// A note for each of `packages` that is as `want` asks already, while
/// others still change.
pub fn left_out(packages: &[PackageName], want: Toggle, snapshot: &Snapshot) -> Vec<String> {
    let (settled, open): (Vec<_>, Vec<_>) = packages
        .iter()
        .partition(|package| settled(package, want, snapshot));

    if open.is_empty() {
        return Vec::new();
    }

    settled
        .into_iter()
        .map(|package| format!("`{package}` is {}, it is left out", state(want)))
        .collect()
}

/// Nothing to do only when every package is as `want` asks already.
fn wishes_onto(
    packages: &[PackageName],
    want: Toggle,
    snapshot: &Snapshot,
    changes: &mut ChangeSet,
) -> Result<(), Refused> {
    let open: Vec<&PackageName> = packages
        .iter()
        .filter(|package| !settled(package, want, snapshot))
        .collect();

    match packages.first() {
        Some(first) if open.is_empty() => Err(Refused::NothingToDo(format!(
            "Nothing to do: `{first}` is {}.",
            state(want)
        ))),
        _ => open
            .into_iter()
            .try_for_each(|package| wish_onto(package, want, snapshot, changes)),
    }
}

fn settled(package: &PackageName, want: Toggle, snapshot: &Snapshot) -> bool {
    let installed = snapshot
        .part::<InstalledPackages>()
        .is_some_and(|installed| installed.0.contains(package));

    installed == want.is_on()
}

const fn state(want: Toggle) -> &'static str {
    match want {
        Toggle::On => "installed",
        Toggle::Off => "not installed",
    }
}

fn wish_onto(
    package: &PackageName,
    want: Toggle,
    snapshot: &Snapshot,
    changes: &mut ChangeSet,
) -> Result<(), Refused> {
    toggle(package, want, snapshot, changes).map_err(|refused| match refused.refusal {
        Refusal::Unread => Refused::databases_unread(),
        Refusal::NotOffered => Refused::Unknown(format!(
            "`{package}` is in no configured repository, see `packages search`"
        ))
        .hinted(
            package.as_str(),
            snapshot
                .part::<SyncPackages>()
                .iter()
                .flat_map(|offered| offered.0.iter().map(PackageName::as_str)),
        ),
        kept @ (Refusal::RunningKernel
        | Refusal::RunningUnknown
        | Refusal::LastKernel
        | Refusal::Protected(_)
        | Refusal::TakesAlong(_)
        | Refusal::Conflicts) => {
            kept_package(package.as_str(), kept, Some(refused.subject.as_str()))
        }
    })
}
