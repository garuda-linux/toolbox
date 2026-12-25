//! The Kernels page: the kernels to list, the one that runs and what a
//! click queues.
//!
//! An offered kernel is a `linux*` package with a `-headers` package of the
//! same version in the same repository. That leaves out `linux-firmware`,
//! `linux-api-headers`, the docs and the tools. An installed one also counts
//! with a modules folder or with its headers installed.

mod edits;
mod headers;
mod names;
#[cfg(test)]
mod tests;
pub mod view;

use std::collections::{BTreeMap, HashMap};

use toolbox_plan::{PackageName, Toggle};
use toolbox_state::kernels::{
    DkmsEntry, KernelReleases, LinuxPackages, LocalPackage, ModuleState, ModuleStatus, RepoPackage,
    RunningKernel, builds, modules,
};
use toolbox_state::packages::Origin;
use toolbox_state::probes::Probe;
use toolbox_text::OutsideText;

pub(crate) use self::edits::{build_release, builds_for, follow};
use self::edits::{package_rule, unqueue};
pub use self::edits::{set_builds, set_headers};
pub use self::headers::{HeadersRefusal, headers_refusal, install_missing_headers, lacks_headers};
use self::names::{flavour_match, headers_of, is_base, is_named_as_kernel, priority};
use crate::domains::Packages;
use crate::features::missing::part_or_why;
use crate::features::packages::{clash, queue};
use crate::features::toggles::Subject;
use crate::features::{Refused, Rejected, Why, boot, reject, reject_refused};
use crate::{ChangeSet, Snapshot};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Kernel {
    pub name: PackageName,
    pub headers: PackageName,
    pub origin: Origin,
    /// What the repository offers, or the installed version without one.
    pub version: String,
    pub description: OutsideText,
    pub installed: Option<String>,
    /// The headers are installed in the kernel's own version: dkms builds
    /// against no other.
    pub headers_installed: bool,
    /// A repository offers the headers in some version.
    pub headers_offered: bool,
}

