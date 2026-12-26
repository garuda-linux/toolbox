//! The procedure of a boot repair from the live ISO: the installed system
//! is mounted below the helper's own folder, its boot loader's programs run
//! inside it through `chroot`, and every mount is undone again.
//!
//! The root, each bind and the unlock have an [`Invocation::Cleanup`]
//! counterpart at the end, in reverse order. Each runs once its part
//! succeeded, so a failed or cancelled repair leaves nothing mounted and
//! nothing unlocked, and undoes nothing it did not set up. The only programs
//! that write to a disk are the installed system's own boot loader
//! installer, initramfs builder and menu or image builder.
//!
//! No argument needs a `--`: every device starts with `/dev/`, every mount
//! point with `/run/`, and the boot loader name with a letter or digit.

#[cfg(test)]
mod tests;

use std::fmt;

use super::run;
use crate::procedure::{Command, InitramfsRoot, Invocation, Program, RootBuiltin, Shown, relaxed};
use crate::protocol::Leftover;
use crate::repair::{
    ESP_FOLDER, InstalledLoader, REPAIR_MAPPER, REPAIR_VOLUME, ROOT_SUBVOLUME, RepairMount,
    RepairRoot, RootLayout,
};
use crate::sdboot::EspPlace;
use crate::{GRUB_CONFIG, InstalledSystem, PartitionDevice, Password, RepairWork};

/// What the firmware of a 64 bit PC loads. Arch has no other.
const EFI_TARGET: &str = "x86_64-efi";

/// GRUB for the boot sector of a disk, on any PC.
const BIOS_TARGET: &str = "i386-pc";

/// The chosen disk may hold device nodes or setuid programs of anyone's
/// making. The binds of the live system's `/dev` keep their own options.
const UNTRUSTED: &str = "nodev,nosuid";

/// Why the work does not fit the boot loader of the mounted system.
#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
pub enum LoaderRefusalError {
    #[error("the system's /etc/fstab mounts no EFI system partition at /efi, /boot or /boot/efi")]
    NoEspInFstab,
    #[error(
        "systemd-boot builds its images onto the EFI system partition, and the repair names none"
    )]
    NoEspNamed,
    #[error("systemd-boot starts only through UEFI")]
    NotUefi,
}

/// Whether a repair mounts efivarfs. It is only needed where the firmware
/// gets a boot entry.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum EfiVariables {
    Mount,
    Skip,
}

pub(super) fn repair_boot(
    system: &InstalledSystem,
    work: &RepairWork,
    passphrase: Option<&Password>,
) -> Vec<Invocation> {
    let mut steps = vec![Invocation::Builtin(RootBuiltin::PrepareRepairMount)];
    let mut unlocked = None;

    let device = match &system.root {
        RepairRoot::Open { device } => device.as_str(),
        RepairRoot::Locked { partition } => {
            unlocked = Some(steps.len());
            steps.push(unlock(partition, passphrase));
            REPAIR_VOLUME
        }
    };

    let mut mounted = vec![(RepairMount::Root, steps.len())];
    steps.push(mount_root(device, system.layout));
    steps.push(Invocation::Builtin(RootBuiltin::RequireInstalledSystem(
        work.need(),
    )));

    // Not recursive, so nothing mounted below them comes along.
    for place in RepairMount::BINDS {
        let source = format!("/{}", place.inside());

        mounted.push((place, steps.len()));
        steps.push(run(mount().args(["--bind", &source, &place.to_string()])));
    }

    // The ESP and efivarfs it mounts lie below the root and `sys`, so the
    // `umount -R` of those takes them along.
    steps.push(Invocation::Builtin(RootBuiltin::RepairBootLoader {
        system: system.clone(),
        work: work.clone(),
    }));
    steps.extend(
        mounted
            .into_iter()
            .rev()
            .map(|(place, at)| unmount(place, at)),
    );

    if let Some(at) = unlocked {
        steps.push(Invocation::Cleanup {
            command: Command::new(Program::Cryptsetup).args(["close", REPAIR_MAPPER]),
            leftover: Leftover::Open,
            undoes: at,
        });
    }

    steps
}

/// What the helper runs once it has seen which boot loader the mounted
/// system starts with.
///
/// # Errors
///
/// The reason when the work does not fit the system's boot loader.
pub fn boot_loader_steps(
    system: &InstalledSystem,
    work: &RepairWork,
    loader: InstalledLoader,
) -> Result<Vec<Invocation>, LoaderRefusalError> {
    match loader {
        InstalledLoader::Grub => Ok(grub_steps(system, work)),
        InstalledLoader::SystemdBoot { esp: Some(place) } => sdboot_steps(system, work, place),
        InstalledLoader::SystemdBoot { esp: None } => Err(LoaderRefusalError::NoEspInFstab),
    }
}

fn grub_steps(system: &InstalledSystem, work: &RepairWork) -> Vec<Invocation> {
    let mut steps = Vec::new();

    match work {
        RepairWork::RegenerateConfig { esp: _ } => {}
        RepairWork::InstallUefi { esp, id } => {
            steps.extend(esp_mounts(esp, EspPlace::BootEfi, EfiVariables::Mount));
            steps.push(recheck(system, work));
            steps.push(run(inside(Program::GrubInstall).args([
                format!("--target={EFI_TARGET}"),
                format!("--efi-directory=/{ESP_FOLDER}"),
                format!("--bootloader-id={id}"),
                "--recheck".to_owned(),
            ])));
        }
        RepairWork::InstallBios { disk } => {
            steps.push(recheck(system, work));
            steps.push(run(inside(Program::GrubInstall).args([
                format!("--target={BIOS_TARGET}"),
                "--recheck".to_owned(),
                disk.to_string(),
            ])));
        }
    }

    steps.extend(boot_files());
    steps
}

