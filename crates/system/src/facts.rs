//! What Home shows besides the update status: the installed packages, the
//! running kernel and its uptime, the free space on `/`, and the checks
//! for failed services, orphans and the package cache. Unlike the update
//! check these reads are quick, so they show while it still runs.

mod cache;
mod machine;
#[cfg(test)]
mod tests;

use std::collections::BTreeSet;
use std::fmt;
use std::sync::Arc;

use jiff::Timestamp;
pub use machine::{DiskSpace, MachineSource, SystemMachine};
use tokio::runtime::Handle;
use toolbox_plan::{PackageName, UnitName};

use crate::error::ProbeError;
use crate::packages::{Libalpm, OrphanSource, PackageSource, SyncSource};
use crate::systemd::{FailedUnitSource, FailedUnits};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PackageCount {
    pub installed: usize,
    /// Those no sync database offers: the AUR's and other foreign ones.
    /// `None` while the database of a repository is missing or broken, where
    /// its packages would count.
    pub foreign: Option<usize>,
}

/// The facts as one read. Each keeps its own result, so one that fails
/// leaves the others shown.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Facts {
    pub packages: Result<PackageCount, ProbeError>,
    /// What `uname -r` prints.
    pub kernel: Result<String, ProbeError>,
    pub booted: Result<Timestamp, ProbeError>,
    pub disk: Result<DiskSpace, ProbeError>,
    /// The bytes a clean-up of pacman's package cache frees.
    pub package_cache: Result<u64, ProbeError>,
    pub orphans: Result<Vec<PackageName>, ProbeError>,
    /// Whether pacman's lock file is there.
    pub database_locked: Result<bool, ProbeError>,
    pub failed_units: Result<Vec<UnitName>, ProbeError>,
}

#[derive(Clone)]
pub struct FactSources {
    pub installed: Arc<dyn PackageSource>,
    pub offered: Arc<dyn SyncSource>,
    pub orphans: Arc<dyn OrphanSource>,
    pub machine: Arc<dyn MachineSource>,
    pub units: Arc<dyn FailedUnitSource>,
}

impl fmt::Debug for FactSources {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("FactSources").finish_non_exhaustive()
    }
}

impl FactSources {
    /// `runtime` waits for systemd's answer.
    #[must_use = "the sources do nothing until probed"]
    pub fn system(runtime: Handle) -> Self {
        let alpm = Arc::new(Libalpm::system());

        Self {
            installed: Arc::<Libalpm>::clone(&alpm),
            offered: Arc::<Libalpm>::clone(&alpm),
            orphans: alpm,
            machine: Arc::new(SystemMachine::system()),
            units: Arc::new(FailedUnits::new(runtime)),
        }
    }
}

/// Reads every fact. Blocks, so call it off the GUI thread.
pub fn probe_facts(sources: &FactSources) -> Facts {
    let _probe = tracing::debug_span!("probe facts").entered();

    let installed = sources.installed.installed().map(|installed| installed.0);

    Facts {
        packages: package_count(sources, installed.as_ref()),
        kernel: sources.machine.kernel(),
        booted: sources.machine.booted(),
        disk: sources.machine.disk(),
        package_cache: installed
            .as_ref()
            .map_err(Clone::clone)
            .and_then(|installed| sources.machine.package_cache(installed)),
        orphans: sources.orphans.orphans(),
        database_locked: sources.machine.database_locked(),
        failed_units: sources.units.failed_units(),
    }
}

fn package_count(
    sources: &FactSources,
    installed: Result<&BTreeSet<PackageName>, &ProbeError>,
) -> Result<PackageCount, ProbeError> {
    let installed = installed.map_err(Clone::clone)?;
    let offered = sources.offered.offered().and_then(|offered| {
        let complete = sources.offered.unread()?.0.is_empty();
        Ok(complete.then_some(offered))
    });

    let foreign = offered
        .inspect_err(|error| tracing::warn!("foreign packages not counted: {error}"))
        .ok()
        .flatten()
        .map(|offered| {
            installed
                .iter()
                .filter(|package| !offered.0.contains(*package))
                .count()
        });

    Ok(PackageCount {
        installed: installed.len(),
        foreign,
    })
}
