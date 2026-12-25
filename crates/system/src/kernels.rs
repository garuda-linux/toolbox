//! The kernels of the running system: the one that booted, the release of
//! every installed kernel package, and what dkms says about its modules.
//!
//! An Arch kernel package ships `/usr/lib/modules/<release>/pkgbase` with
//! its own name in it. That ties a package to its release without
//! guessing from version numbers, which goes wrong for kernels such as
//! `linux-zen` (package `6.13.8.zen1-1`, release `6.13.8-zen1-1-zen`).

#[cfg(test)]
mod tests;

use std::collections::BTreeMap;
use std::ffi::OsString;
use std::path::{Path, PathBuf};

use toolbox_plan::procedure::Program;
use toolbox_plan::{KernelRelease, PackageName};
use toolbox_state::kernels::{DkmsEntry, KernelReleases, RunningKernel, parse_status};

use crate::error::{MissingFactError, ProbeError, SourceError, Subject};
use crate::{command, files};

const OS_RELEASE: &str = "proc/sys/kernel/osrelease";
pub const MODULES: &str = "usr/lib/modules";
const PKGBASE: &str = "pkgbase";

pub trait KernelSource: Send + Sync {
    /// # Errors
    ///
    /// [`ProbeError::Unavailable`] without `/proc`, a failed [`ProbeError`]
    /// when the release cannot be read.
    fn running(&self) -> Result<RunningKernel, ProbeError>;

    /// # Errors
    ///
    /// [`ProbeError::Unavailable`] without `/usr/lib/modules`,
    /// a failed [`ProbeError`] when it cannot be listed.
    fn releases(&self) -> Result<KernelReleases, ProbeError>;
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SystemKernels {
    root: PathBuf,
}

/// The modules of `dkms status`, run as the user: `/var/lib/dkms` is
/// world readable.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Dkms {
    program: OsString,
}

impl SystemKernels {
    #[must_use = "the adapter does nothing until asked"]
    pub fn system() -> Self {
        Self::new("/")
    }

    #[must_use = "the adapter does nothing until asked"]
    pub(crate) fn new(root: impl Into<PathBuf>) -> Self {
        Self { root: root.into() }
    }

    fn package_of(&self, release: &str) -> Option<PackageName> {
        let file = self.root.join(MODULES).join(release).join(PKGBASE);
        let name = files::present(&file, files::read_lossy(&file))?;

        PackageName::new(name.trim()).ok()
    }
}

impl Dkms {
    #[must_use = "the adapter does nothing until asked"]
    pub fn system() -> Self {
        Self::with_program(Program::Dkms.path())
    }

    #[must_use = "the adapter does nothing until asked"]
    pub(crate) fn with_program(program: impl Into<OsString>) -> Self {
        Self {
            program: program.into(),
        }
    }
}

impl KernelSource for SystemKernels {
    fn running(&self) -> Result<RunningKernel, ProbeError> {
        let release = running_release(&self.root)?;
        let package = self.package_of(release.as_str());

        Ok(RunningKernel { release, package })
    }

    fn releases(&self) -> Result<KernelReleases, ProbeError> {
        let mut releases: Vec<KernelRelease> = files::entries(&self.root.join(MODULES))?
            .iter()
            .filter_map(|entry| KernelRelease::new(entry.file_name().to_str()?).ok())
            .collect();

        // Two folders of one package are leftovers of an update, and the
        // newer release counts. Compared as versions: as text `6.9.10`
        // comes before `6.9.9`.
        releases.sort_by(|one, other| alpm::vercmp(one.as_str(), other.as_str()));

        let by_package: BTreeMap<PackageName, KernelRelease> = releases
            .into_iter()
            .filter_map(|release| Some((self.package_of(release.as_str())?, release)))
            .collect();

        Ok(KernelReleases(by_package))
    }
}

impl Dkms {
    /// dkms exits with 0 for a broken module and reports it on stderr, so
    /// the exit code tells nothing about the modules. Its output counts
    /// whenever it holds a module.
    ///
    /// # Errors
    ///
    /// [`ProbeError::Unavailable`] without dkms, a failed [`ProbeError`]
    /// when it prints nothing usable.
    pub fn status(&self) -> Result<Vec<DkmsEntry>, ProbeError> {
        let finished = command::run(&self.program, &["status"])?;
        let entries = parse_status(&finished.stdout);

        if entries.is_empty() && !finished.status.success() {
            return Err(finished.failure());
        }

        // An error page in the place of the list would read as no module.
        if entries.is_empty()
            && let Some(unreadable) = finished.unreadable()
        {
            return Err(unreadable);
        }

        Ok(entries)
    }
}

/// The release of the kernel that runs below `root`, as `uname -r`
/// prints it.
///
/// # Errors
///
/// [`ProbeError::Unavailable`] without `/proc`, [`SourceError::Missing`] for
/// an empty release file and [`SourceError::Invalid`] for a release that is no
/// single path component. Such a release names no folder, and no kernel
/// prints one.
pub fn running_release(root: &Path) -> Result<KernelRelease, ProbeError> {
    let text = files::read(&root.join(OS_RELEASE))?;
    let text = text.trim();

    if text.is_empty() {
        return Err(SourceError::Missing(MissingFactError::KernelRelease).into());
    }

    KernelRelease::new(text).map_err(|error| {
        SourceError::Invalid {
            what: Subject::RunningKernel,
            error: error.into(),
        }
        .into()
    })
}
