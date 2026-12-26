//! The system the readers answer with when a test gives none, from the Lima VM captures.

use core::sync::atomic::AtomicBool;
use core::time::Duration;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use egui_kittest::{Harness, HarnessBuilder};
use futures_lite::future::Boxed;
use toolbox_catalog::Check;
use toolbox_gui::boot::BootSetup;
use toolbox_gui::news::SampleNews;
use toolbox_gui::units::{self, UnitList, UnitLister};
use toolbox_gui::users::UsersSetup;
use toolbox_gui::{App, HomeReaders, PagePorts, Setup, SystemPorts, reader, snapshot};
use toolbox_news::NewsSource as _;
use toolbox_plan::{
    DnsProvider, GarudaUpdateFlag, GrubMenu, GrubPlatform, GrubState, LocaleEntry, LocaleName,
    PackageName, Toggle, UnitScope, UserName, WifiBackend,
};
use toolbox_services::catalogs::Catalogs;
use toolbox_services::dkms::{Dkms, DkmsError};
use toolbox_state::Snapshot;
use toolbox_state::accounts::CurrentUser;
use toolbox_state::boot::CurrentGrub;
use toolbox_state::kernels::parse_status;
use toolbox_state::locales::{
    CurrentSystemLocale, EnabledLocales, SupportedLocales, parse_supported,
};
use toolbox_state::parts::{
    AvailableShells, CurrentShells, EnabledUnits, EnabledUserUnits, InstalledPackages, MaskedUnits,
    MaskedUserUnits, OfferedConfigs, OwnBlacklist, SyncPackages, SystemMaskLimits,
    UserConfigStates, UserMaskLimits,
};
use toolbox_state::settings::{CurrentDns, CurrentWifiBackend, GarudaUpdateConfig, HblockState};
use toolbox_system::{
    BootMenuSource, CallError, Chosen, FileChooser, Host, LockError, LockSource, MenuRead,
    parse_accounts, parse_available_shells, parse_login_shells,
};

use crate::common::{launch_with, packages, shared_runtime};
use crate::system::step_until;

const PASSWD: &str = toolbox_plan::testing::accounts::PASSWD;
const GROUP: &str = toolbox_plan::testing::accounts::GROUP;
const SHELLS: &str = toolbox_exec::testing::accounts::SHELLS;
const LOCALE_GEN: &str = toolbox_plan::testing::locales::LOCALE_GEN;
const LOCALE_CONF: &str = toolbox_plan::testing::locales::LOCALE_CONF;
const SUPPORTED: &str = toolbox_plan::testing::locales::SUPPORTED;
const LIMA_DEFAULT_GRUB: &str = toolbox_plan::testing::grub::LIMA_DEFAULT_GRUB;
const LIMA_GRUB_CFG: &str = toolbox_plan::testing::grub::LIMA_GRUB_CFG;
const INSTALLED_DKMS: &str = toolbox_state::testing::kernels::dkms::INSTALLED_STDOUT;

/// The Lima VM's units, read through the probe's own parse of its replies.
struct CapturedUnits;

impl UnitLister for CapturedUnits {
    fn list(&self, scope: UnitScope) -> Boxed<UnitList> {
        let listed = match scope {
            UnitScope::System => Ok(Arc::new(
                toolbox_system::testing::systemd::captured_unit_infos()
                    .expect("the captured units"),
            )),
            UnitScope::User => Err(CallError::Unavailable),
        };

        Box::pin(core::future::ready(listed))
    }
}

/// The lock flags are left out, so no account shows as locked.
struct NoLocks;

impl LockSource for NoLocks {
    fn locks(&self, _cancel: &Arc<AtomicBool>) -> Result<BTreeMap<UserName, Toggle>, LockError> {
        Ok(BTreeMap::new())
    }
}

/// The Lima VM's GRUB menu, as the Boot options page reads it.
struct LimaMenu;

impl BootMenuSource for LimaMenu {
    fn menu(&self, _cancel: &Arc<AtomicBool>) -> MenuRead {
        MenuRead::Known(GrubMenu::for_platform(LIMA_GRUB_CFG, GrubPlatform::Efi))
    }
}

/// The dialog closes at once, so no picture waits for a file.
struct NoChooser;

impl FileChooser for NoChooser {
    fn choose(&self, _title: &str, _filter: &str, _globs: &[&str]) -> Chosen {
        Chosen::Cancelled
    }
}

/// Returns once every read has landed, as the readers answer on threads
/// of their own and a loaded machine answers after `run` gave up.
pub fn launch_covered(builder: HarnessBuilder<App>, setup: Setup) -> Harness<'static, App> {
    let mut harness = launch_with(builder, setup, covered);
    step_until(&mut harness, "every read", |harness| {
        !harness.state().awaits_reads()
    });
    toolbox_gui_kit::testing::forget_rows(&harness.ctx);
    harness.run();

    harness
}

