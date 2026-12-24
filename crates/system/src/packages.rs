//! Packages through libalpm (the `alpm` crate): the installed ones from the
//! local database and the ones the configured sync databases offer. Only
//! reads, never syncs: the sync databases are as fresh as the last
//! `pacman -Sy`.

mod groups;
mod index;
mod links;
mod orphans;
mod pacman_conf;
mod scan;
mod sync;
#[cfg(test)]
pub mod tests;
mod unit_files;

use core::borrow::Borrow;
use std::os::unix::ffi::OsStrExt as _;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use alpm::Alpm;
pub use groups::PacmanGroups;
pub use index::PackageIndexSource;
pub use orphans::OrphanSource;
use pacman_conf::PacmanConf;
use scan::LibalpmScan;
use sync::SyncCache;
use toolbox_state::kernels::LinuxPackages;
use toolbox_state::packages::{InstalledRivals, OfferedLinks, PackageGraph, UnitOwners};
use toolbox_state::parts::{InstalledPackages, SyncPackages, UnreadRepositories};
use toolbox_text::OutsideText;
use unit_files::UnitFilesCache;

use crate::error::{ProbeError, SourceError, Subject};

pub const SYSTEM_CONFIG: &str = "/etc/pacman.conf";

const LINUX: &str = "linux";

pub trait PackageSource: Send + Sync {
    /// The reads of one snapshot. The scan reads the configuration and
    /// opens the package manager once, however many of its reads are asked.
    fn scan(&self) -> Box<dyn PackageScan + '_>;

    /// The packages the systemd units come from. This reads the file lists
    /// of every package, so it is a read of its own beside the scan.
    ///
    /// # Errors
    ///
    /// As [`PackageScan::installed`].
    fn unit_owners(&self) -> Result<UnitOwners, ProbeError>;

    /// [`PackageScan::installed`] of a scan of its own.
    ///
    /// # Errors
    ///
    /// As [`PackageScan::installed`].
    fn installed(&self) -> Result<InstalledPackages, ProbeError> {
        self.scan().installed()
    }
}

/// The package reads of one snapshot, each answered from the same
/// configuration and the same handle.
pub trait PackageScan {
    /// Every installed package, repository or foreign.
    ///
    /// # Errors
    ///
    /// [`ProbeError::Unavailable`] without a package manager,
    /// a failed [`ProbeError`] when it gives no answer.
    fn installed(&self) -> Result<InstalledPackages, ProbeError>;

    /// The installed packages' dependency graph.
    ///
    /// # Errors
    ///
    /// As [`PackageScan::installed`].
    fn graph(&self) -> Result<PackageGraph, ProbeError>;

    /// Every package of the configured sync databases.
    ///
    /// # Errors
    ///
    /// [`ProbeError::Unavailable`] without a package manager or without
    /// any synced database, a failed [`ProbeError`] when one cannot be read.
    fn offered(&self) -> Result<SyncPackages, ProbeError>;

    /// The configured repositories [`PackageScan::offered`] lacks.
    ///
    /// # Errors
    ///
    /// As [`PackageScan::offered`].
    fn unread(&self) -> Result<UnreadRepositories, ProbeError> {
        Ok(UnreadRepositories::default())
    }

    /// What the offered packages need, and which conflict with each other
    /// or with an installed one.
    ///
    /// # Errors
    ///
    /// As [`PackageScan::offered`].
    fn links(&self) -> Result<(Arc<OfferedLinks>, InstalledRivals), ProbeError>;

    /// Every offered and every installed package whose name starts with
    /// `linux`. Without a synced database only the installed ones.
    ///
    /// # Errors
    ///
    /// [`ProbeError::Unavailable`] without a package manager,
    /// a failed [`ProbeError`] when a database cannot be read.
    fn linux_packages(&self) -> Result<LinuxPackages, ProbeError>;
}

pub trait SyncSource: Send + Sync {
    /// Every package of the configured sync databases.
    ///
    /// # Errors
    ///
    /// [`ProbeError::Unavailable`] without a package manager or without
    /// any synced database, a failed [`ProbeError`] when one cannot be read.
    fn offered(&self) -> Result<SyncPackages, ProbeError>;

    /// The configured repositories [`SyncSource::offered`] lacks.
    ///
    /// # Errors
    ///
    /// As [`SyncSource::offered`].
    fn unread(&self) -> Result<UnreadRepositories, ProbeError> {
        Ok(UnreadRepositories::default())
    }
}

/// [`PackageSource`] and [`SyncSource`] through libalpm, with the databases
/// a `pacman.conf` names.
///
/// Reading the sync databases means unpacking them whole, so one read
/// serves every question until `pacman -Sy` replaces a database file.
#[derive(Debug)]
pub struct Libalpm {
    config: PathBuf,
    sync: SyncCache,
    units: UnitFilesCache,
}

