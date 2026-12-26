//! Fills a [`Snapshot`] from every source at once. A failing probe leaves
//! its own part out and is reported, the others still deliver, so a
//! system without pacman still shows its services.

mod programs;
#[cfg(test)]
mod tests;

use std::fmt;
use std::sync::Arc;

use toolbox_state::Snapshot;
use toolbox_state::accounts::CurrentUser;
use toolbox_state::boot::{BootLoader, SdBootKernel};
use toolbox_state::parts::OfferedConfigs;
pub use toolbox_state::probes::{FailedProbes, Probe};

use self::programs::{Answers, UnitFiles};
use crate::accounts::{AccountSource, EtcAccounts};
use crate::aur_route::{RouteSource, SystemRoute, probe_route};
use crate::boot::{BootSource, SystemBoot};
use crate::error::ProbeError;
use crate::host::{Host, HostSource, SystemHost};
use crate::kernels::{KernelSource, SystemKernels};
use crate::locales::{EtcLocales, LocaleSource};
use crate::network::{ModuleSource, SystemModules};
use crate::packages::{Libalpm, PackageScan, PackageSource};
use crate::settings::{EtcSettings, SettingsSource};
use crate::status::{MergeSource, Pacdiff};
use crate::units::{Systemctl, UnitSource};
use crate::user_configs::{HomeConfigs, UserConfigSource};

/// The ports one snapshot is probed from. Shared pointers, so a clone can
/// move into `spawn_blocking`.
#[derive(Clone)]
pub struct Sources {
    pub packages: Arc<dyn PackageSource>,
    pub kernels: Arc<dyn KernelSource>,
    pub locales: Arc<dyn LocaleSource>,
    pub units: Arc<dyn UnitSource>,
    pub accounts: Arc<dyn AccountSource>,
    pub host: Arc<dyn HostSource>,
    pub settings: Arc<dyn SettingsSource>,
    pub boot: Arc<dyn BootSource>,
    pub user_configs: Arc<dyn UserConfigSource>,
    /// The kernel's modules and every modprobe blacklist, for the Network
    /// page's drivers and the guard of a restored blacklist change.
    pub modules: Arc<dyn ModuleSource>,
    /// The copies pacman left, for the queued merges.
    pub merges: Arc<dyn MergeSource>,
    /// The helper's check of the user's way to the build folder.
    pub route: Arc<dyn RouteSource>,
    /// What the catalogs offer, so the probe reads only its files.
    pub configs: OfferedConfigs,
}

impl fmt::Debug for Sources {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Sources")
            .field("configs", &self.configs)
            .finish_non_exhaustive()
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ProbeIssue {
    pub probe: Probe,
    pub error: ProbeError,
}

impl Sources {
    #[must_use = "the sources do nothing until probed"]
    pub fn system() -> Self {
        Self {
            packages: Arc::new(Libalpm::system()),
            kernels: Arc::new(SystemKernels::system()),
            locales: Arc::new(EtcLocales::system()),
            units: Arc::new(Systemctl::new()),
            accounts: Arc::new(EtcAccounts::system()),
            host: Arc::new(SystemHost::from_process()),
            settings: Arc::new(EtcSettings::system()),
            boot: Arc::new(SystemBoot::system()),
            user_configs: Arc::new(HomeConfigs::from_env()),
            modules: Arc::new(SystemModules::system()),
            merges: Arc::new(Pacdiff::new()),
            route: Arc::new(SystemRoute::system()),
            configs: OfferedConfigs::default(),
        }
    }

    #[must_use = "builder methods return the changed sources"]
    pub fn with_configs(mut self, configs: OfferedConfigs) -> Self {
        self.configs = configs;
        self
    }
}

/// A system that lacks the thing is no failure.
fn failed_probes<'issues>(issues: impl IntoIterator<Item = &'issues ProbeIssue>) -> FailedProbes {
    FailedProbes::new(
        issues
            .into_iter()
            .filter(|issue| issue.error.is_failure())
            .map(|issue| issue.probe),
    )
}

