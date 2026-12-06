//! Ports to the running system: one trait per source and the real adapters
//! behind them. [`probe_snapshot`] fills the parts of a
//! [`toolbox_state::Snapshot`] the domains compare with. Features take the
//! traits, so their tests run against fakes.
//!
//! Most adapters block, so the app runs them in `spawn_blocking`.

mod accounts;
mod app_icons;
mod aur_route;
mod boot;
mod bus;
mod command;
mod config_files;
pub mod diagnostics;
mod error;
mod facts;
mod file_chooser;
mod files;
mod fonts;
mod host;
mod kernels;
mod launch;
mod locales;
mod locks;
mod look_portal;
mod merges;
pub mod mirrors;
mod names;
mod network;
mod notify;
mod packages;
pub mod pkexec;
mod power;
mod probe;
mod repair;
mod settings;
pub mod skel;
mod status;
pub mod systemd;
#[cfg(test)]
mod test_support;
#[cfg(any(test, feature = "testing"))]
pub mod testing;
mod tty_agent;
mod units;
mod user_configs;

pub use accounts::{
    AccountSource, EtcAccounts, accounts as parse_accounts,
    available_shells as parse_available_shells, login_shells as parse_login_shells,
};
pub use app_icons::{AppIconSource, AppStreamIcons, file_url};
#[cfg(any(feature = "selftest", feature = "testing"))]
pub use aur_route::SampleRoute;
pub use aur_route::{RouteSource, SystemRoute};
pub use boot::{BootMenuSource, BootSource, MenuRead, SystemBoot, SystemBootMenu, grub_platform};
pub use bus::CallError;
pub use config_files::{
    ConfigFileSource, ConfigReadError, DryRunEditor, EditFolder, EditFolderError, Editing,
    HelperFetch, SystemConfigFiles, SystemEditor,
};
pub use diagnostics::{DiagnosticSource, HelperReads, SystemDiagnostics};
pub use error::{
    InvalidCause, MissingFactError, ProbeError, SourceError, Stop, Subject, ValueError,
};
pub use facts::{
    DiskSpace, FactSources, Facts, MachineSource, PackageCount, SystemMachine, probe_facts,
};
pub use file_chooser::{Chosen, FileChooser, PortalChooser};
pub use fonts::nerd_font_installed;
pub use host::{Host, HostRoots, HostSource, ProcessEnv, SystemHost};
pub use kernels::{Dkms, KernelSource, SystemKernels};
pub use launch::{ProgramRunner, RunError, SystemRunner};
pub use locales::{EtcLocales, LocaleSource};
pub use locks::{HelperLocks, LockError, LockSource};
pub use look_portal::{LookPortal, PortalSettings, Scheme, SystemLookPortal};
pub use merges::{MergePair, read_pair};
pub use network::{
    Cards, Checked, ConnectivityCheck, ModuleSource, NetworkActions, NetworkSource, SystemActions,
    SystemModules, SystemNetwork, connectivity, follow_property_changes, system_cards,
};
pub use notify::{DesktopNotifier, Notification, Notifier};
pub use packages::{
    Libalpm, OrphanSource, PackageIndexSource, PackageScan, PackageSource, SyncSource,
};
pub use power::{ShutdownLock, inhibit_shutdown, reboot};
pub use probe::{FailedProbes, Probe, ProbeIssue, Sources, probe_snapshot};
#[cfg(any(test, feature = "selftest"))]
pub use repair::DryRunRepair;
pub use repair::{RepairSource, SystemRepair};
pub use settings::{EtcSettings, SettingsSource};
#[cfg(any(test, feature = "selftest"))]
pub use status::FoundCopies;
#[cfg(any(feature = "selftest", feature = "testing"))]
pub use status::SampleAurOrders;
pub use status::{
    AurOrderSource, AurUpdateSource, Checkupdates, GarudaHealth, HealthIssue, HealthLevel,
    HealthSource, MergeSource, Pacdiff, PacmanLog, Paru, PendingUpdate, RecentLogSource, Status,
    StatusSources, UpdateLogSource, UpdateSource, merge_copies, probe_status,
};
pub use toolbox_exec::locate_editor;
pub use tty_agent::{AgentError, Pkttyagent, RunningAgent, TtyAgents};
pub use units::{FailedUnitSource, Systemctl, UnitSource};
pub use user_configs::{HomeConfigs, UserConfigSource};
