//! The running kernel, the boot time, the space on the root file system
//! and the size of pacman's package cache, from files a user may read.

use std::collections::BTreeSet;
use std::fs;
use std::path::PathBuf;

use jiff::Timestamp;
use toolbox_fs::absent_as_none;
use toolbox_plan::PackageName;
use toolbox_plan::procedure::{DATABASE_LOCK, PACKAGE_CACHE};

use super::cache;
use crate::error::{ProbeError, SourceError, Subject, from_io};
use crate::files;
use crate::host::boot_time;
use crate::kernels::running_release;

/// The size and the free space of a file system, in bytes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DiskSpace {
    pub total: u64,
    /// What a user may still write, without the blocks kept for root.
    pub free: u64,
}

pub trait MachineSource: Send + Sync {
    /// What `uname -r` prints.
    ///
    /// # Errors
    ///
    /// [`ProbeError::Unavailable`] without `/proc`.
    fn kernel(&self) -> Result<String, ProbeError>;

    /// When the system started.
    ///
    /// # Errors
    ///
    /// [`ProbeError::Unavailable`] without `/proc`, a failed [`ProbeError`]
    /// when `/proc/stat` names no boot time.
    fn booted(&self) -> Result<Timestamp, ProbeError>;

    /// The space of the file system that holds `/`.
    ///
    /// # Errors
    ///
    /// A failed [`ProbeError`] when the file system gives no answer.
    fn disk(&self) -> Result<DiskSpace, ProbeError>;

    /// The bytes a clean-up of pacman's package cache frees, while
    /// `installed` are the installed packages.
    ///
    /// # Errors
    ///
    /// [`ProbeError::Unavailable`] without the cache folder,
    /// a failed [`ProbeError`] when it cannot be listed.
    fn package_cache(&self, installed: &BTreeSet<PackageName>) -> Result<u64, ProbeError>;

    /// Whether pacman's lock file is there, held by a running pacman or
    /// left behind by a killed one.
    ///
    /// # Errors
    ///
    /// A failed [`ProbeError`] when its folder cannot be searched.
    fn database_locked(&self) -> Result<bool, ProbeError>;
}

/// [`MachineSource`] from the files below a root folder.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SystemMachine {
    root: PathBuf,
}

impl SystemMachine {
    #[must_use = "the adapter does nothing until asked"]
    pub fn system() -> Self {
        Self::below(PathBuf::from("/"))
    }

    /// Another root folder, for tests.
    #[must_use = "the adapter does nothing until asked"]
    pub const fn below(root: PathBuf) -> Self {
        Self { root }
    }
}

impl MachineSource for SystemMachine {
    fn kernel(&self) -> Result<String, ProbeError> {
        running_release(&self.root).map(|release| release.as_str().to_owned())
    }

    fn booted(&self) -> Result<Timestamp, ProbeError> {
        let stat = files::read(&self.root.join("proc/stat"))?;

        boot_time(&stat)
    }

    fn disk(&self) -> Result<DiskSpace, ProbeError> {
        let stat = rustix::fs::statvfs(&self.root).map_err(|error| {
            ProbeError::Failed(SourceError::Syscall {
                what: Subject::Data(self.root.display().to_string()),
                error,
            })
        })?;

        Ok(DiskSpace {
            total: stat.f_blocks.saturating_mul(stat.f_frsize),
            free: stat.f_bavail.saturating_mul(stat.f_frsize),
        })
    }

    fn package_cache(&self, installed: &BTreeSet<PackageName>) -> Result<u64, ProbeError> {
        cache::freed(&self.root.join(PACKAGE_CACHE), installed)
    }

    fn database_locked(&self) -> Result<bool, ProbeError> {
        let lock = self.root.join(DATABASE_LOCK);

        absent_as_none(fs::symlink_metadata(&lock))
            .map(|found| found.is_some())
            .map_err(|error| from_io(lock.display(), error))
    }
}
