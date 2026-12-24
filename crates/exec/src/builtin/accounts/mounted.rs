//! Where a folder lies on its file system. A bind mount shows the same
//! files at a second path, which following links does not tell.

use std::path::{Path, PathBuf};
use std::{fs, io};

use crate::repair::disks::{DeviceNumber, Mount, mounts};

/// A folder by its file system and its path inside it.
pub(super) struct Place {
    device: DeviceNumber,
    inside: PathBuf,
}

impl Place {
    pub(super) fn lies_in(&self, folder: &Self) -> bool {
        self.device == folder.device && self.inside.starts_with(&folder.inside)
    }
}

pub(super) struct MountTable {
    /// The real path of the folder the mount points start at.
    root: PathBuf,
    /// The mount at `/` that all others are mounted on.
    top: Mount,
    rest: Vec<Mount>,
}

impl MountTable {
    /// # Errors
    ///
    /// When the table below `root` cannot be read or lists no mount at `/`.
    pub(super) fn read(root: &Path) -> io::Result<Self> {
        let mut rest = mounts(root)?;

        let top = rest
            .iter()
            .position(|mount| {
                mount.point == Path::new("/") && !rest.iter().any(|other| other.id == mount.parent)
            })
            .ok_or_else(|| io::Error::other("it does not list /"))?;

        Ok(Self {
            root: fs::canonicalize(root)?,
            top: rest.swap_remove(top),
            rest,
        })
    }

    /// The place of `real`, a path below the root without links. It goes
    /// from mount to mount as the kernel does, since the order of the table
    /// does not tell which mount hides another.
    pub(super) fn place(&self, real: &Path) -> Place {
        let path = self.listed(real);
        let mut mount = &self.top;

        while let Some(next) = self
            .rest
            .iter()
            .filter(|next| next.parent == mount.id && path.starts_with(&next.point))
            .min_by_key(|next| next.point.as_os_str().len())
        {
            mount = next;
        }

        Place {
            device: mount.device,
            inside: path
                .strip_prefix(&mount.point)
                .map_or_else(|_| path.clone(), |rest| mount.inside.join(rest)),
        }
    }

    pub(super) fn is_point(&self, real: &Path) -> bool {
        let folder = self.listed(real);
        self.rest.iter().any(|mount| mount.point == folder)
    }

    /// A mount point below `real`, also one a later mount hides.
    pub(super) fn point_inside(&self, real: &Path) -> Option<&Path> {
        let folder = self.listed(real);

        self.rest
            .iter()
            .map(|mount| mount.point.as_path())
            .find(|point| *point != folder && point.starts_with(&folder))
    }

    /// `real` as the table names it.
    fn listed(&self, real: &Path) -> PathBuf {
        Path::new("/").join(real.strip_prefix(&self.root).unwrap_or(real))
    }
}
