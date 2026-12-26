mod cleanup;
mod runs;
mod sdboot;
mod secrets;
mod trust;

use runs::every_run;

use super::LoaderRefusalError;
use crate::procedure::{Command, InitramfsRoot, Invocation, Program, RootBuiltin};
use crate::{
    BootloaderId, DiskDevice, InstalledLoader, InstalledSystem, PartitionDevice, Password,
    RepairRoot, RepairWork, RootAction, RootLayout, SecretInput, VolumeDevice, boot_loader_steps,
};

const PASSPHRASE: &str = "correct horse: battery staple";
const UNDONE: &str = "  # once it was set up, even after a failure";
const FED: &str = "  # the secret arrives on its standard input";
const ROOT: &str = "/run/garuda-toolbox/boot-repair/root";
const RECHECK: &str = "check the devices of the repair again";
const REBUILD: &str = "chroot /run/garuda-toolbox/boot-repair/root /usr/bin/dracut-rebuild, or chroot /run/garuda-toolbox/boot-repair/root /usr/bin/mkinitcpio -P where dracut-rebuild is not installed";

fn open(device: &str, layout: RootLayout) -> InstalledSystem {
    InstalledSystem {
        root: RepairRoot::Open {
            device: VolumeDevice::new(device).unwrap(),
        },
        layout,
    }
}

fn locked(partition: &str, layout: RootLayout) -> InstalledSystem {
    InstalledSystem {
        root: RepairRoot::Locked {
            partition: PartitionDevice::new(partition).unwrap(),
        },
        layout,
    }
}

fn uefi(esp: &str) -> RepairWork {
    RepairWork::InstallUefi {
        esp: PartitionDevice::new(esp).unwrap(),
        id: BootloaderId::new("Garuda").unwrap(),
    }
}

fn bios(disk: &str) -> RepairWork {
    RepairWork::InstallBios {
        disk: DiskDevice::new(disk).unwrap(),
    }
}

fn regenerate() -> RepairWork {
    RepairWork::RegenerateConfig { esp: None }
}

fn repair(system: InstalledSystem, work: RepairWork) -> RootAction {
    let passphrase = system
        .is_locked()
        .then(|| Password::new(PASSPHRASE.to_owned()).unwrap());

    RootAction::RepairBoot {
        system,
        work,
        passphrase,
    }
}

#[test]
fn a_uefi_reinstall_on_btrfs_mounts_installs_and_unmounts_in_reverse() {
    let action = repair(
        open("/dev/nvme0n1p2", RootLayout::Subvolume),
        uefi("/dev/nvme0n1p1"),
    );

    assert_eq!(
        lines(&as_run(&action, InstalledLoader::Grub).unwrap()),
        [
            format!("mkdir -p {ROOT}  # for root alone, nothing may be mounted there"),
            format!("mount -o nodev,nosuid,subvol=@ /dev/nvme0n1p2 {ROOT}"),
            format!(
                "check that {ROOT} holds an installed system with a kernel, grub-install, grub-mkconfig and the folder /boot/efi, or on systemd-boot bootctl, kernel-install and its EFI system partition in /etc/fstab"
            ),
            format!("mount --bind /dev {ROOT}/dev"),
            format!("mount --bind /proc {ROOT}/proc"),
            format!("mount --bind /sys {ROOT}/sys"),
            format!("mount --bind /run {ROOT}/run"),
            format!("mount -t efivarfs efivarfs {ROOT}/sys/firmware/efi/efivars"),
            format!("mount -o nodev,nosuid /dev/nvme0n1p1 {ROOT}/boot/efi"),
            RECHECK.to_owned(),
            format!(
                "chroot {ROOT} /usr/bin/grub-install --target=x86_64-efi --efi-directory=/boot/efi --bootloader-id=Garuda --recheck"
            ),
            REBUILD.to_owned(),
            format!("chroot {ROOT} /usr/bin/grub-mkconfig -o /boot/grub/grub.cfg"),
            format!("umount -R --no-canonicalize {ROOT}/run{UNDONE}"),
            format!("umount -R --no-canonicalize {ROOT}/sys{UNDONE}"),
            format!("umount -R --no-canonicalize {ROOT}/proc{UNDONE}"),
            format!("umount -R --no-canonicalize {ROOT}/dev{UNDONE}"),
            format!("umount -R --no-canonicalize {ROOT}{UNDONE}"),
        ]
    );
}

