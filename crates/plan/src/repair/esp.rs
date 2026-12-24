//! What an EFI system partition is, and where a repair mounts it.
//!
//! A repair mounts the EFI system partition where the installed system's
//! own `/etc/fstab` does, so bootctl and kernel-install find it in the
//! place the system expects. Only these three places are taken.

#[cfg(test)]
mod tests;

use crate::sdboot::EspPlace;

/// The type `lsblk` and udev give a partition that holds a LUKS container.
pub const LUKS: &str = "crypto_LUKS";

/// The partition type on a GPT disk, and its counterpart in an MBR
/// partition table.
const ESP_TYPES: [&str; 2] = ["c12a7328-f81f-11d2-ba4b-00a0c93ec93b", "0xef"];
const ESP_FILE_SYSTEM: &str = "vfat";

/// What the mounted system starts with, seen from its own files.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InstalledLoader {
    Grub,
    /// `None` when its fstab mounts no FAT file system at a known place.
    SystemdBoot {
        esp: Option<EspPlace>,
    },
}

impl EspPlace {
    pub fn from_fstab(fstab: &str) -> Option<Self> {
        fstab
            .lines()
            .filter(|line| !line.trim_start().starts_with('#'))
            .filter_map(|line| {
                let mut fields = line.split_whitespace().skip(1);
                let point = fields.next()?;

                (fields.next()? == ESP_FILE_SYSTEM).then_some(point)
            })
            .find_map(|point| match point {
                "/efi" => Some(Self::Efi),
                "/boot" => Some(Self::Boot),
                "/boot/efi" => Some(Self::BootEfi),
                _ => None,
            })
    }
}

impl InstalledLoader {
    /// `install_conf` is the system's `/etc/kernel/install.conf`.
    pub fn of(install_conf: Option<&str>, fstab: Option<&str>) -> Self {
        if install_conf.is_some_and(crate::sdboot::is_uki_layout) {
            Self::SystemdBoot {
                esp: fstab.and_then(EspPlace::from_fstab),
            }
        } else {
            Self::Grub
        }
    }
}

/// Whether a partition is an EFI system partition, by its types as `lsblk`
/// and udev name them.
pub fn is_esp(partition_type: &str, file_system: &str) -> bool {
    ESP_TYPES.contains(&partition_type.to_lowercase().as_str()) && file_system == ESP_FILE_SYSTEM
}
