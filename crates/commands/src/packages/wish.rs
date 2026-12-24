use std::collections::BTreeSet;

use toolbox_aur::AurSource;
use toolbox_cli::args::{PackageArgs, PackageInstall};
use toolbox_core::ChangeSet;
use toolbox_core::domains::{AurPackages, Packages, drop_build};
use toolbox_core::features::Refused as CoreRefused;
use toolbox_core::features::packages::queue::{Refusal, toggle};
use toolbox_core::features::toggles::Subject;
use toolbox_plan::{PackageName, Plan, Toggle};
use toolbox_state::Snapshot;
use toolbox_state::parts::{InstalledPackages, SyncPackages, UnreadRepositories};
use toolbox_system::PacmanGroups;

use super::{aur, kept_package};
use crate::change::{Refused, fresh};
use crate::out::{OutputSettings, quoted, warn};

/// What an install asks besides the snapshot.
#[derive(Clone, Copy)]
pub struct InstallReads<'a> {
    pub aur: &'a dyn AurSource,
    pub group: GroupRead<'a>,
}

/// The packages of the repository group of a name, none when it is no group.
pub type GroupRead<'a> = &'a dyn Fn(&PackageName) -> BTreeSet<PackageName>;

/// The real [`InstallReads::group`]. The refusal it words stands without
/// it, so a pacman that fails is only logged.
pub fn group_packages(name: &PackageName) -> BTreeSet<PackageName> {
    PacmanGroups::system()
        .packages_of(name)
        .inspect_err(|error| tracing::warn!("the groups of `{name}` were not read: {error}"))
        .unwrap_or_default()
}

/// An install of the repository packages, or the AUR builds with
/// `--aur`, as the page queues them.
///
/// # Errors
///
/// As [`change_onto`] and [`aur::install_onto`].
pub fn install(
    args: &PackageInstall,
    reads: InstallReads<'_>,
    snapshot: &Snapshot,
) -> Result<Plan, Refused> {
    fresh(
        || "every package is installed already".to_owned(),
        |changes| install_onto(args, reads, snapshot, changes),
    )
}

/// The wishes of [`install`] added to a queue, for `queue add`.
///
/// # Errors
///
/// As [`install`].
pub fn install_onto(
    args: &PackageInstall,
    reads: InstallReads<'_>,
    snapshot: &Snapshot,
    changes: &mut ChangeSet,
) -> Result<(), Refused> {
    if args.aur {
        return aur::install_onto(&args.packages, reads.aur, snapshot, changes);
    }

    change_onto(&args.packages, Toggle::On, snapshot, changes).map_err(|refused| {
        let group = matches!(refused, Refused::Unknown(_))
            .then(|| named_group(&args.packages, reads, snapshot))
            .flatten();

        group.unwrap_or(refused)
    })
}

/// The refusal of the first of `packages` no repository offers, when it is
/// the name of a group. A group is not queued as its packages, since the
/// user picks which of them to install.
fn named_group(
    packages: &[PackageName],
    reads: InstallReads<'_>,
    snapshot: &Snapshot,
) -> Option<Refused> {
    let offered = snapshot.part::<SyncPackages>()?;
    let unknown = packages
        .iter()
        .find(|package| !offered.0.contains(*package) && !settled(package, Toggle::On, snapshot))?;

    let members = (reads.group)(unknown);
    (!members.is_empty()).then(|| {
        Refused::Unknown(format!(
            "`{unknown}` is a group, name the packages you want of it: {}",
            quoted(&members)
        ))
    })
}

/// `packages show` of a group, which describes one package at a time.
pub fn group_shown(group: &PackageName, members: &BTreeSet<PackageName>) -> Refused {
    Refused::Unknown(format!(
        "`{group}` is a group, name the package of it to show: {}",
        quoted(members)
    ))
}

/// A removal takes no group for its packages either.
///
/// # Errors
///
/// [`Refused::Unknown`] for the first of `packages` that is a group with
/// installed packages. One without any has nothing to remove.
pub fn no_group_removed(
    packages: &[PackageName],
    group: GroupRead<'_>,
    snapshot: &Snapshot,
) -> Result<(), Refused> {
    let offered = snapshot.part::<SyncPackages>();
    let is_package = |package: &PackageName| {
        offered.is_some_and(|offered| offered.0.contains(package))
            || !settled(package, Toggle::Off, snapshot)
    };

    for package in packages.iter().filter(|package| !is_package(package)) {
        let mut installed = group(package);
        installed.retain(|member| !settled(member, Toggle::Off, snapshot));
        if !installed.is_empty() {
            return Err(Refused::Unknown(format!(
                "`{package}` is a group, name the packages of it to remove: {}",
                quoted(&installed)
            )));
        }
    }

    Ok(())
}

