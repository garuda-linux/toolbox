//! The Boot repair page's look at the disks: what they hold and how the
//! machine started.

pub mod lsblk;
#[cfg(any(test, feature = "selftest"))]
pub mod sample;

pub use lsblk::{InvalidListing, LSBLK_ARGUMENTS, parse_lsblk};
use toolbox_plan::{DiskDevice, PartitionDevice, RepairRoot, RootLayout};
use toolbox_text::OutsideText;

/// How the running system was started, which is how GRUB must be
/// installed to be found again.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Firmware {
    Uefi,
    Bios,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, strum::VariantArray)]
pub enum Tool {
    Lsblk,
    GrubInstall,
    Cryptsetup,
}

impl Tool {
    pub const fn path(self) -> &'static str {
        match self {
            Self::Lsblk => "/usr/bin/lsblk",
            Self::GrubInstall => "/usr/bin/grub-install",
            Self::Cryptsetup => "/usr/bin/cryptsetup",
        }
    }

    pub fn name(self) -> &'static str {
        self.path().rsplit('/').next().unwrap_or_default()
    }
}

/// The file systems an Arch based system is installed on, named as
/// `lsblk` names them.
#[derive(Clone, Copy, Debug, PartialEq, Eq, strum::IntoStaticStr, strum::EnumString)]
#[strum(serialize_all = "lowercase", const_into_str)]
pub enum FileSystem {
    Btrfs,
    Ext4,
    Ext3,
    Ext2,
    Xfs,
    F2fs,
    Jfs,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, strum::IntoStaticStr)]
#[strum(serialize_all = "lowercase", const_into_str)]
pub enum Encryption {
    None,
    Locked,
    Unlocked,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct System {
    pub root: RepairRoot,
    pub label: OutsideText,
    /// In bytes, `None` when lsblk did not say.
    pub size: Option<u64>,
    /// `None` for a locked root: what is inside shows only once it is open.
    pub file_system: Option<FileSystem>,
    pub encryption: Encryption,
    /// The whole disks it lies on, more than one for a volume group.
    pub disks: Vec<DiskDevice>,
    /// The running system has something of its disk mounted.
    pub in_use: bool,
}

impl System {
    /// The device path, which is also how the page names the system.
    pub fn device(&self) -> &str {
        match &self.root {
            RepairRoot::Open { device } => device.as_str(),
            RepairRoot::Locked { partition } => partition.as_str(),
        }
    }

    /// Whether the page asks where the system lies in the file system:
    /// on btrfs it may be in the `@` subvolume or at the top, and a
    /// locked root does not show its file system at all.
    pub fn asks_layout(&self) -> bool {
        self.encryption == Encryption::Locked || self.file_system == Some(FileSystem::Btrfs)
    }

    /// The layout a repair uses when the page asked for none: Garuda's
    /// `@` subvolume wherever one can be.
    pub fn usual_layout(&self) -> RootLayout {
        if self.asks_layout() {
            RootLayout::Subvolume
        } else {
            RootLayout::Plain
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Esp {
    pub device: PartitionDevice,
    pub label: OutsideText,
    /// In bytes, `None` when lsblk did not say.
    pub size: Option<u64>,
    pub disk: DiskDevice,
    pub in_use: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Disk {
    pub device: DiskDevice,
    pub model: OutsideText,
    /// In bytes, `None` when lsblk did not say.
    pub size: Option<u64>,
    pub in_use: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Inventory {
    pub systems: Vec<System>,
    pub esps: Vec<Esp>,
    pub disks: Vec<Disk>,
}

impl Inventory {
    pub fn system(&self, root: &RepairRoot) -> Option<&System> {
        self.systems.iter().find(|system| &system.root == root)
    }

    /// The EFI system partition a reinstall for `system` would take
    /// first: one on a disk of the system, else the first free one.
    pub fn usual_esp(&self, system: &System) -> Option<&Esp> {
        usual(&self.esps, &system.disks, |esp| esp.in_use, |esp| &esp.disk)
    }

    /// The disk a BIOS reinstall for `system` would take first.
    pub fn usual_disk(&self, system: &System) -> Option<&Disk> {
        usual(
            &self.disks,
            &system.disks,
            |disk| disk.in_use,
            |disk| &disk.device,
        )
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RepairFacts {
    pub firmware: Firmware,
    pub missing: Vec<Tool>,
    pub inventory: Inventory,
}

fn usual<'a, T>(
    candidates: &'a [T],
    system_disks: &[DiskDevice],
    in_use: impl Fn(&T) -> bool,
    disk: impl Fn(&T) -> &DiskDevice,
) -> Option<&'a T> {
    let free = || candidates.iter().filter(|candidate| !in_use(*candidate));

    free()
        .find(|candidate| system_disks.contains(disk(*candidate)))
        .or_else(|| free().next())
}
