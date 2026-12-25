//! Every page that removes packages asks the kernel guard first.

use std::collections::BTreeMap;

use toolbox_plan::sdboot::{LoaderEntry, LoaderSetting, SdBootMenu};
use toolbox_plan::testing::sdboot::{GARUDA_7_3_1_1_GARUDA_EFI_HEAD, section};
use toolbox_plan::{GrubState, KernelRelease, LoaderDefault, Toggle};
use toolbox_state::boot::{BootLoader, CurrentGrub, CurrentLoader};
use toolbox_state::packages::PackageGraph;
use toolbox_state::parts::InstalledPackages;
use toolbox_state::probes::FailedProbes;

use super::super::{KernelReleases, LinuxPackages, Refusal, RunningKernel, may_remove};
use super::local;
use crate::domains::Packages;
use crate::features::boot::edit::{BootEditError, Edit, edit};
use crate::features::{Unchecked, boot};
use crate::test_support::{package, packages};
use crate::testing::features::kernels::repo;
use crate::{ChangeSet, Snapshot};

const LTS_ENTRY: &str = "gnulinux-advanced-ab12>gnulinux-linux-lts-advanced-ab12";

/// `linux` runs. `linux-lts` is installed beside it.
pub(super) fn two_kernels() -> Snapshot {
    let names = ["linux", "linux-headers", "linux-lts", "linux-lts-headers"];
    let mut snapshot = Snapshot::default();

    snapshot.insert(LinuxPackages {
        sync: names
            .iter()
            .map(|name| repo("core", name, "6.14.0-4"))
            .collect(),
        local: names.iter().map(|name| local(name, "6.14.0-4")).collect(),
    });
    snapshot.insert(InstalledPackages(packages(&names)));
    snapshot.insert(RunningKernel {
        release: KernelRelease::new("6.14.0-4-arch").unwrap(),
        package: Some(package("linux")),
    });
    snapshot
}

#[test]
fn the_running_kernel_may_not_be_removed() {
    let refused = may_remove(&package("linux"), &ChangeSet::default(), &two_kernels());

    assert_eq!(refused, Err(Refusal::Running));
}

#[test]
fn a_kernel_beside_the_running_one_may_go() {
    let allowed = may_remove(&package("linux-lts"), &ChangeSet::default(), &two_kernels());

    assert_eq!(allowed, Ok(()));
}

/// `linux-zen` runs from a package that is not installed, so the running
/// guard keeps nothing and only the last-kernel rule is left.
#[test]
fn the_last_kernel_left_may_not_be_removed() {
    let mut snapshot = two_kernels();
    let mut listed = snapshot.part::<LinuxPackages>().unwrap().clone();
    listed
        .sync
        .push(repo("extra", "linux-zen", "6.13.8.zen1-1"));
    listed
        .sync
        .push(repo("extra", "linux-zen-headers", "6.13.8.zen1-1"));
    snapshot.insert(listed);
    snapshot.insert(RunningKernel {
        release: KernelRelease::new("6.13.8-zen1-1-zen").unwrap(),
        package: Some(package("linux-zen")),
    });
    let mut changes = ChangeSet::default();
    changes.want::<Packages>(package("linux"), Toggle::Off, &snapshot);

    let refused = may_remove(&package("linux-lts"), &changes, &snapshot);

    assert_eq!(refused, Err(Refusal::LastKernel));
}

#[test]
fn without_the_running_kernel_no_kernel_may_go() {
    let mut snapshot = two_kernels();
    snapshot.insert(RunningKernel {
        // A release no installed kernel names.
        release: KernelRelease::new("6.12.30").unwrap(),
        package: None,
    });

    let refused = may_remove(&package("linux-lts"), &ChangeSet::default(), &snapshot);

    assert_eq!(refused, Err(Refusal::RunningUnknown));
}

#[test]
fn other_packages_pass() {
    let allowed = may_remove(&package("vlc"), &ChangeSet::default(), &two_kernels());

    assert_eq!(allowed, Ok(()));
}