impl Libalpm {
    #[must_use = "the adapter does nothing until asked"]
    pub fn system() -> Self {
        Self::reading(SYSTEM_CONFIG.into())
    }

    /// The databases another `pacman.conf` names, such as a captured
    /// local database in the GUI tests. A release reads only the system's.
    #[cfg(any(test, feature = "testing"))]
    #[must_use = "the adapter does nothing until asked"]
    pub fn with_config(config: impl Into<PathBuf>) -> Self {
        Self::reading(config.into())
    }

    pub(crate) fn reading(config: PathBuf) -> Self {
        Self {
            config,
            sync: SyncCache::default(),
            units: UnitFilesCache::default(),
        }
    }

    /// Without the file this is no Arch system, even when a pacman from
    /// another distribution is installed.
    fn conf(&self) -> Result<PacmanConf, ProbeError> {
        pacman_conf::read(&self.config)
    }

    /// The repositories `pacman.conf` names.
    ///
    /// # Errors
    ///
    /// When `pacman.conf` cannot be read.
    pub fn repositories(&self) -> Result<Vec<String>, ProbeError> {
        self.conf().map(|conf| conf.repos)
    }

    /// Whether the database of the installed packages is there and libalpm
    /// reads it.
    pub fn local_reads(&self) -> bool {
        self.conf().and_then(|conf| open_local(&conf)).is_ok()
    }

    /// The configured repositories without a readable database, all of them
    /// when none could be read.
    pub fn unread_repositories(&self) -> Vec<String> {
        match self.unread() {
            Ok(unread) => unread.0,
            Err(_) => self.conf().map(|conf| conf.repos).unwrap_or_default(),
        }
    }

    /// The kernel packages, as [`PackageScan::linux_packages`].
    ///
    /// # Errors
    ///
    /// As [`PackageScan::linux_packages`].
    pub fn linux_packages(&self) -> Result<LinuxPackages, ProbeError> {
        self.scan().linux_packages()
    }
}

impl PackageSource for Libalpm {
    fn scan(&self) -> Box<dyn PackageScan + '_> {
        Box::new(LibalpmScan::open(&self.config, &self.sync))
    }

    fn unit_owners(&self) -> Result<UnitOwners, ProbeError> {
        self.units.read(&self.conf()?.db_path.join("local"))
    }
}

impl SyncSource for Libalpm {
    fn offered(&self) -> Result<SyncPackages, ProbeError> {
        self.scan().offered()
    }

    fn unread(&self) -> Result<UnreadRepositories, ProbeError> {
        self.scan().unread()
    }
}

fn open_local(conf: &PacmanConf) -> Result<Alpm, ProbeError> {
    checked_local(conf, || open(conf))
}

/// The handle `handle` gives, once the local database is there and reads.
/// `handle` is not called without the database folder.
fn checked_local<H>(
    conf: &PacmanConf,
    handle: impl FnOnce() -> Result<H, ProbeError>,
) -> Result<H, ProbeError>
where
    H: Borrow<Alpm>,
{
    if !conf.db_path.join("local").is_dir() {
        return Err(ProbeError::Unavailable);
    }

    let handle = handle()?;

    // An unreadable database lists no packages, which would read as
    // "nothing installed".
    handle
        .borrow()
        .localdb()
        .is_valid()
        .map_err(failed(|| Subject::LocalDatabase))?;

    Ok(handle)
}

fn open(conf: &PacmanConf) -> Result<Alpm, ProbeError> {
    Alpm::new(c_path(&conf.root)?, c_path(&conf.db_path)?)
        .map_err(failed(|| Subject::Data("libalpm".to_owned())))
}

/// libalpm takes C strings, and the `alpm` crate panics on an inner NUL.
fn c_path(path: &Path) -> Result<Vec<u8>, ProbeError> {
    let bytes = path.as_os_str().as_bytes();

    if bytes.contains(&0_u8) {
        return Err(ProbeError::Failed(SourceError::NulInPath {
            path: path.to_path_buf(),
        }));
    }

    Ok(bytes.to_vec())
}

/// `what` runs only on an error, so a call that works builds no subject.
fn failed<W>(what: W) -> impl FnOnce(alpm::Error) -> ProbeError
where
    W: FnOnce() -> Subject,
{
    move |error| {
        ProbeError::Failed(SourceError::Alpm {
            what: what(),
            error,
        })
    }
}

/// Whoever built the package wrote it, so it is outside text.
fn description(package: &alpm::Pkg) -> OutsideText {
    toolbox_text::plain(package.desc().unwrap_or_default())
}

fn size(package: &alpm::Pkg) -> u64 {
    u64::try_from(package.isize()).unwrap_or_default()
}
