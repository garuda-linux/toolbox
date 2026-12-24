//! Every page that removes packages asks the kernel guard first.

use toolbox_plan::{GrubState, Toggle};
use toolbox_state::boot::CurrentGrub;
use toolbox_state::parts::InstalledPackages;

use super::super::{LinuxPackages, Refusal, RunningKernel, may_remove};
use super::local;
use crate::domains::Packages;
use crate::features::boot;
use crate::features::boot::edit::{BootEditError, Edit, edit};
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
        release: toolbox_plan::KernelRelease::new("6.14.0-4-arch").unwrap(),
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
        release: toolbox_plan::KernelRelease::new("6.13.8-zen1-1-zen").unwrap(),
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
        release: toolbox_plan::KernelRelease::new("6.12.30").unwrap(),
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
