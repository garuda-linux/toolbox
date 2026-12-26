//! A queueable change's wishes onto the queue: the system read the way
//! the command that runs it now reads it, then that command's own rules.

mod reads;
#[cfg(test)]
mod tests;

use toolbox_aur::AurSource;
use toolbox_cli::args::{DkmsBuild, KernelArgs, PackageArgs, PackageInstall, UnitArgs, UnitChange};
use toolbox_core::ChangeSet;
use toolbox_core::features::kernels::kernels_of;
use toolbox_core::features::maintenance;
use toolbox_core::features::maintenance::page::upgrader;
use toolbox_plan::{PackageName, Toggle, UnitScope};
use toolbox_services::catalogs::Catalogs;
use toolbox_services::dkms::dkms_answer;
use toolbox_state::Snapshot;
use toolbox_state::boot::BootLoader;

pub use self::reads::{LiveReads, SystemReads};
use super::add::Queueable;
use crate::act::{toggle_pages, unit_lookup};
use crate::change::{self, KernelChange, Refused, Switches};
use crate::notes::Notes;
use crate::packages::InstallReads;
use crate::{accounts, boot, locales, network, packages};

/// What a change may read besides the snapshot: the catalogs, the
/// running system and the AUR's copy.
pub struct Sources<'a> {
    pub catalogs: &'a Catalogs,
    pub system: &'a dyn SystemReads,
    pub aur: &'a dyn AurSource,
}

/// # Errors
///
/// [`Refused`] as the command that runs the change now refuses it.
pub fn build(
    change: &Queueable<'_>,
    sources: &Sources<'_>,
    snapshot: &Snapshot,
    changes: &mut ChangeSet,
) -> Result<(), Refused> {
    let Sources {
        catalogs,
        system,
        aur,
    } = *sources;

    match *change {
        Queueable::Toggle(args, want) => {
            let id = args.id.as_str();
            let switches = Switches {
                catalogs: &toggle_pages(catalogs),
                desktops: &system.desktops(),
            };

            change::toggle_onto(switches, id, want, snapshot, changes)
        }
        Queueable::App(args, want) => {
            let id = args.id.as_str();
            change::app_onto(&catalogs.apps.apps, id, want, snapshot, changes)
        }
        Queueable::Unit(unit_change, args) => unit(args, (unit_change, system), snapshot, changes),
        Queueable::Kernel(args, kernel_change) => kernel(args, kernel_change, snapshot, changes),
        Queueable::DefaultKernel(args) if BootLoader::is_sdboot(snapshot) => {
            boot::sdboot::default_kernel_onto(&args.kernel, system.boot_menu(), snapshot, changes)
        }
        Queueable::DefaultKernel(args) => {
            boot::default_kernel_onto(&args.kernel, system.grub_menu(), snapshot, changes)
        }
        Queueable::Package(args, want) => package(args, (want, system), snapshot, changes),
        Queueable::Install(args) => install(args, (system, aur), snapshot, changes),
        Queueable::Task(operation) => {
            let upgrader = upgrader(snapshot, system.garuda_update());
            maintenance::queue(operation.task(upgrader), Toggle::On, changes, snapshot);
            Ok(())
        }
        Queueable::Dkms(args) => dkms(args, system, snapshot, changes),
        Queueable::Locale(args, want) => locales::switch_onto(args, want, snapshot, changes),
        Queueable::SystemLocale(args) => locales::system_locale_onto(args, snapshot, changes),
        Queueable::Pack(args, want) => locales::pack_onto(args, want, snapshot, changes),
        Queueable::EditUser(args) => accounts::edit_onto(args, snapshot, changes),
        Queueable::Lock(args, locked) => {
            let joined =
                accounts::with_lock_flags(args, locked, snapshot, changes, || system.locks())?;

            accounts::lock_onto(args, locked, &joined, changes)
        }
        Queueable::RemoveUser(args) => accounts::remove_onto(args, snapshot, changes),
        Queueable::Group(args, wanted) => accounts::group_onto(args, wanted, snapshot, changes),
        Queueable::BootSet(args) if BootLoader::is_sdboot(snapshot) => {
            boot::sdboot::set_onto(args, || system.boot_menu(), snapshot, changes)
        }
        Queueable::BootSet(args) => boot::set_onto(args, || system.grub_menu(), snapshot, changes),
        Queueable::AddParameter(args) => boot::edit_onto(boot::added(args), snapshot, changes),
        Queueable::RemoveParameter(args) => boot::edit_onto(boot::removed(args), snapshot, changes),
        Queueable::Tweak(tweak) => crate::tweaks::onto(tweak, snapshot, changes),
        Queueable::Merge(args) => {
            crate::merges::onto(args, &system.merge_pair(&args.copy), snapshot, changes)
        }
        Queueable::Driver(args, on) => network::blacklist_onto(args, on, snapshot, changes),
    }
}

fn unit(
    args: &UnitArgs,
    (change, system): (UnitChange, &dyn SystemReads),
    snapshot: &Snapshot,
    changes: &mut ChangeSet,
) -> Result<(), Refused> {
    let scope = UnitScope::from_user(args.user);
    let listed = system.units(scope);
    let (unit, lookup, known) = unit_lookup(args, &listed)?;

    change::service_onto(change, scope, unit, lookup, snapshot, changes).map_err(|refused| {
        Notes::new(snapshot, system)
            .refused(&Queueable::Unit(change, args), refused)
            .hinted(unit.as_str(), known.iter().map(String::as_str))
    })
}

fn package(
    args: &PackageArgs,
    (want, system): (Toggle, &dyn SystemReads),
    snapshot: &Snapshot,
    changes: &mut ChangeSet,
) -> Result<(), Refused> {
    if want == Toggle::Off {
        let group = |name: &PackageName| system.group_packages(name);
        packages::no_group_removed(&args.packages, &group, snapshot)?;
    }

    packages::change_onto(&args.packages, want, snapshot, changes)
}

fn install(
    args: &PackageInstall,
    (system, aur): (&dyn SystemReads, &dyn AurSource),
    snapshot: &Snapshot,
    changes: &mut ChangeSet,
) -> Result<(), Refused> {
    let group = |name: &PackageName| system.group_packages(name);
    let reads = InstallReads { aur, group: &group };

    packages::install_onto(args, reads, snapshot, changes)
}

fn kernel(
    args: &KernelArgs,
    kernel_change: KernelChange,
    snapshot: &Snapshot,
    changes: &mut ChangeSet,
) -> Result<(), Refused> {
    let Some((kernels, _)) = kernels_of(snapshot) else {
        return Err(Refused::databases_unread());
    };

    change::kernel_onto(&kernels, &args.kernel, kernel_change, snapshot, changes)
}

fn dkms(
    args: &DkmsBuild,
    system: &dyn SystemReads,
    snapshot: &Snapshot,
    changes: &mut ChangeSet,
) -> Result<(), Refused> {
    let answer = dkms_answer(system.dkms())
        .map_err(|_logged| Refused::unread("dkms could not list its modules"))?;

    boot::build_onto(args, answer.entries(), snapshot, changes)
}