/// The readers of the pages the other tests give none: status, facts,
/// news, dkms, units, users, boot and config files.
fn covered(mut setup: Setup, ctx: &egui::Context) -> Setup {
    let handle = shared_runtime().handle();
    let repaint = || toolbox_gui::waking::repaint(ctx.clone());
    let user = UserName::new("user").expect("a user name");
    setup.system.snapshot = Some(sample_reader(ctx, &setup.catalogs, Some(user)));

    Setup {
        home: HomeReaders {
            status: Some(reader::spawn(
                handle,
                repaint(),
                "status",
                crate::home::quiet,
            )),
            facts: Some(reader::spawn(
                handle,
                repaint(),
                "facts",
                crate::home::quiet_facts,
            )),
            news: Some(reader::spawn_fallible(handle, repaint(), "news", || {
                SampleNews.news()
            })),
            ..setup.home
        },
        system: SystemPorts {
            dkms: Some(reader::spawn_fallible(handle, repaint(), "dkms", || {
                Ok::<_, DkmsError>(Dkms::Modules(parse_status(INSTALLED_DKMS)))
            })),
            units: Some(units::spawn(
                handle,
                repaint(),
                Arc::new(CapturedUnits),
                Duration::ZERO,
            )),
            ..setup.system
        },
        pages: PagePorts {
            users: Some(UsersSetup {
                runtime: handle.clone(),
                locks: Arc::new(NoLocks),
            }),
            boot: Some(BootSetup {
                runtime: handle.clone(),
                menu: Arc::new(LimaMenu),
                chooser: Arc::new(NoChooser),
            }),
            configs: Some(crate::configs::read_only(handle)),
            ..setup.pages
        },
        ..setup
    }
}

/// The packages of every toggle in the catalogs. The sync databases offer
/// them all, so the toggle pages keep every row.
fn catalog_packages(catalogs: &Catalogs) -> BTreeSet<PackageName> {
    let mut names = BTreeSet::new();
    for toggles in [
        &catalogs.components,
        &catalogs.gaming,
        &catalogs.settings,
        &catalogs.setup,
    ] {
        let Ok(catalog) = &toggles.catalog else {
            continue;
        };

        for entry in catalog.entries() {
            if let Check::Package(name) = entry.check() {
                names.insert(name.clone());
            }
        }
    }

    names
}

/// The Lima VM as the probe reads it, with Steam and the kernels of
/// [`crate::kernels::system`] installed and no unit enabled. Parts without
/// a capture take the values the probe gives them.
pub fn sample_reader(
    ctx: &egui::Context,
    catalogs: &Catalogs,
    host_user: Option<UserName>,
) -> snapshot::SnapshotHandle {
    let synced = catalog_packages(catalogs);
    let configs = catalogs.configs();

    snapshot::spawn(
        shared_runtime().handle(),
        toolbox_gui::waking::repaint(ctx.clone()),
        move || {
            (
                sample_system(&synced, &configs, host_user.clone()),
                Vec::new(),
            )
        },
    )
}

fn sample_system(
    synced: &BTreeSet<PackageName>,
    configs: &OfferedConfigs,
    host_user: Option<UserName>,
) -> Snapshot {
    let user = UserName::new("user").expect("a user name");
    let mut snapshot = crate::kernels::system(true);
    snapshot.insert(InstalledPackages(packages(&[
        "steam",
        "linux",
        "linux-headers",
        "linux-lts",
    ])));
    snapshot.insert(SyncPackages(synced.clone()));
    snapshot.insert(EnabledUnits(BTreeSet::new()));
    snapshot.insert(EnabledUserUnits(BTreeSet::new()));
    snapshot.insert(MaskedUnits(BTreeSet::new()));
    snapshot.insert(MaskedUserUnits(BTreeSet::new()));
    snapshot.insert(OwnBlacklist(BTreeSet::new()));
    snapshot.insert(SystemMaskLimits::default());
    snapshot.insert(UserMaskLimits::default());
    snapshot.insert(configs.clone());
    snapshot.insert(UserConfigStates(
        configs
            .edits()
            .into_iter()
            .map(|edit| (edit, Toggle::Off))
            .collect(),
    ));
    snapshot.insert(Host {
        user: host_user,
        ..Host::default()
    });
    snapshot.insert(CurrentUser(user));
    snapshot.insert(parse_accounts(PASSWD, GROUP));
    snapshot.insert(CurrentShells(parse_login_shells(PASSWD)));
    snapshot.insert(AvailableShells(parse_available_shells(SHELLS)));
    snapshot.insert(SupportedLocales(parse_supported(SUPPORTED)));
    snapshot.insert(EnabledLocales(LocaleEntry::enabled_in(LOCALE_GEN)));
    snapshot.insert(CurrentSystemLocale(system_locale(LOCALE_CONF)));
    snapshot.insert(CurrentGrub(GrubState::read(LIMA_DEFAULT_GRUB)));
    snapshot.insert(CurrentDns::Provider(DnsProvider::Default));
    snapshot.insert(CurrentWifiBackend(WifiBackend::WpaSupplicant));
    snapshot.insert(HblockState(Toggle::Off));
    snapshot.insert(GarudaUpdateConfig(BTreeSet::from([
        GarudaUpdateFlag::UpdateAur,
    ])));
    snapshot
}

fn system_locale(conf: &str) -> Option<LocaleName> {
    conf.lines()
        .find_map(|line| line.strip_prefix("LANG="))
        .and_then(|name| LocaleName::new(name).ok())
}