impl Kernel {
    const fn new(
        name: PackageName,
        headers: PackageName,
        origin: Origin,
        version: String,
        description: OutsideText,
    ) -> Self {
        Self {
            name,
            headers,
            origin,
            version,
            description,
            installed: None,
            headers_installed: false,
            headers_offered: false,
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Listed<'kernels> {
    pub kernels: &'kernels [Kernel],
    pub running: Option<&'kernels Kernel>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, strum::IntoStaticStr, strum::EnumIter)]
#[strum(serialize_all = "kebab-case")]
pub enum Refusal {
    Running,
    /// Which kernel runs is not known, so none may go. A reboot after a
    /// kernel update names it again.
    RunningUnknown,
    /// Without any kernel the system does not boot.
    LastKernel,
    /// Its own boot entry waits to become the default.
    DefaultQueued,
    /// The rule every package removal meets, such as a protected
    /// dependency the removal would take along.
    Package(queue::Refusal),
}

impl Kernel {
    pub const fn is_installed(&self) -> bool {
        self.installed.is_some()
    }
}

/// The kernels to list: installed ones first, each group with those offered
/// with their headers in repository order before the rest.
fn kernels(packages: &LinuxPackages, releases: &KernelReleases) -> Vec<Kernel> {
    let installed: HashMap<&PackageName, &LocalPackage> = packages
        .local
        .iter()
        .map(|package| (&package.name, package))
        .collect();

    let mut kernels: Vec<Kernel> = Vec::new();

    for candidate in offered(&packages.sync) {
        match kernels
            .iter_mut()
            .find(|kernel| kernel.name == candidate.name)
        {
            Some(listed) if priority(&candidate.origin) < priority(&listed.origin) => {
                *listed = candidate;
            }
            Some(_) => {}
            None => kernels.push(candidate),
        }
    }

    for package in &packages.local {
        let listed = kernels.iter().any(|kernel| kernel.name == package.name);
        let Some(headers) = headers_of(&package.name).filter(|_| is_base(&package.name) && !listed)
        else {
            continue;
        };

        if releases.0.contains_key(&package.name) || installed.contains_key(&headers) {
            let synced = alone(&packages.sync, &package.name);
            let (origin, version, description) = synced.map_or(
                (Origin::Foreign, &package.version, &package.description),
                |synced| {
                    (
                        Origin::Repository(synced.repo.clone()),
                        &synced.version,
                        &synced.description,
                    )
                },
            );

            kernels.push(Kernel::new(
                package.name.clone(),
                headers,
                origin,
                version.clone(),
                description.clone(),
            ));
        }
    }

    for kernel in &mut kernels {
        kernel.headers_offered = packages
            .sync
            .iter()
            .any(|package| package.name == kernel.headers);
        kernel.installed = installed
            .get(&kernel.name)
            .map(|package| package.version.clone());
        kernel.headers_installed = installed
            .get(&kernel.headers)
            .is_some_and(|headers| Some(&headers.version) == kernel.installed.as_ref());
    }

    kernels.sort_by_key(|kernel| !kernel.is_installed());
    kernels
}

/// `None` without the kernel packages: pacman's databases were not read.
pub fn kernels_of(snapshot: &Snapshot) -> Option<(Vec<Kernel>, Option<PackageName>)> {
    let listed = kernels(snapshot.part::<LinuxPackages>()?, releases_of(snapshot));
    let booted = booted(snapshot, &listed).map(|kernel| kernel.name.clone());

    Some((listed, booted))
}

fn booted<'kernels>(snapshot: &Snapshot, kernels: &'kernels [Kernel]) -> Option<&'kernels Kernel> {
    running(snapshot.part::<RunningKernel>()?, kernels)
}

/// The releases the snapshot read, none before they were read.
fn releases_of(snapshot: &Snapshot) -> &KernelReleases {
    static NONE_READ: KernelReleases = KernelReleases(BTreeMap::new());

    snapshot.part::<KernelReleases>().unwrap_or(&NONE_READ)
}

/// The modules folder names it exactly. Once an update removed that
/// folder, the release's ending tells: `-arch` for `linux`, the flavour for
/// `linux-<flavour>`, the longest flavour first.
pub fn running<'kernels>(
    running: &RunningKernel,
    kernels: &'kernels [Kernel],
) -> Option<&'kernels Kernel> {
    let by_package = running
        .package
        .as_ref()
        .and_then(|package| kernels.iter().find(|kernel| &kernel.name == package));

    by_package.or_else(|| {
        kernels
            .iter()
            .filter(|kernel| kernel.is_installed())
            .filter_map(|kernel| {
                Some((
                    flavour_match(running.release.as_str(), &kernel.name)?,
                    kernel,
                ))
            })
            .max_by_key(|(length, _)| *length)
            .map(|(_, kernel)| kernel)
    })
}

/// Queues the kernel together with its headers, or takes that back. An
/// installed kernel without headers is removed alone, and taking its
/// removal back does not add the headers.
///
/// # Errors
///
/// [`Refusal`] when the kernel to remove runs, nobody knows which one runs,
/// it is the last one left, its boot entry waits to become the default, a
/// package rule keeps it or its headers, or they cannot go together with
/// another change. The subject is the package the rule names.
pub fn toggle(
    kernel: &Kernel,
    wish: Toggle,
    listed: Listed<'_>,
    changes: &mut ChangeSet,
    snapshot: &Snapshot,
) -> Result<(), Refused<Refusal, Subject>> {
    let mut next = changes.clone();
    match (kernel.is_installed(), wish.is_on()) {
        (true, true) => unqueue(kernel, Toggle::Off, &mut next),
        (false, true) => {
            next.want::<Packages>(kernel.name.clone(), Toggle::On, snapshot);
            next.want::<Packages>(kernel.headers.clone(), Toggle::On, snapshot);
        }
        (false, false) => unqueue(kernel, Toggle::On, &mut next),
        (true, false) => {
            removable(kernel, listed, changes, snapshot)
                .map_err(|refusal| Refused::new(refusal, Subject::Package(kernel.name.clone())))?;
            let both = [kernel.name.clone(), kernel.headers.clone()];
            queue::protection_allows(&both, changes, snapshot).map_err(package_rule)?;
            next.want::<Packages>(kernel.name.clone(), Toggle::Off, snapshot);
            next.want::<Packages>(kernel.headers.clone(), Toggle::Off, snapshot);
        }
    }

    clash::commit(changes, next, snapshot).map_err(package_rule)
}