/// Without the kernel packages nobody can tell whether `linux-lts` is a
/// kernel, so a name of that shape waits for the read.
#[test]
fn an_unread_kernel_list_keeps_kernel_names() {
    let mut snapshot = Snapshot::default();
    snapshot.insert(InstalledPackages(packages(&["linux-lts", "vlc"])));

    let changes = ChangeSet::default();

    assert_eq!(
        may_remove(&package("linux-lts"), &changes, &snapshot),
        Err(Refusal::RunningUnknown)
    );
    assert_eq!(may_remove(&package("vlc"), &changes, &snapshot), Ok(()));
}

fn on_grub() -> Snapshot {
    let mut snapshot = two_kernels();
    snapshot.insert(CurrentGrub(GrubState::read("GRUB_DEFAULT=0\n")));
    snapshot
}

fn default_entry(id: &str) -> Edit {
    Edit::Default(id.to_owned())
}

#[test]
fn a_kernel_whose_entry_waits_to_be_the_default_stays() {
    let snapshot = on_grub();
    let mut changes = ChangeSet::default();
    edit(default_entry(LTS_ENTRY), &mut changes, &snapshot).unwrap();

    assert_eq!(
        may_remove(&package("linux-lts"), &changes, &snapshot),
        Err(Refusal::DefaultQueued)
    );

    edit(
        default_entry("gnulinux-simple-ab12"),
        &mut changes,
        &snapshot,
    )
    .unwrap();
    assert_eq!(
        may_remove(&package("linux-lts"), &changes, &snapshot),
        Ok(())
    );
}

#[test]
fn a_kernel_that_leaves_is_no_default() {
    let snapshot = on_grub();
    let mut changes = ChangeSet::default();
    changes.want::<Packages>(package("linux-lts"), Toggle::Off, &snapshot);

    assert_eq!(
        edit(default_entry(LTS_ENTRY), &mut changes, &snapshot),
        Err(BootEditError::Refused(boot::Refusal::KernelLeaving))
    );
    assert_eq!(changes.len(), 1);
}

/// The entry in the file keeps its warning, see `Listing::default_removed`.
#[test]
fn the_default_the_file_names_already_keeps_no_kernel() {
    let mut snapshot = on_grub();
    let file = format!("GRUB_DEFAULT='{LTS_ENTRY}'\n");
    snapshot.insert(CurrentGrub(GrubState::read(&file)));

    assert_eq!(
        may_remove(&package("linux-lts"), &ChangeSet::default(), &snapshot),
        Ok(())
    );
}

/// `linux` runs, `linux-lts` stands beside it, each with its unified image.
fn on_sdboot() -> Snapshot {
    let release = |name: &str| KernelRelease::new(name).unwrap();
    let mut snapshot = two_kernels();
    snapshot.insert(KernelReleases(BTreeMap::from([
        (package("linux"), release("6.14.0-arch1-4")),
        (package("linux-lts"), release("6.12.30-1-lts")),
    ])));
    snapshot
}

fn loader_entry(default: &str) -> LoaderSetting {
    LoaderSetting::Default(Some(LoaderDefault::new(default).unwrap()))
}

#[test]
fn a_kernel_whose_image_waits_to_be_the_default_stays() {
    let snapshot = on_sdboot();
    let mut changes = ChangeSet::default();
    boot::set_loader(loader_entry("garuda-*-lts.efi"), &mut changes, &snapshot).unwrap();

    assert_eq!(
        may_remove(&package("linux-lts"), &changes, &snapshot),
        Err(Refusal::DefaultQueued)
    );

    let other = loader_entry("garuda-6.14.0-arch1-4.efi");
    boot::set_loader(other, &mut changes, &snapshot).unwrap();
    assert_eq!(
        may_remove(&package("linux-lts"), &changes, &snapshot),
        Ok(())
    );
}

