use std::fs;

use toolbox_plan::procedure::RootBuiltin;
use toolbox_plan::protocol::{Failure, Outcome};
use toolbox_plan::{
    BootloaderId, InstalledSystem, PartitionDevice, REPAIR_ROOT, RepairNeed, RepairRoot,
    RepairWork, RootLayout, VolumeDevice,
};

use super::{install, mounted, run};
use crate::repair::testing::Machine;
use crate::repair::{Lacking, installed_system};

#[test]
fn preparing_the_mount_is_one_step() {
    let machine = Machine::new();
    let (outcome, text) = run(machine.root(), &RootBuiltin::PrepareRepairMount);

    assert_eq!(outcome, Outcome::Succeeded);
    assert!(text.contains("is ready"), "{text}");
}

/// Edit: the captured `/` mount of the Lima VM added again at the
/// repair's folder.
#[test]
fn a_mount_left_from_an_earlier_repair_fails_its_step() {
    let mut machine = Machine::lima();

    machine.mount_as("/", "/dev/vda2", &format!("/{REPAIR_ROOT}"));

    let (outcome, text) = run(machine.root(), &RootBuiltin::PrepareRepairMount);

    assert_eq!(
        outcome,
        Outcome::Failed {
            cause: Failure::Unknown,
            cleanup_failed: Vec::new()
        }
    );
    assert!(text.contains("still mounted"), "{text}");
}

#[test]
fn requiring_a_system_names_what_it_lacks() {
    let machine = Machine::new();

    let (outcome, text) = run(
        machine.root(),
        &RootBuiltin::RequireInstalledSystem(RepairNeed::Menu),
    );

    assert_eq!(
        outcome,
        Outcome::Failed {
            cause: Failure::Unknown,
            cleanup_failed: Vec::new()
        }
    );
    assert!(text.contains("grub-mkconfig"), "{text}");

    install(machine.root());

    let (installed, _) = run(
        machine.root(),
        &RootBuiltin::RequireInstalledSystem(RepairNeed::Menu),
    );

    assert_eq!(installed, Outcome::Succeeded);
}

#[test]
fn an_efi_system_elsewhere_is_no_uefi_repair() {
    let machine = Machine::new();
    let system = mounted(machine.root());

    fs::create_dir_all(system.join("usr/bin")).unwrap();
    fs::create_dir_all(system.join("boot")).unwrap();
    fs::write(system.join("usr/bin/grub-install"), "").unwrap();
    fs::write(system.join("usr/bin/grub-mkconfig"), "").unwrap();
    fs::write(system.join("boot/vmlinuz-linux"), "").unwrap();

    let (outcome, text) = run(
        machine.root(),
        &RootBuiltin::RequireInstalledSystem(RepairNeed::InstallerWithEsp),
    );

    assert_eq!(
        outcome,
        Outcome::Failed {
            cause: Failure::Unknown,
            cleanup_failed: Vec::new()
        }
    );
    assert!(text.contains("EFI system partition"), "{text}");
}

#[test]
fn an_unreadable_system_is_no_answer() {
    let machine = Machine::new();
    let system = mounted(machine.root());

    fs::create_dir_all(system.join("usr")).unwrap();
    fs::write(system.join("usr/bin"), "").unwrap();

    let (outcome, text) = run(
        machine.root(),
        &RootBuiltin::RequireInstalledSystem(RepairNeed::Menu),
    );

    assert_eq!(
        outcome,
        Outcome::Failed {
            cause: Failure::Unknown,
            cleanup_failed: Vec::new()
        }
    );
    assert!(text.contains("cannot look into"), "{text}");
}

#[test]
fn rechecking_without_the_devices_fails() {
    let root = tempfile::tempdir().unwrap();
    let system = InstalledSystem {
        root: RepairRoot::Open {
            device: VolumeDevice::new("/dev/sda2").unwrap(),
        },
        layout: RootLayout::Plain,
    };

    let work = RepairWork::InstallUefi {
        esp: PartitionDevice::new("/dev/sda1").unwrap(),
        id: BootloaderId::new("Garuda").unwrap(),
    };

    let (rechecked, _) = run(
        root.path(),
        &RootBuiltin::RecheckRepairDevices { system, work },
    );

    assert_eq!(
        rechecked,
        Outcome::Failed {
            cause: Failure::Unknown,
            cleanup_failed: Vec::new()
        }
    );
}

#[test]
fn a_system_without_a_boot_folder_has_no_kernel() {
    let machine = Machine::new();
    let system = mounted(machine.root());

    fs::create_dir_all(system.join("usr/bin")).unwrap();
    fs::write(system.join("usr/bin/grub-mkconfig"), "").unwrap();

    assert_eq!(
        installed_system(machine.root(), RepairNeed::Menu).unwrap(),
        Some(Lacking::Kernel)
    );
}

/// The top of a btrfs mounted with `--layout plain` holds the subvolume
/// `@` instead of the system, so the message names the option that fits.
#[test]
fn a_system_in_the_subvolume_names_its_layout() {
    let machine = Machine::new();
    let system = mounted(machine.root());

    fs::create_dir_all(system.join("@/usr/bin")).unwrap();
    fs::create_dir_all(system.join("@home")).unwrap();

    let (outcome, text) = run(
        machine.root(),
        &RootBuiltin::RequireInstalledSystem(RepairNeed::Menu),
    );

    assert_eq!(
        outcome,
        Outcome::Failed {
            cause: Failure::Unknown,
            cleanup_failed: Vec::new()
        }
    );
    assert!(text.contains("--layout subvolume"), "{text}");
}