/// The images live on the ESP, so even a rebuild alone mounts it.
fn sdboot_steps(
    system: &InstalledSystem,
    work: &RepairWork,
    place: EspPlace,
) -> Result<Vec<Invocation>, LoaderRefusalError> {
    let mut steps = Vec::new();

    match work {
        RepairWork::RegenerateConfig { esp: Some(esp) } => {
            steps.extend(esp_mounts(esp, place, EfiVariables::Skip));
            steps.push(recheck(system, work));
        }
        RepairWork::RegenerateConfig { esp: None } => {
            return Err(LoaderRefusalError::NoEspNamed);
        }
        RepairWork::InstallUefi { esp, id: _ } => {
            steps.extend(esp_mounts(esp, place, EfiVariables::Mount));
            steps.push(recheck(system, work));
            steps.push(run(relaxed(inside(Program::Bootctl).args([
                "install".to_owned(),
                format!("--esp-path=/{}", place.inside()),
            ]))));
        }
        RepairWork::InstallBios { disk: _ } => {
            return Err(LoaderRefusalError::NotUefi);
        }
    }

    steps.extend([
        Invocation::Builtin(RootBuiltin::RebuildInitramfs {
            root: InitramfsRoot::Repair,
        }),
        Invocation::Builtin(RootBuiltin::RebuildUkis {
            root: InitramfsRoot::Repair,
        }),
    ]);
    Ok(steps)
}

fn esp_mounts(esp: &PartitionDevice, place: EspPlace, variables: EfiVariables) -> Vec<Invocation> {
    let mut steps = Vec::new();

    if variables == EfiVariables::Mount {
        steps.push(run(mount().args([
            "-t",
            "efivarfs",
            "efivarfs",
            &RepairMount::EfiVariables.to_string(),
        ])));
    }

    steps.push(run(mount().args([
        "-o",
        UNTRUSTED,
        esp.as_str(),
        &RepairMount::Esp(place).to_string(),
    ])));
    steps
}

/// Both lists, since the boot loader shows only once the system is
/// mounted. The systemd-boot one shows the ESP at `/efi`, its place on
/// Garuda.
pub fn describe_loader(
    out: &mut fmt::Formatter<'_>,
    system: &InstalledSystem,
    work: &RepairWork,
    shown: Shown,
) -> fmt::Result {
    let joined = |steps: &[Invocation]| {
        steps
            .iter()
            .map(|step| {
                if shown == Shown::WithNotes {
                    step.to_string()
                } else {
                    step.command()
                }
            })
            .collect::<Vec<_>>()
            .join(", then ")
    };

    write!(out, "on GRUB: {}", joined(&grub_steps(system, work)))?;

    match sdboot_steps(system, work, EspPlace::Efi) {
        Ok(steps) => write!(out, ", on systemd-boot: {}", joined(&steps)),
        Err(reason) => write!(out, ", on systemd-boot: nothing, {reason}"),
    }
}

/// The note of the systemd-boot part, when that part has steps.
pub fn loader_why(system: &InstalledSystem, work: &RepairWork) -> Option<&'static str> {
    sdboot_steps(system, work, EspPlace::Efi)
        .ok()
        .map(|_| "the ESP goes where the system's /etc/fstab mounts it")
}

/// grub-mkconfig writes an initrd line only for an initramfs it finds, so
/// the rebuild comes first.
fn boot_files() -> [Invocation; 2] {
    [
        Invocation::Builtin(RootBuiltin::RebuildInitramfs {
            root: InitramfsRoot::Repair,
        }),
        run(inside(Program::GrubMkconfig).args(["-o".to_owned(), format!("/{GRUB_CONFIG}")])),
    ]
}

fn recheck(system: &InstalledSystem, work: &RepairWork) -> Invocation {
    Invocation::Builtin(RootBuiltin::RecheckRepairDevices {
        system: system.clone(),
        work: work.clone(),
    })
}

/// `--key-file -` makes cryptsetup read the passphrase from its standard
/// input to the end, so it never is an argument and no terminal echoes it.
fn unlock(partition: &PartitionDevice, passphrase: Option<&Password>) -> Invocation {
    Invocation::Feed {
        command: Command::new(Program::Cryptsetup).args([
            "open",
            "--type",
            "luks",
            "--key-file",
            "-",
            partition.as_str(),
            REPAIR_MAPPER,
        ]),
        input: passphrase.map(Password::key_input),
    }
}

fn mount_root(device: &str, layout: RootLayout) -> Invocation {
    let options = match layout {
        RootLayout::Plain => UNTRUSTED.to_owned(),
        RootLayout::Subvolume => format!("{UNTRUSTED},subvol={ROOT_SUBVOLUME}"),
    };

    run(mount().args(["-o", &options, device, &RepairMount::Root.to_string()]))
}

/// Runs whatever happened later, once the mount at `mounted` in the
/// procedure succeeded. `-R` because a program in the chroot (os-prober)
/// may mount more below, which would keep the device busy.
/// `--no-canonicalize` because the disk's own `dev` may be a symlink to
/// the live system's `/dev`, and its bind was then refused, not made.
fn unmount(place: RepairMount, mounted: usize) -> Invocation {
    Invocation::Cleanup {
        command: Command::new(Program::Umount).args([
            "-R".to_owned(),
            "--no-canonicalize".to_owned(),
            place.to_string(),
        ]),
        leftover: Leftover::Mounted { place },
        undoes: mounted,
    }
}

const fn mount() -> Command {
    Command::new(Program::Mount)
}

/// `program` of the installed system, by its full path there.
fn inside(program: Program) -> Command {
    Command::new(Program::Chroot).args([RepairMount::Root.to_string(), program.path().to_owned()])
}