/// An install or a removal of packages, as the page queues them.
///
/// # Errors
///
/// [`Refused`] for a package no repository offers, one installed or
/// missing already, or a system whose packages could not be read.
pub fn change(args: &PackageArgs, want: Toggle, snapshot: &Snapshot) -> Result<Plan, Refused> {
    fresh(
        || format!("every package is {}", state(want)),
        |changes| change_onto(&args.packages, want, snapshot, changes),
    )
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

    left_out(packages, want, snapshot, &ChangeSet::default())
}

/// A note for each of `packages` that is as `want` asks already, while
/// others still change the system or `queued`, the queue before them.
pub fn left_out(
    packages: &[PackageName],
    want: Toggle,
    snapshot: &Snapshot,
    queued: &ChangeSet,
) -> Vec<String> {
    let (open, settled): (Vec<_>, Vec<_>) = packages
        .iter()
        .partition(|package| changes_anything(package, want, snapshot, queued));

    if open.is_empty() {
        return Vec::new();
    }

    settled
        .into_iter()
        .map(|package| format!("`{package}` is {}, it is left out", state(want)))
        .collect()
}

/// The wishes of [`change`] added to a queue, for `queue add`. Nothing to do
/// only when every package is as `want` asks already and nothing queued
/// would change that.
///
/// # Errors
///
/// As [`change`].
pub fn change_onto(
    packages: &[PackageName],
    want: Toggle,
    snapshot: &Snapshot,
    changes: &mut ChangeSet,
) -> Result<(), Refused> {
    let open: Vec<&PackageName> = packages
        .iter()
        .filter(|package| changes_anything(package, want, snapshot, changes))
        .collect();

    match packages {
        [one] if open.is_empty() => {
            Err(Refused::nothing(format_args!("`{one}` is {}", state(want))))
        }
        [_, _, ..] if open.is_empty() => Err(Refused::nothing(match want {
            Toggle::On => "every package is installed already",
            Toggle::Off => "none of the packages is installed",
        })),
        _ => open
            .into_iter()
            .try_for_each(|package| wish_onto(package, want, snapshot, changes)),
    }
}

fn changes_anything(
    package: &PackageName,
    want: Toggle,
    snapshot: &Snapshot,
    queued: &ChangeSet,
) -> bool {
    !settled(package, want, snapshot)
        || queued
            .wish::<Packages>(package)
            .is_some_and(|wish| *wish != want)
        || !want.is_on() && queued.wish::<AurPackages>(package).is_some()
}

/// No package counts as settled while the installed ones are unread.
fn settled(package: &PackageName, want: Toggle, snapshot: &Snapshot) -> bool {
    snapshot
        .part::<InstalledPackages>()
        .is_some_and(|installed| installed.0.contains(package) == want.is_on())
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
    if !want.is_on() {
        drop_build(changes, package);
    }

    toggle(package, want, snapshot, changes)
        .map_err(|refused| package_refused(package, &refused, snapshot))
}

/// Why `package` cannot be queued. A refusal of the databases or the
/// repositories reads as every command says it.
pub(super) fn package_refused(
    package: &PackageName,
    refused: &CoreRefused<Refusal, Subject>,
    snapshot: &Snapshot,
) -> Refused {
    if refused.refusal == Refusal::Unread {
        return Refused::databases_unread();
    }

    if refused.refusal == Refusal::NotOffered {
        return not_offered(package, snapshot);
    }

    let along = Some(refused.subject.as_str());
    kept_package(package.as_str(), refused.refusal, along)
}

/// The refusal of an install of `package`, which no repository offers.
pub fn not_offered(package: &PackageName, snapshot: &Snapshot) -> Refused {
    Refused::Unknown(format!(
        "`{package}` is in {}, see `packages search`",
        if every_repository_read(snapshot) {
            "no configured repository"
        } else {
            "none of the repositories that could be read"
        }
    ))
    .hinted(
        package.as_str(),
        snapshot
            .part::<SyncPackages>()
            .iter()
            .flat_map(|offered| offered.0.iter().map(PackageName::as_str)),
    )
}

fn every_repository_read(snapshot: &Snapshot) -> bool {
    snapshot
        .part::<UnreadRepositories>()
        .is_none_or(|unread| unread.0.is_empty())
}
