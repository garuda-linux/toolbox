//! What the kernel and udev say about a block device, read from `/dev`,
//! `/sys`, `/run/udev` and `/proc`. A boot repair asks before it touches a
//! disk: the names in a request only say what the app saw, and the helper
//! trusts none of it.

#[cfg(test)]
mod tests;

use std::collections::BTreeSet;
use std::io;
use std::os::unix::fs::{FileTypeExt as _, MetadataExt as _};
use std::path::{Path, PathBuf};

use toolbox_fs::absent_as_none;
use toolbox_plan::lines::lossy;

/// How deep device-mapper devices may be stacked before the look gives
/// up: LVM on LUKS on RAID on partitions is four.
const MAX_STACK: usize = 8;

#[derive(Debug, thiserror::Error)]
pub enum DiskError {
    #[error("a device folder without a name")]
    NoName,
    #[error("a partition without a disk")]
    NoDisk,
    #[error("the devices are stacked too deep")]
    TooDeep,
    #[error(transparent)]
    Io(#[from] io::Error),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct DeviceNumber {
    pub major: u32,
    pub minor: u32,
}

/// What a block device is, by its folder in `/sys`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Kind {
    Disk,
    Partition,
    /// A device-mapper or RAID device that lies on other devices.
    Stacked,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Mount {
    pub id: u32,
    /// The id of the mount it is mounted on.
    pub parent: u32,
    pub device: DeviceNumber,
    /// The folder of the file system that shows at `point`.
    pub inside: PathBuf,
    pub source: String,
    pub point: PathBuf,
}

/// Whether a symlink at a device path leads to its target, as the names
/// below `/dev/mapper` do, or only the node itself counts.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Links {
    Follow,
    NoFollow,
}

/// Looks at device nodes. Tests answer from a list, since only root can
/// make a block device node.
pub(super) trait Nodes {
    /// The number of the block device at `path`, `None` when there is
    /// none.
    fn block_device(&self, path: &Path, links: Links) -> Option<DeviceNumber>;
}

pub(super) struct DeviceNodes;

impl Nodes for DeviceNodes {
    fn block_device(&self, path: &Path, links: Links) -> Option<DeviceNumber> {
        let metadata = match links {
            Links::Follow => std::fs::metadata(path),
            Links::NoFollow => std::fs::symlink_metadata(path),
        }
        .ok()?;

        metadata.file_type().is_block_device().then(|| {
            let device = metadata.rdev();

            DeviceNumber {
                major: rustix::fs::major(device),
                minor: rustix::fs::minor(device),
            }
        })
    }
}

fn device_folder(root: &Path, device: DeviceNumber) -> io::Result<PathBuf> {
    root.join(format!("sys/dev/block/{}:{}", device.major, device.minor))
        .canonicalize()
}

fn slaves(folder: &Path) -> io::Result<Vec<PathBuf>> {
    absent_as_none(std::fs::read_dir(folder.join("slaves")))?
        .into_iter()
        .flatten()
        .map(|entry| entry?.path().canonicalize())
        .collect()
}

fn kind_of(folder: &Path) -> io::Result<Kind> {
    if folder.join("partition").try_exists()? {
        Ok(Kind::Partition)
    } else if slaves(folder)?.is_empty() {
        Ok(Kind::Disk)
    } else {
        Ok(Kind::Stacked)
    }
}

/// # Errors
///
/// When `/sys` below `root` does not know the device.
pub(super) fn kind(root: &Path, device: DeviceNumber) -> io::Result<Kind> {
    kind_of(&device_folder(root, device)?)
}

/// The kernel names of the whole disks `device` lies on: itself for a
/// disk, the parent of a partition, and those of every device below a
/// stacked one.
///
/// # Errors
///
/// When `/sys` below `root` does not know the device or the stack is
/// deeper than any real one.
pub(super) fn disks(root: &Path, device: DeviceNumber) -> Result<BTreeSet<String>, DiskError> {
    let mut found = BTreeSet::new();

    collect_disks(&device_folder(root, device)?, MAX_STACK, &mut found)?;
    Ok(found)
}

fn collect_disks(
    folder: &Path,
    depth: usize,
    found: &mut BTreeSet<String>,
) -> Result<(), DiskError> {
    let name_of = |device: &Path| {
        device
            .file_name()
            .and_then(|name| name.to_str())
            .map(str::to_owned)
            .ok_or(DiskError::NoName)
    };

    match kind_of(folder)? {
        Kind::Disk => {
            found.insert(name_of(folder)?);
        }
        Kind::Partition => {
            let disk = folder.parent().ok_or(DiskError::NoDisk)?;

            found.insert(name_of(disk)?);
        }
        Kind::Stacked => {
            let Some(depth) = depth.checked_sub(1) else {
                return Err(DiskError::TooDeep);
            };

            for below in slaves(folder)? {
                collect_disks(&below, depth, found)?;
            }
        }
    }

    Ok(())
}

/// One property udev keeps for `device`, such as `ID_FS_TYPE`. `None`
/// when udev has no record or the record lacks the property.
pub(super) fn property(root: &Path, device: DeviceNumber, key: &str) -> Option<String> {
    let path = root.join(format!("run/udev/data/b{}:{}", device.major, device.minor));
    let record = absent_as_none(std::fs::read(&path))
        .inspect_err(|error| tracing::warn!("{} counts as missing: {error}", path.display()))
        .ok()??;

    let record = lossy(record);

    record.lines().find_map(|line| {
        let (name, value) = line.strip_prefix("E:")?.split_once('=')?;

        (name == key).then(|| value.to_owned())
    })
}

/// The mount table of the helper's own process.
///
/// # Errors
///
/// When `/proc/self/mountinfo` below `root` cannot be read.
pub fn mounts(root: &Path) -> io::Result<Vec<Mount>> {
    let table = lossy(std::fs::read(root.join("proc/self/mountinfo"))?);

    Ok(table.lines().filter_map(parse_mount).collect())
}

/// `36 35 98:0 / /mnt rw,noatime shared:1 - ext4 /dev/sda2 rw`: the ids of
/// the mount and its parent, the device, the folder inside it, the mount
/// point, and the source as the second field after the `-`.
fn parse_mount(line: &str) -> Option<Mount> {
    let (before, after) = line.split_once(" - ")?;
    let mut fields = before.split(' ');
    let id = fields.next()?.parse().ok()?;
    let parent = fields.next()?.parse().ok()?;
    let (major, minor) = fields.next()?.split_once(':')?;

    let device = DeviceNumber {
        major: major.parse().ok()?,
        minor: minor.parse().ok()?,
    };

    let inside = fields.next()?;
    let point = fields.next()?;
    let source = after.split(' ').nth(1)?;

    Some(Mount {
        id,
        parent,
        device,
        inside: PathBuf::from(unescape(inside)),
        source: unescape(source),
        point: PathBuf::from(unescape(point)),
    })
}

/// The kernel writes a blank, a tab, a line break and a backslash in a
/// path as `\040`, `\011`, `\012` and `\134`.
fn unescape(field: &str) -> String {
    field
        .replace("\\040", " ")
        .replace("\\011", "\t")
        .replace("\\012", "\n")
        .replace("\\134", "\\")
}