#[test]
fn a_bios_reinstall_writes_to_the_whole_disk_and_mounts_no_efi_parts() {
    let action = repair(open("/dev/sda2", RootLayout::Plain), bios("/dev/sda"));

    assert_eq!(
        lines(&as_run(&action, InstalledLoader::Grub).unwrap()),
        [
            format!("mkdir -p {ROOT}  # for root alone, nothing may be mounted there"),
            format!("mount -o nodev,nosuid /dev/sda2 {ROOT}"),
            format!(
                "check that {ROOT} holds an installed system with a kernel, grub-install and grub-mkconfig"
            ),
            format!("mount --bind /dev {ROOT}/dev"),
            format!("mount --bind /proc {ROOT}/proc"),
            format!("mount --bind /sys {ROOT}/sys"),
            format!("mount --bind /run {ROOT}/run"),
            RECHECK.to_owned(),
            format!("chroot {ROOT} /usr/bin/grub-install --target=i386-pc --recheck /dev/sda"),
            REBUILD.to_owned(),
            format!("chroot {ROOT} /usr/bin/grub-mkconfig -o /boot/grub/grub.cfg"),
            format!("umount -R --no-canonicalize {ROOT}/run{UNDONE}"),
            format!("umount -R --no-canonicalize {ROOT}/sys{UNDONE}"),
            format!("umount -R --no-canonicalize {ROOT}/proc{UNDONE}"),
            format!("umount -R --no-canonicalize {ROOT}/dev{UNDONE}"),
            format!("umount -R --no-canonicalize {ROOT}{UNDONE}"),
        ]
    );
}

#[test]
fn regenerating_the_menu_of_a_locked_system_unlocks_and_closes_it() {
    let action = repair(locked("/dev/sda2", RootLayout::Subvolume), regenerate());

    assert_eq!(
        lines(&as_run(&action, InstalledLoader::Grub).unwrap()),
        [
            format!("mkdir -p {ROOT}  # for root alone, nothing may be mounted there"),
            format!(
                "cryptsetup open --type luks --key-file - /dev/sda2 garuda-toolbox-repair{FED}"
            ),
            format!("mount -o nodev,nosuid,subvol=@ /dev/mapper/garuda-toolbox-repair {ROOT}"),
            format!(
                "check that {ROOT} holds an installed system with a kernel, grub-mkconfig, or on systemd-boot kernel-install"
            ),
            format!("mount --bind /dev {ROOT}/dev"),
            format!("mount --bind /proc {ROOT}/proc"),
            format!("mount --bind /sys {ROOT}/sys"),
            format!("mount --bind /run {ROOT}/run"),
            REBUILD.to_owned(),
            format!("chroot {ROOT} /usr/bin/grub-mkconfig -o /boot/grub/grub.cfg"),
            format!("umount -R --no-canonicalize {ROOT}/run{UNDONE}"),
            format!("umount -R --no-canonicalize {ROOT}/sys{UNDONE}"),
            format!("umount -R --no-canonicalize {ROOT}/proc{UNDONE}"),
            format!("umount -R --no-canonicalize {ROOT}/dev{UNDONE}"),
            format!("umount -R --no-canonicalize {ROOT}{UNDONE}"),
            format!("cryptsetup close garuda-toolbox-repair{UNDONE}"),
        ]
    );
}

fn every_repair() -> Vec<RootAction> {
    let mut all = Vec::new();

    for layout in [RootLayout::Plain, RootLayout::Subvolume] {
        for system in [
            open("/dev/sda2", layout),
            open("/dev/mapper/vg0-root", layout),
            locked("/dev/nvme0n1p3", layout),
        ] {
            for work in [regenerate(), uefi("/dev/sda1"), bios("/dev/sda")] {
                all.push(repair(system.clone(), work));
            }
        }
    }

    all
}

/// The last argument of every command of `program` that `pick` takes
/// out of an invocation: the mount points, in order.
fn places(
    procedure: &[Invocation],
    program: Program,
    pick: fn(&Invocation) -> Option<&Command>,
) -> Vec<String> {
    procedure
        .iter()
        .filter_map(pick)
        .filter(|command| command.program() == program)
        .filter_map(|command| command.arguments().last().cloned())
        .collect()
}

fn run_command(invocation: &Invocation) -> Option<&Command> {
    if let Invocation::Run(command) = invocation {
        Some(command)
    } else {
        None
    }
}

fn always_command(invocation: &Invocation) -> Option<&Command> {
    match invocation {
        Invocation::Always(command)
        | Invocation::Cleanup {
            command,
            leftover: _,
            undoes: _,
        } => Some(command),
        Invocation::Run(_)
        | Invocation::RunRegardless(_)
        | Invocation::RunAccepting {
            command: _,
            accepted: _,
        }
        | Invocation::RunUnlessPrinted {
            command: _,
            failure: _,
        }
        | Invocation::RunWithTargetsFrom { query: _, run: _ }
        | Invocation::RunWithUnmetFrom { test: _, run: _ }
        | Invocation::RunWithOrphansFrom { query: _, run: _ }
        | Invocation::RunUnlessItRemovesProtected { preview: _, run: _ }
        | Invocation::DownloadBeforeRemoval { preview: _, run: _ }
        | Invocation::Builtin(_)
        | Invocation::WatchStart(_)
        | Invocation::Feed {
            command: _,
            input: _,
        } => None,
    }
}

