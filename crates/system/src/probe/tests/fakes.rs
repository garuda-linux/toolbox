//! Fake ports for the probe tests: each answers what the test put in.

use std::path::PathBuf;
use std::sync::Arc;

use toolbox_plan::{
    DnsProvider, GrubState, KernelModule, PlymouthTheme, Toggle, UserConfigEdit, UserName,
    WifiBackend,
};
use toolbox_state::accounts::Accounts;
use toolbox_state::boot::{BootLoader, CurrentGrub, KernelCmdline, Machine, PlymouthState};
use toolbox_state::kernels::{KernelReleases, LinuxPackages, RunningKernel};
use toolbox_state::locales::{
    CategoryLocales, CurrentSystemLocale, EnabledLocales, LocaleNames, SupportedLocales,
};
use toolbox_state::network::ModuleFacts;
use toolbox_state::packages::{InstalledRivals, OfferedLinks, PackageGraph, UnitOwners};
use toolbox_state::parts::{
    AvailableShells, CurrentShells, InstalledPackages, ListedUnits, ListedUserUnits,
    OfferedConfigs, OwnBlacklist, SyncPackages, SystemMaskLimits, UserConfigStates, UserMaskLimits,
};
use toolbox_state::settings::{CurrentDns, CurrentWifiBackend, GarudaUpdateConfig, HblockState};

use super::{accounts, booted, enabled, enabled_user, masked, masked_user, offered};
use crate::packages::PackageScan;
use crate::probe::Sources;
use crate::settings::SettingsSource;
use crate::units::{SystemUnitFiles, UnitSource, UserUnitFiles};
use crate::user_configs::UserConfigSource;
use crate::{
    AccountSource, BootSource, HostSource, KernelSource, LocaleSource, MergeSource, ModuleSource,
    PackageSource, ProbeError, RouteSource,
};

/// The package reads of one snapshot, each with the answer the test gave.
#[derive(Clone)]
pub struct FakePackages {
    pub installed: Result<InstalledPackages, ProbeError>,
    pub offered: Result<SyncPackages, ProbeError>,
    pub linux: Result<LinuxPackages, ProbeError>,
}

impl FakePackages {
    /// With the sync databases and kernel packages of a usual system.
    pub fn new(installed: Result<InstalledPackages, ProbeError>) -> Self {
        Self {
            installed,
            offered: Ok(offered()),
            linux: Ok(LinuxPackages::default()),
        }
    }
}

pub struct FakeUnits {
    pub system: Result<SystemUnitFiles, ProbeError>,
    pub user: Result<UserUnitFiles, ProbeError>,
}

pub struct FakeAccounts(pub Result<Accounts, ProbeError>);

pub struct FakeSettings {
    pub dns: Result<CurrentDns, ProbeError>,
    pub garuda_update: Result<GarudaUpdateConfig, ProbeError>,
}

/// Answers the running kernel. No kernel has a modules folder.
pub struct FakeKernels {
    pub running: Result<RunningKernel, ProbeError>,
}

pub struct FakeLocales(pub Result<EnabledLocales, ProbeError>);

pub struct FakeConfigs;

pub struct FakeHost {
    pub user: Result<UserName, ProbeError>,
    pub live_iso: Result<bool, ProbeError>,
    pub desktops: Result<Vec<String>, ProbeError>,
    pub edition: Result<Option<String>, ProbeError>,
    pub reboot_pending: Result<bool, ProbeError>,
}

impl KernelSource for FakeKernels {
    fn running(&self) -> Result<RunningKernel, ProbeError> {
        self.running.clone()
    }

    fn releases(&self) -> Result<KernelReleases, ProbeError> {
        Ok(KernelReleases::default())
    }
}

impl LocaleSource for FakeLocales {
    fn supported(&self) -> Result<SupportedLocales, ProbeError> {
        Ok(SupportedLocales::default())
    }

    fn enabled(&self) -> Result<EnabledLocales, ProbeError> {
        self.0.clone()
    }

    fn system_locale(&self) -> Result<(CurrentSystemLocale, CategoryLocales), ProbeError> {
        Ok(Default::default())
    }

    fn names(&self) -> LocaleNames {
        LocaleNames::default()
    }
}

impl PackageSource for FakePackages {
    fn scan(&self) -> Box<dyn PackageScan + '_> {
        Box::new(self.clone())
    }

    fn unit_owners(&self) -> Result<UnitOwners, ProbeError> {
        self.installed.clone().map(|_| UnitOwners::default())
    }
}

impl PackageScan for FakePackages {
    fn installed(&self) -> Result<InstalledPackages, ProbeError> {
        self.installed.clone()
    }

    /// Fails as the installed list does, since both read the same database.
    fn graph(&self) -> Result<PackageGraph, ProbeError> {
        self.installed.clone().map(|_| PackageGraph::default())
    }

    fn offered(&self) -> Result<SyncPackages, ProbeError> {
        self.offered.clone()
    }

    fn links(&self) -> Result<(Arc<OfferedLinks>, InstalledRivals), ProbeError> {
        Err(ProbeError::Unavailable)
    }

    fn linux_packages(&self) -> Result<LinuxPackages, ProbeError> {
        self.linux.clone()
    }
}

impl UnitSource for FakeUnits {
    fn system_unit_files(&self) -> Result<SystemUnitFiles, ProbeError> {
        self.system.clone()
    }

    fn user_unit_files(&self) -> Result<UserUnitFiles, ProbeError> {
        self.user.clone()
    }
}