/// Drops every queued removal of a kernel the page would refuse, with
/// the removal of its headers. Without the kernel packages every removal
/// named as a kernel goes.
///
/// `None` before the first probe.
pub(crate) fn recheck(changes: &mut ChangeSet, snapshot: &Snapshot) -> Option<Vec<Rejected>> {
    let packages = snapshot.part::<LinuxPackages>();
    let packages = match part_or_why(snapshot, packages, &[Probe::LinuxPackages])? {
        Ok(packages) => packages,
        Err(why) => {
            return Some(reject_refused::<Packages>(changes, |package, wish, _| {
                (!wish.is_on() && is_named_as_kernel(package)).then(|| why.clone())
            }));
        }
    };

    let kernels = kernels(packages, releases_of(snapshot));
    let listed = Listed {
        kernels: &kernels,
        running: booted(snapshot, &kernels),
    };

    let mut dropped = Vec::new();

    for kernel in kernels.iter().filter(|kernel| kernel.is_installed()) {
        if changes.wish::<Packages>(&kernel.name) != Some(&Toggle::Off) {
            continue;
        }

        if let Err(refusal) = removable(kernel, listed, changes, snapshot) {
            let why = Why::of(refusal, kernel.name.as_str());
            for package in [&kernel.name, &kernel.headers] {
                if changes.wish::<Packages>(package) == Some(&Toggle::Off) {
                    let why = why.clone();
                    dropped.push(reject::<Packages>(changes, package, &Toggle::Off, why));
                }
            }
        }
    }

    Some(dropped)
}

/// Refuses to remove an installed kernel the Kernels page keeps.
///
/// Packages, the catalogs and the command line ask this too, so no way
/// past the Kernels page removes the running or the last kernel.
///
/// # Errors
///
/// [`Refusal`] as [`toggle`] gives it. Without the kernel packages, a
/// name of a kernel's shape is refused as [`Refusal::RunningUnknown`].
pub fn may_remove(
    package: &PackageName,
    changes: &ChangeSet,
    snapshot: &Snapshot,
) -> Result<(), Refusal> {
    let Some((kernels, _)) = kernels_of(snapshot) else {
        return if is_named_as_kernel(package) {
            Err(Refusal::RunningUnknown)
        } else {
            Ok(())
        };
    };

    let Some(kernel) = kernels
        .iter()
        .find(|kernel| kernel.is_installed() && kernel.name == *package)
    else {
        return Ok(());
    };

    let listed = Listed {
        kernels: &kernels,
        running: booted(snapshot, &kernels),
    };

    removable(kernel, listed, changes, snapshot)
}

fn removable(
    kernel: &Kernel,
    listed: Listed<'_>,
    changes: &ChangeSet,
    snapshot: &Snapshot,
) -> Result<(), Refusal> {
    let running = listed.running.ok_or(Refusal::RunningUnknown)?;
    if running.name == kernel.name {
        return Err(Refusal::Running);
    }

    if !listed
        .kernels
        .iter()
        .any(|other| other.name != kernel.name && stays(other, changes))
    {
        return Err(Refusal::LastKernel);
    }

    if boot::default_queued(&kernel.name, changes, snapshot) {
        return Err(Refusal::DefaultQueued);
    }

    Ok(())
}

fn stays(kernel: &Kernel, changes: &ChangeSet) -> bool {
    kernel.is_installed() && changes.wish::<Packages>(&kernel.name) != Some(&Toggle::Off)
}

/// The repository package of a kernel offered without its headers, from
/// the repository that comes first.
fn alone<'sync>(sync: &'sync [RepoPackage], name: &PackageName) -> Option<&'sync RepoPackage> {
    sync.iter()
        .filter(|package| package.name == *name)
        .min_by_key(|package| priority(&Origin::Repository(package.repo.clone())))
}

fn offered(sync: &[RepoPackage]) -> Vec<Kernel> {
    let index: HashMap<(&str, &str), &RepoPackage> = sync
        .iter()
        .map(|package| ((package.repo.as_str(), package.name.as_str()), package))
        .collect();

    sync.iter()
        .filter(|package| is_base(&package.name))
        .filter_map(|package| {
            let headers = headers_of(&package.name)?;
            let pair = index.get(&(package.repo.as_str(), headers.as_str()))?;

            (pair.version == package.version).then(|| {
                Kernel::new(
                    package.name.clone(),
                    headers,
                    Origin::Repository(package.repo.clone()),
                    package.version.clone(),
                    package.description.clone(),
                )
            })
        })
        .collect()
}