fn fed(invocation: &Invocation) -> Option<&SecretInput> {
    if let Invocation::Feed { command: _, input } = invocation {
        input.as_ref()
    } else {
        None
    }
}

/// The root and the binds are undone in reverse order. The boot loader's
/// own mounts lie below them, so their `umount -R` takes those along.
#[test]
fn every_mount_is_undone_by_an_always_step() {
    for (action, steps) in every_run() {
        let unmounted = places(&steps, Program::Umount, always_command);
        let mut own = places(&action.procedure(), Program::Mount, run_command);

        own.reverse();
        assert_eq!(unmounted, own, "{action:?}");
        assert_eq!(unmounted.last().map(String::as_str), Some(ROOT));

        for point in places(&steps, Program::Mount, run_command) {
            assert!(
                unmounted
                    .iter()
                    .any(|undone| point == *undone || point.starts_with(&format!("{undone}/"))),
                "{point} in {action:?}"
            );
        }
    }
}

/// would be skipped after a failure, and the cleanup must be the end.
#[test]
fn nothing_but_cleanup_follows_the_first_always_step() {
    for action in every_repair() {
        let procedure = action.procedure();
        let first = procedure
            .iter()
            .position(|invocation| always_command(invocation).is_some())
            .unwrap();

        assert!(
            procedure
                .iter()
                .skip(first)
                .all(|invocation| always_command(invocation).is_some()),
            "{action:?}"
        );
    }
}

/// `mount`, `umount`, `cryptsetup` and `chroot` are the only programs,
/// and inside the chroot only the boot loaders' installers and GRUB's
/// menu builder. No `dd`, no shell.
#[test]
fn only_the_listed_programs_run() {
    for (_, steps) in every_run() {
        for invocation in steps {
            let command = match &invocation {
                Invocation::Run(command)
                | Invocation::RunRegardless(command)
                | Invocation::RunAccepting {
                    command,
                    accepted: _,
                }
                | Invocation::RunUnlessPrinted {
                    command,
                    failure: _,
                }
                | Invocation::Always(command)
                | Invocation::WatchStart(command)
                | Invocation::Cleanup {
                    command,
                    leftover: _,
                    undoes: _,
                }
                | Invocation::Feed { command, input: _ } => command,
                Invocation::Builtin(_) => continue,
                Invocation::RunWithTargetsFrom { query: _, run: _ }
                | Invocation::RunWithUnmetFrom { test: _, run: _ }
                | Invocation::RunWithOrphansFrom { query: _, run: _ }
                | Invocation::RunUnlessItRemovesProtected { preview: _, run: _ }
                | Invocation::DownloadBeforeRemoval { preview: _, run: _ } => {
                    panic!("a repair queries nothing")
                }
            };

            let program = command.program();
            let inside = command.arguments().get(1).map(String::as_str);
            let allowed = matches!(
                program,
                Program::Mount | Program::Umount | Program::Cryptsetup
            ) || (program == Program::Chroot
                && matches!(
                    inside,
                    Some("/usr/bin/grub-install" | "/usr/bin/grub-mkconfig" | "/usr/bin/bootctl")
                ));

            assert!(allowed, "{invocation}");
        }
    }
}

#[test]
fn every_repair_builds_the_initramfs_right_before_the_menu() {
    for action in every_repair() {
        let procedure = as_run(&action, InstalledLoader::Grub).unwrap();
        let menu = procedure
            .iter()
            .position(|invocation| {
                run_command(invocation).is_some_and(|command| {
                    command.arguments().get(1).map(String::as_str) == Some("/usr/bin/grub-mkconfig")
                })
            })
            .unwrap();

        assert_eq!(
            procedure.get(menu.wrapping_sub(1)),
            Some(&Invocation::Builtin(RootBuiltin::RebuildInitramfs {
                root: InitramfsRoot::Repair
            })),
            "{action:?}"
        );
    }
}

/// What the helper runs once it has seen `loader`: the
/// [`RootBuiltin::RepairBootLoader`] step replaced by its steps.
fn as_run(
    action: &RootAction,
    loader: InstalledLoader,
) -> Result<Vec<Invocation>, LoaderRefusalError> {
    let RootAction::RepairBoot {
        system,
        work,
        passphrase: _,
    } = action
    else {
        panic!("no repair: {action:?}");
    };

    let mut steps = Vec::new();

    for invocation in action.procedure() {
        if matches!(
            invocation,
            Invocation::Builtin(RootBuiltin::RepairBootLoader { system: _, work: _ })
        ) {
            steps.extend(boot_loader_steps(system, work, loader)?);
        } else {
            steps.push(invocation);
        }
    }

    Ok(steps)
}

fn lines(steps: &[Invocation]) -> Vec<String> {
    steps.iter().map(ToString::to_string).collect()
}