/// Parts of failed probes stay missing from the snapshot. [`Host`] is
/// always there, with defaults for the facts that failed. Without a user
/// the part [`CurrentUser`] is missing, the `User` issue explains the gap.
pub fn probe_snapshot(sources: &Sources) -> (Snapshot, Vec<ProbeIssue>) {
    std::thread::scope(|scope| {
        // The file lists are the longest read, and nothing else needs them.
        let owners = scope.spawn(|| sources.packages.unit_owners());

        let (mut snapshot, issues) = probe_parts(sources, Answers::of(sources));

        let owners = owners
            .join()
            .unwrap_or_else(|panic| std::panic::resume_unwind(panic));

        // A database that cannot be read is an issue of the packages. A single
        // file list that cannot be read is only logged.
        if let Ok(owners) = owners {
            snapshot.insert(owners);
        }

        (snapshot, issues)
    })
}

fn probe_parts(sources: &Sources, answers: Answers) -> (Snapshot, Vec<ProbeIssue>) {
    let mut snapshot = Snapshot::default();
    let mut issues = Vec::new();
    let host = probe_host(sources.host.as_ref(), &mut issues);
    let packages = sources.packages.scan();

    insert(
        &mut snapshot,
        &mut issues,
        Probe::Packages,
        packages.installed(),
    );
    insert(
        &mut snapshot,
        &mut issues,
        Probe::PackageGraph,
        packages.graph(),
    );
    insert(
        &mut snapshot,
        &mut issues,
        Probe::SyncPackages,
        packages.offered(),
    );

    // A failed read is an issue of the packages or the sync databases.
    if let Ok(unread) = packages.unread() {
        snapshot.insert(unread);
    }

    if let Ok((offered, installed)) = packages.links() {
        snapshot.insert_shared(offered);
        snapshot.insert(installed);
    }

    insert_units(&mut snapshot, &mut issues, answers.units);
    insert(
        &mut snapshot,
        &mut issues,
        Probe::Accounts,
        sources.accounts.accounts(),
    );

    if let Some(user) = &host.user {
        snapshot.insert(CurrentUser(user.clone()));
    }

    probe_settings(sources, &mut snapshot, &mut issues);
    let unread_modules = insert_modules(sources.modules.as_ref(), &mut snapshot);
    probe_kernels_and_locales(sources, packages.as_ref(), &mut snapshot, &mut issues);
    probe_boot(sources.boot.as_ref(), &mut snapshot, &mut issues);
    insert(
        &mut snapshot,
        &mut issues,
        Probe::VirtualMachine,
        answers.machine,
    );
    insert(&mut snapshot, &mut issues, Probe::Merges, answers.merges);
    snapshot.insert(probe_route(sources.route.as_ref()));
    snapshot.insert(host);
    snapshot.insert(failed_probes(issues.iter().chain(&unread_modules)));

    (snapshot, issues)
}

fn insert_units(snapshot: &mut Snapshot, issues: &mut Vec<ProbeIssue>, (system, user): UnitFiles) {
    let system = system.map(|files| {
        snapshot.insert(files.listed);
        snapshot.insert(files.limits);
        (files.enabled, files.masked)
    });

    insert_both(snapshot, issues, (Probe::Units, Probe::MaskedUnits), system);

    let user = user.map(|files| {
        snapshot.insert(files.listed);
        snapshot.insert(files.limits);
        (files.enabled, files.masked)
    });

    insert_both(
        snapshot,
        issues,
        (Probe::UserUnits, Probe::MaskedUserUnits),
        user,
    );
}

/// Two parts from one read: a failed read fails both probes.
fn insert_both<A, B>(
    snapshot: &mut Snapshot,
    issues: &mut Vec<ProbeIssue>,
    (first, second): (Probe, Probe),
    result: Result<(A, B), ProbeError>,
) where
    A: toolbox_state::Part,
    B: toolbox_state::Part,
{
    match result {
        Ok((one, other)) => {
            snapshot.insert(one);
            snapshot.insert(other);
        }
        Err(error) => {
            issues.push(ProbeIssue {
                probe: first,
                error: error.clone(),
            });
            issues.push(ProbeIssue {
                probe: second,
                error,
            });
        }
    }
}