impl AccountSource for FakeAccounts {
    fn accounts(&self) -> Result<Accounts, ProbeError> {
        self.0.clone()
    }

    fn login_shells(&self) -> Result<CurrentShells, ProbeError> {
        Ok(CurrentShells::default())
    }

    fn available_shells(&self) -> Result<AvailableShells, ProbeError> {
        Ok(AvailableShells::default())
    }
}

impl SettingsSource for FakeSettings {
    fn dns(&self) -> Result<CurrentDns, ProbeError> {
        self.dns.clone()
    }

    fn hblock(&self) -> Result<HblockState, ProbeError> {
        Ok(HblockState(Toggle::On))
    }

    fn wifi_backend(&self) -> Result<CurrentWifiBackend, ProbeError> {
        Ok(CurrentWifiBackend(WifiBackend::Iwd))
    }

    fn garuda_update(&self) -> Result<GarudaUpdateConfig, ProbeError> {
        self.garuda_update.clone()
    }

    fn module_blacklist(&self) -> Result<OwnBlacklist, ProbeError> {
        Ok(OwnBlacklist(KernelModule::new("wl").into_iter().collect()))
    }
}

impl UserConfigSource for FakeConfigs {
    fn states(&self, edits: &[UserConfigEdit]) -> Result<UserConfigStates, ProbeError> {
        Ok(UserConfigStates(
            edits
                .iter()
                .map(|edit| (edit.clone(), Toggle::On))
                .collect(),
        ))
    }
}

impl HostSource for FakeHost {
    fn user(&self) -> Result<UserName, ProbeError> {
        self.user.clone()
    }

    fn is_live_iso(&self) -> Result<bool, ProbeError> {
        self.live_iso.clone()
    }

    fn desktops(&self) -> Result<Vec<String>, ProbeError> {
        self.desktops.clone()
    }

    fn edition(&self) -> Result<Option<String>, ProbeError> {
        self.edition.clone()
    }

    fn is_reboot_pending(&self) -> Result<bool, ProbeError> {
        self.reboot_pending.clone()
    }
}

/// A GRUB system with Plymouth on real hardware.
pub struct FakeBoot;

impl BootSource for FakeBoot {
    fn grub(&self) -> Result<CurrentGrub, ProbeError> {
        Ok(CurrentGrub(GrubState::read("GRUB_TIMEOUT=7\n")))
    }

    fn plymouth(&self) -> Result<PlymouthState, ProbeError> {
        Ok(PlymouthState {
            themes: PlymouthTheme::new("bgrt").into_iter().collect(),
            current: PlymouthTheme::new("bgrt").ok(),
        })
    }

    fn virtual_machine(&self) -> Result<Machine, ProbeError> {
        Ok(Machine::Physical)
    }

    fn loader(&self) -> Result<BootLoader, ProbeError> {
        Ok(BootLoader::Grub)
    }

    fn kernel_cmdline(&self) -> Result<KernelCmdline, ProbeError> {
        Err(ProbeError::Unavailable)
    }
}

pub struct FakeModules(pub Result<ModuleFacts, ProbeError>);

impl ModuleSource for FakeModules {
    fn facts(&self) -> Result<ModuleFacts, ProbeError> {
        self.0.clone()
    }
}

pub struct FakeMerges;

impl MergeSource for FakeMerges {
    fn waiting(&self) -> Result<Vec<PathBuf>, ProbeError> {
        Ok(Vec::new())
    }
}

/// The route the helper gives the test user: accepted, unless a test
/// changes it.
pub struct FakeRoute(Result<(), fn() -> toolbox_exec::RouteProblemError>);

impl FakeRoute {
    pub const fn accepted() -> Self {
        Self(Ok(()))
    }
}

impl RouteSource for FakeRoute {
    fn route(&self) -> Result<(), toolbox_exec::RouteProblemError> {
        self.0.map_err(|problem| problem())
    }
}

pub fn sources(packages: FakePackages, host: FakeHost) -> Sources {
    Sources {
        packages: Arc::new(packages),
        kernels: Arc::new(FakeKernels {
            running: Ok(booted()),
        }),
        locales: Arc::new(FakeLocales(Ok(EnabledLocales::default()))),
        units: Arc::new(units()),
        accounts: Arc::new(FakeAccounts(Ok(accounts()))),
        host: Arc::new(host),
        settings: Arc::new(FakeSettings {
            dns: Ok(CurrentDns::Provider(DnsProvider::Quad9)),
            garuda_update: Ok(GarudaUpdateConfig::default()),
        }),
        boot: Arc::new(FakeBoot),
        user_configs: Arc::new(FakeConfigs),
        modules: Arc::new(FakeModules(Ok(ModuleFacts::default()))),
        merges: Arc::new(FakeMerges),
        route: Arc::new(FakeRoute::accepted()),
        configs: OfferedConfigs::default(),
    }
}

pub fn units() -> FakeUnits {
    FakeUnits {
        system: Ok(SystemUnitFiles {
            enabled: enabled(),
            masked: masked(),
            listed: listed(),
            limits: SystemMaskLimits::default(),
        }),
        user: Ok(UserUnitFiles {
            enabled: enabled_user(),
            masked: masked_user(),
            listed: ListedUserUnits(enabled_user().0),
            limits: UserMaskLimits::default(),
        }),
    }
}

pub fn listed() -> ListedUnits {
    ListedUnits(enabled().0.union(&masked().0).cloned().collect())
}
