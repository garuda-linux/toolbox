//! The Boot repair page: what the disks of the machine hold, and the one
//! root action a repair is. The page is for the live ISO, where the
//! installed system lies on another disk than the running one.
//!
//! Nothing is queued: a repair runs at once, after the page's confirm
//! dialog named the partition and the disk that are written.

pub mod page;
#[cfg(test)]
mod tests;

use toolbox_plan::{
    DiskDevice, InstalledSystem, KnownBootloaderId, PartitionDevice, Password, Plan, RepairRoot,
    RepairWork, RootAction, RootLayout,
};
use toolbox_state::bootrepair::{Disk, Encryption, Esp, Firmware, RepairFacts, System};

/// The boot entry name of Garuda's installer, so a reinstall replaces its
/// entry instead of adding one.
const BOOTLOADER_ID: KnownBootloaderId = KnownBootloaderId::new("Garuda");

#[derive(Clone, Copy, Debug, PartialEq, Eq, strum::IntoStaticStr, strum::EnumIter)]
#[strum(serialize_all = "kebab-case")]
pub enum Refusal {
    NotOffered,
    /// The disks were not read, or a needed program is missing.
    Unavailable,
    UnknownSystem,
    /// The system or the target lies on a disk the running system uses.
    InUse,
    UnknownTarget,
    /// A locked system came without a passphrase. The code of
    /// `InvalidPasswordError::Empty`, so the page shows one text for both.
    #[strum(serialize = "empty")]
    NoPassphrase,
}

/// What the page asks a repair for: the system by its device, the layout
/// (`None` for the usual one) and the passphrase, which is only read for
/// a locked system.
#[derive(Debug)]
pub struct Wish {
    pub system: RepairRoot,
    pub layout: Option<RootLayout>,
    pub passphrase: Option<Password>,
}

/// Where a reinstall puts the boot loader: an EFI system partition when
/// the machine started through UEFI, a whole disk otherwise.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Target {
    Esp(PartitionDevice),
    Disk(DiskDevice),
}

/// What a [`Target`] names in the facts.
enum Usable<'facts> {
    Esp(&'facts Esp),
    Disk(&'facts Disk),
}

impl Target {
    pub fn device(&self) -> &str {
        match self {
            Self::Esp(device) => device.as_str(),
            Self::Disk(device) => device.as_str(),
        }
    }
}

/// # Errors
///
/// [`Refusal`] when the system is not one of `facts` or cannot be used.
pub fn plan_regenerate(facts: &RepairFacts, wish: Wish) -> Result<Plan, Refusal> {
    let esp = rebuild_esp(facts, &wish.system);
    let (system, passphrase) = chosen(facts, wish)?;

    Ok(plan(
        system,
        RepairWork::RegenerateConfig { esp },
        passphrase,
    ))
}

/// The free ESP on a disk of `system`, where systemd-boot builds its
/// images. Only on UEFI, the only way systemd-boot starts.
pub fn rebuild_esp(facts: &RepairFacts, system: &RepairRoot) -> Option<PartitionDevice> {
    if facts.firmware != Firmware::Uefi {
        return None;
    }

    let disks = &facts.inventory.system(system)?.disks;

    facts
        .inventory
        .esps
        .iter()
        .find(|esp| !esp.in_use && disks.contains(&esp.disk))
        .map(|esp| esp.device.clone())
}

/// # Errors
///
/// [`Refusal`] when the system or the target is not one of `facts` or
/// cannot be used, or the target does not fit how the machine started.
pub fn plan_reinstall(facts: &RepairFacts, wish: Wish, target: &Target) -> Result<Plan, Refusal> {
    let work = match usable(facts, target)? {
        Usable::Esp(esp) => RepairWork::InstallUefi {
            esp: esp.device.clone(),
            id: BOOTLOADER_ID.id(),
        },
        Usable::Disk(disk) => RepairWork::InstallBios {
            disk: disk.device.clone(),
        },
    };

    let (system, passphrase) = chosen(facts, wish)?;

    Ok(plan(system, work, passphrase))
}

/// The partition or disk `target` names, when it fits how the machine
/// started and the running system does not use it.
fn usable<'facts>(facts: &'facts RepairFacts, target: &Target) -> Result<Usable<'facts>, Refusal> {
    let inventory = &facts.inventory;
    let found = match (facts.firmware, target) {
        (Firmware::Uefi, Target::Esp(device)) => inventory
            .esps
            .iter()
            .find(|esp| esp.device == *device)
            .map(Usable::Esp),
        (Firmware::Bios, Target::Disk(device)) => inventory
            .disks
            .iter()
            .find(|disk| disk.device == *device)
            .map(Usable::Disk),
        (Firmware::Uefi, Target::Disk(_)) | (Firmware::Bios, Target::Esp(_)) => None,
    }
    .ok_or(Refusal::UnknownTarget)?;

    let in_use = match found {
        Usable::Esp(esp) => esp.in_use,
        Usable::Disk(disk) => disk.in_use,
    };

    if in_use {
        return Err(Refusal::InUse);
    }

    Ok(found)
}

/// The system the wish names, with its layout and, for a locked one, its
/// passphrase. The passphrase of an open system is dropped unread, and so
/// is a layout of a system that has only one.
fn chosen(facts: &RepairFacts, wish: Wish) -> Result<(InstalledSystem, Option<Password>), Refusal> {
    if !facts.missing.is_empty() {
        return Err(Refusal::Unavailable);
    }

    let system = facts
        .inventory
        .system(&wish.system)
        .ok_or(Refusal::UnknownSystem)?;

    if system.in_use {
        return Err(Refusal::InUse);
    }

    let layout = wish
        .layout
        .filter(|_| system.asks_layout())
        .unwrap_or_else(|| system.usual_layout());

    let passphrase = match system.encryption {
        Encryption::Locked => Some(wish.passphrase.ok_or(Refusal::NoPassphrase)?),
        Encryption::None | Encryption::Unlocked => None,
    };

    Ok((
        InstalledSystem {
            root: system.root.clone(),
            layout,
        },
        passphrase,
    ))
}

fn plan(system: InstalledSystem, work: RepairWork, passphrase: Option<Password>) -> Plan {
    Plan::root(RootAction::RepairBoot {
        system,
        work,
        passphrase,
    })
}