fn probe_settings(sources: &Sources, snapshot: &mut Snapshot, issues: &mut Vec<ProbeIssue>) {
    let accounts = sources.accounts.as_ref();
    let settings = sources.settings.as_ref();

    insert(
        snapshot,
        issues,
        Probe::LoginShells,
        accounts.login_shells(),
    );
    insert(
        snapshot,
        issues,
        Probe::AvailableShells,
        accounts.available_shells(),
    );
    insert(snapshot, issues, Probe::Dns, settings.dns());
    insert(snapshot, issues, Probe::Hblock, settings.hblock());
    insert(
        snapshot,
        issues,
        Probe::WifiBackend,
        settings.wifi_backend(),
    );
    insert(
        snapshot,
        issues,
        Probe::GarudaUpdate,
        settings.garuda_update(),
    );
    insert(
        snapshot,
        issues,
        Probe::ModuleBlacklist,
        settings.module_blacklist(),
    );

    insert(
        snapshot,
        issues,
        Probe::UserConfigs,
        sources.user_configs.states(&sources.configs.edits()),
    );
    snapshot.insert(sources.configs.clone());
}

/// The page says itself when the drivers could not be read, so a failure
/// joins no issues. Only the guard of the blacklist changes learns it.
fn insert_modules(modules: &dyn ModuleSource, snapshot: &mut Snapshot) -> Option<ProbeIssue> {
    match modules.facts() {
        Ok(facts) => {
            snapshot.insert(facts);
            None
        }
        Err(error) => {
            tracing::debug!("no kernel modules in the snapshot: {error}");
            Some(ProbeIssue {
                probe: Probe::ModuleBlacklist,
                error,
            })
        }
    }
}

/// `dkms status` is a program that takes its time, so the Kernels page
/// asks it on its own.
fn probe_kernels_and_locales(
    sources: &Sources,
    packages: &dyn PackageScan,
    snapshot: &mut Snapshot,
    issues: &mut Vec<ProbeIssue>,
) {
    let kernels = sources.kernels.as_ref();
    let locales = sources.locales.as_ref();

    insert(
        snapshot,
        issues,
        Probe::LinuxPackages,
        packages.linux_packages(),
    );
    insert(snapshot, issues, Probe::RunningKernel, kernels.running());
    insert(snapshot, issues, Probe::KernelReleases, kernels.releases());
    insert(
        snapshot,
        issues,
        Probe::SupportedLocales,
        locales.supported(),
    );
    insert(snapshot, issues, Probe::EnabledLocales, locales.enabled());
    snapshot.insert(locales.names());

    if let Some((lang, categories)) = take(issues, Probe::SystemLocale, locales.system_locale()) {
        snapshot.insert(lang);
        snapshot.insert(categories);
    }
}

fn probe_host(source: &dyn HostSource, issues: &mut Vec<ProbeIssue>) -> Host {
    Host {
        user: take(issues, Probe::User, source.user()),
        live_iso: take(issues, Probe::LiveIso, source.is_live_iso()).unwrap_or_default(),
        desktops: take(issues, Probe::Desktops, source.desktops()).unwrap_or_default(),
        edition: take(issues, Probe::Edition, source.edition()).flatten(),
        reboot_pending: take(issues, Probe::RebootPending, source.is_reboot_pending())
            .unwrap_or_default(),
    }
}

fn insert<T>(
    snapshot: &mut Snapshot,
    issues: &mut Vec<ProbeIssue>,
    probe: Probe,
    result: Result<T, ProbeError>,
) where
    T: toolbox_state::Part,
{
    if let Some(part) = take(issues, probe, result) {
        snapshot.insert(part);
    }
}

fn take<T>(issues: &mut Vec<ProbeIssue>, probe: Probe, result: Result<T, ProbeError>) -> Option<T> {
    result
        .map_err(|error| issues.push(ProbeIssue { probe, error }))
        .ok()
}

/// The Boot options page's parts. A system without GRUB or Plymouth has
/// its part missing, which the page says in words.
fn probe_boot(boot: &dyn BootSource, snapshot: &mut Snapshot, issues: &mut Vec<ProbeIssue>) {
    insert(snapshot, issues, Probe::Grub, boot.grub());
    let plymouth = boot.plymouth();
    let theme = plymouth
        .as_ref()
        .ok()
        .and_then(|state| state.current.clone());

    insert(snapshot, issues, Probe::Plymouth, plymouth);
    let loader = take(issues, Probe::BootLoader, boot.loader()).unwrap_or(BootLoader::Unknown);

    snapshot.insert(loader);

    // GRUB keeps its command line in /etc/default/grub instead.
    if loader == BootLoader::SystemdBoot {
        let kernel = boot
            .kernel_cmdline()
            .map(|cmdline| SdBootKernel { cmdline, theme });

        insert(snapshot, issues, Probe::KernelCmdline, kernel);
    }
}