#[test]
fn the_image_of_a_kernel_that_leaves_is_no_default() {
    let snapshot = on_sdboot();
    let mut changes = ChangeSet::default();
    changes.want::<Packages>(package("linux-lts"), Toggle::Off, &snapshot);

    for default in [
        "garuda-*-lts.efi",
        "garuda-*-lts-fallback.efi",
        "garuda-6.12.30-1-lts.conf",
    ] {
        assert_eq!(
            boot::set_loader(loader_entry(default), &mut changes, &snapshot),
            Err(boot::Refusal::KernelLeaving),
            "{default}"
        );
    }

    assert_eq!(changes.len(), 1);
}

/// Neither tells which kernel leaves with it.
#[test]
fn an_entry_whose_kernel_nobody_can_tell_may_be_the_default() {
    let mut snapshot = on_sdboot();
    let mut releases = snapshot.part::<KernelReleases>().unwrap().clone();
    releases.0.insert(
        package("linux-cachyos-lts"),
        KernelRelease::new("6.12.31-1-cachyos-lts").unwrap(),
    );

    let mut changes = ChangeSet::default();
    changes.want::<Packages>(package("linux-lts"), Toggle::Off, &snapshot);
    let windows = loader_entry("auto-windows");
    boot::set_loader(windows, &mut changes, &snapshot).unwrap();

    snapshot.insert(releases);
    let both = loader_entry("garuda-*-lts.efi");
    boot::set_loader(both, &mut changes, &snapshot).unwrap();
}

/// The image as the preset of `mkinitcpio` 42.2 for `linux-lts` proposes it,
/// `arch-linux-lts.efi`: the capture of Garuda's with this name and the
/// release of the kernel in it.
fn preset_image() -> CurrentLoader {
    let os_release = section(GARUDA_7_3_1_1_GARUDA_EFI_HEAD, ".osrel");
    let entry = LoaderEntry::uki("arch-linux-lts.efi", &os_release, Some("6.12.30-1-lts"));

    CurrentLoader::from(&SdBootMenu {
        entries: vec![entry.unwrap()],
        ..SdBootMenu::default()
    })
}

#[test]
fn an_image_whose_name_lacks_the_release_goes_with_its_kernel() {
    let mut snapshot = on_sdboot();
    snapshot.insert(preset_image());
    let lts = package("linux-lts");
    let entry = || loader_entry("arch-linux-lts.efi");

    let mut changes = ChangeSet::default();
    boot::set_loader(entry(), &mut changes, &snapshot).unwrap();
    assert_eq!(
        may_remove(&lts, &changes, &snapshot),
        Err(Refusal::DefaultQueued)
    );

    let mut leaving = ChangeSet::default();
    leaving.want::<Packages>(lts, Toggle::Off, &snapshot);
    assert_eq!(
        boot::set_loader(entry(), &mut leaving, &snapshot),
        Err(boot::Refusal::KernelLeaving)
    );
}

/// Restored where GRUB starts the system by now. The default goes for that,
/// and then nothing keeps the kernel.
#[test]
fn a_default_of_the_other_boot_loader_keeps_no_kernel() {
    let mut snapshot = on_sdboot();
    snapshot.insert(BootLoader::Grub);
    snapshot.insert(CurrentGrub(GrubState::read("")));
    snapshot.insert(PackageGraph::default());
    snapshot.insert(FailedProbes::default());

    let mut changes = ChangeSet::default();
    boot::set_loader(loader_entry("garuda-*-lts.efi"), &mut changes, &snapshot).unwrap();
    changes.want::<Packages>(package("linux-lts"), Toggle::Off, &snapshot);

    let dropped = Unchecked::all().recheck(&mut changes, &snapshot);

    let gone: Vec<_> = dropped.iter().map(|gone| gone.domain).collect();
    assert_eq!(gone, ["loader-settings"]);
    assert_eq!(
        changes.queued::<Packages>(),
        [(package("linux-lts"), Toggle::Off)]
    );
}
