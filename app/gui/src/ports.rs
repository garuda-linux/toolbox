//! The ports the app gets at start: the real ones, or the stand-ins of a
//! dry run where a port would change the machine or leave it.

mod look;
mod samples;
#[cfg(test)]
mod tests;

use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use fluent_templates::LanguageIdentifier;
pub use look::look;
use tokio::runtime::Handle;
use toolbox_aur::Cache;
use toolbox_catalog::{ConfigFileCatalog, LoadProblem, SKEL_ROOT};
use toolbox_config::Paths;
use toolbox_core::{ChangeSet, RestoreError};
use toolbox_gui::boot::BootSetup;
use toolbox_gui::bootrepair::BootRepairSetup;
use toolbox_gui::catalogs::{Build, DATA_SOURCE, catalog_dir_from_env};
use toolbox_gui::command::CommandSender;
use toolbox_gui::configs::ConfigsSetup;
use toolbox_gui::desktop::icon_files::{Indexed, SystemIcons};
use toolbox_gui::launch::{DryRunLauncher, ProgramStarter, SystemLauncher};
use toolbox_gui::maintenance::MaintenanceSetup;
use toolbox_gui::network::NetworkSetup;
use toolbox_gui::packages::PackagesSetup;
use toolbox_gui::pages::home::HomeProblem;
use toolbox_gui::pictures::{FALLBACK_THEME, Pictures, SystemPictures};
use toolbox_gui::power::{DryRunPower, Logind, Power};
use toolbox_gui::reader::ReaderHandle;
use toolbox_gui::share::ShareLink;
use toolbox_gui::users::UsersSetup;
use toolbox_https::SystemClock;
use toolbox_news::{Feeds, News, NewsError, NewsSource};
use toolbox_plan::Toggle;
use toolbox_plan::protocol::Mode;
use toolbox_privatebin::{PrivateBinTransport, Transport};
use toolbox_services::address::{AddressSource, KdeGeoIp};
use toolbox_services::apply::{self, ApplyHandle, HelperLauncher, Launcher as _};
use toolbox_services::boot_menu::kept::Keeping;
use toolbox_services::diagnostics::{DiagnosticsLink, DryRunTransport};
use toolbox_services::dry_run::{DryRunActions, DryRunAddress, SampleMirrors};
use toolbox_services::queue::{self, Queue, Restored};
use toolbox_system::mirrors::{MirrorRanking, RateMirrors};
use toolbox_system::{
    ConfigFileSource, DiagnosticSource as _, DryRunEditor, EditFolder, Editing, HelperLocks,
    Libalpm, MergeSource, NetworkActions, PacmanLog, Paru, PortalChooser, Sources, StatusSources,
    SystemActions, SystemBootMenu, SystemConfigFiles, SystemDiagnostics, SystemEditor,
    SystemNetwork, SystemRepair, SystemRoute,
};

const SELF_TEST_CONFIGS: &str = "GARUDA_TOOLBOX_SELFTEST_CONFIGS";

pub struct HelperServices {
    pub apply: ApplyHandle,
    pub diagnostics: DiagnosticsLink,
    pub output_share: ShareLink,
    pub boot: BootSetup,
    pub users: UsersSetup,
    pub configs: ConfigsSetup,
    pub mode: Mode,
}

/// What restarts the machine and starts the installer. A dry run touches
/// neither, so its self-test can press every button. A started program
/// that fails tells of it through `commands`.
pub fn machine(
    handle: &Handle,
    mode: Mode,
    commands: CommandSender,
    ctx: &egui::Context,
) -> (Arc<dyn Power>, Arc<dyn ProgramStarter>) {
    let Some(real) = mode.real_run() else {
        return (Arc::new(DryRunPower), Arc::new(DryRunLauncher));
    };

    (
        Arc::new(Logind::new(handle.clone(), real)),
        Arc::new(SystemLauncher::new(
            handle.clone(),
            commands,
            ctx.clone(),
            real,
        )),
    )
}

/// A dry run plans the placeholder list, so no mirror is asked.
pub fn maintenance(handle: &Handle, mode: Mode) -> MaintenanceSetup {
    let mirrors: Arc<dyn MirrorRanking> = match mode.real_run() {
        Some(real) => Arc::new(RateMirrors::system(real)),
        None => Arc::new(SampleMirrors),
    };

    let configs = self_test_configs(|key| std::env::var_os(key), DATA_SOURCE);
    let (home, skel_root) = reset_folders(configs, Paths::from_process().home());

    MaintenanceSetup {
        runtime: handle.clone(),
        mirrors,
        home,
        skel_root,
    }
}

/// The home and the skel folder of a settings reset, the self-test's own
/// in its `configs`.
fn reset_folders(configs: Option<PathBuf>, home: &Path) -> (PathBuf, PathBuf) {
    configs.map_or_else(
        || (home.to_path_buf(), PathBuf::from(SKEL_ROOT)),
        |dir| (dir.join("home"), dir.join("root/etc/skel")),
    )
}

/// `language` is the one the window shows, for the reason logind gives while a
/// plan runs.
pub fn helper_services(
    handle: &Handle,
    ctx: &egui::Context,
    language: LanguageIdentifier,
) -> HelperServices {
    let run_lock = Paths::from_process().run_lock_file();
    let launcher = HelperLauncher::from_process(language).with_run_lock(run_lock);
    let launcher = Arc::new(launcher);
    let mode = launcher.mode();
    let apply_launcher: Arc<dyn apply::Launcher> = Arc::<HelperLauncher>::clone(&launcher);
    let wake = toolbox_gui::waking::repaint(ctx.clone());
    let apply = apply::spawn(handle, wake.clone(), apply_launcher);

    // The collectors read the real system in a dry run too: they change
    // nothing. Only the upload goes nowhere then.
    let transport: Arc<dyn Transport> = match mode.real_run() {
        Some(real) => Arc::new(PrivateBinTransport::new(real)),
        None => Arc::new(DryRunTransport),
    };

    let source = Arc::new(SystemDiagnostics::system(Arc::<HelperLauncher>::clone(
        &launcher,
    )));

    // A few short files, read once before the first frame.
    let known = source.known();
    let output_share =
        toolbox_gui::share::spawn(handle, wake.clone(), Arc::clone(&transport), known);

    let diagnostics = toolbox_services::diagnostics::spawn(
        handle,
        wake,
        source,
        transport,
        Arc::new(SystemClock),
    );

    let users = UsersSetup {
        runtime: handle.clone(),
        locks: Arc::new(HelperLocks(Arc::<HelperLauncher>::clone(&launcher))),
    };

    let configs = configs(handle, Arc::<HelperLauncher>::clone(&launcher), mode);

    let boot = BootSetup {
        runtime: handle.clone(),
        menu: Arc::new(Keeping::new(SystemBootMenu::system(launcher))),
        chooser: Arc::new(PortalChooser::new(handle.clone())),
    };

    HelperServices {
        apply,
        diagnostics,
        output_share,
        boot,
        users,
        configs,
        mode,
    }
}

/// The page reads the real machine in a dry run too. Only the radio
/// switches and the address request are stand-ins then.
pub fn network(handle: &Handle, mode: Mode) -> NetworkSetup {
    let real = mode.real_run();
    let actions: Arc<dyn NetworkActions> = match real {
        Some(real) => Arc::new(SystemActions::system(real)),
        None => Arc::new(DryRunActions),
    };

    let address: Arc<dyn AddressSource> = match real {
        Some(real) => Arc::new(KdeGeoIp::new(real)),
        None => Arc::new(DryRunAddress),
    };

    NetworkSetup {
        runtime: handle.clone(),
        source: Arc::new(SystemNetwork::system()),
        actions,
        address,
    }
}

/// The look may never change, as without a session bus, so the pictures
/// start from the fallback theme.
pub fn pictures(ctx: &egui::Context, theme: Arc<Indexed<SystemIcons>>) -> Pictures {
    let pictures = Pictures::spawn(ctx.clone(), SystemPictures::system(theme));
    pictures.set_theme(FALLBACK_THEME);
    pictures
}

/// The Config Files page reads the real system, or the self-test's own
/// catalog and files when `GARUDA_TOOLBOX_SELFTEST_CONFIGS` names them.
/// Its copies live in the user's runtime or cache folder, and
/// `$VISUAL` and `$EDITOR` only pick one of the editors the app knows. A
/// dry run starts no editor and opens no app.
fn configs(handle: &Handle, launcher: Arc<HelperLauncher>, mode: Mode) -> ConfigsSetup {
    let variable = |name: &str| std::env::var(name).ok().filter(|value| !value.is_empty());
    let (source, dir): (Arc<dyn ConfigFileSource>, PathBuf) =
        match self_test_configs(|key| std::env::var_os(key), DATA_SOURCE) {
            Some(dir) => {
                tracing::info!("the config files of the self-test in {}", dir.display());
                let files = SystemConfigFiles::new(dir.join("root"), dir.join("home"), launcher);
                (Arc::new(files), dir)
            }
            None => (
                Arc::new(SystemConfigFiles::system(launcher)),
                catalog_dir_from_env(),
            ),
        };

    let editing: Arc<dyn Editing> = match mode.real_run() {
        Some(real) => Arc::new(SystemEditor::new(real)),
        None => Arc::new(DryRunEditor),
    };

    ConfigsSetup {
        runtime: handle.clone(),
        source,
        catalog: ConfigFileCatalog::load(&dir)
            .inspect_err(|error| tracing::warn!("the config files are unavailable: {error}"))
            .map_err(|error| LoadProblem::from(&error)),
        copies: EditFolder::from_env(
            |key| std::env::var_os(key),
            Paths::from_process().cache_dir().as_deref(),
        ),
        editing,
        visual: variable("VISUAL"),
        editor: variable("EDITOR"),
        mode,
    }
}

/// The self-test's folder of config files. A release never reads it, so
/// no variable points the page at other files than the system's.
fn self_test_configs(lookup: impl Fn(&str) -> Option<OsString>, build: Build) -> Option<PathBuf> {
    lookup(SELF_TEST_CONFIGS)
        .filter(|_| build == Build::Development)
        .map(PathBuf::from)
}

/// A self-test build with its own config files finds the copies to merge
/// among them, as the Home dialog reads them there.
fn self_test_merges(
    lookup: impl Fn(&str) -> Option<OsString>,
    build: Build,
) -> Option<Arc<dyn MergeSource>> {
    samples::merges(self_test_configs(lookup, build)?.join("root"))
}

/// The sample of a self-test build's dry run, `None` for any other run.
fn sampled<T>(mode: Mode, answer: fn() -> Option<Arc<T>>) -> Option<Arc<T>>
where
    T: ?Sized,
{
    mode.is_dry_run().then(answer).flatten()
}

pub fn status_sources() -> StatusSources {
    let sources = StatusSources::system();

    match self_test_merges(|key| std::env::var_os(key), DATA_SOURCE) {
        Some(merges) => StatusSources { merges, ..sources },
        None => sources,
    }
}

/// The snapshot must see the copies the Home card shows, or a queued merge
/// of one counts as already done.
pub fn snapshot_sources(mode: Mode) -> Sources {
    let sources = snapshot_sources_with(|key| std::env::var_os(key), DATA_SOURCE);

    // The route the AUR orders are read with, so the snapshot and the reads agree.
    match sampled(mode, samples::route) {
        Some(route) => Sources { route, ..sources },
        None => sources,
    }
}

fn snapshot_sources_with(lookup: impl Fn(&str) -> Option<OsString>, build: Build) -> Sources {
    let sources = Sources::system();

    match self_test_merges(lookup, build) {
        Some(merges) => Sources { merges, ..sources },
        None => sources,
    }
}

/// The disks of the machine, or a sample machine in a self-test build's
/// dry run, whose page must neither depend on the disks it runs on nor
/// show them. Reading them writes nothing, so a release's dry run reads
/// them too.
pub fn repair(handle: &Handle, mode: Mode, forced: Toggle) -> BootRepairSetup {
    let source = sampled(mode, samples::repair).unwrap_or_else(|| Arc::new(SystemRepair::system()));

    BootRepairSetup {
        runtime: handle.clone(),
        source,
        forced,
    }
}

/// The page reads libalpm and pacman's log, which change nothing, so a
/// dry run reads the real machine too. The AUR is a download, which a
/// self-test build's dry run answers with a sample.
pub fn packages(handle: &Handle, mode: Mode) -> PackagesSetup {
    let aur = sampled(mode, samples::aur)
        .unwrap_or_else(|| Arc::new(Cache::system(Paths::from_process().aur_dir())));

    // paru only reads an order, so a dry run asks it too. A self-test build
    // answers with the captured orders.
    let orders = sampled(mode, samples::aur_orders).unwrap_or_else(|| Arc::new(Paru::new()));
    let route = sampled(mode, samples::route).unwrap_or_else(|| Arc::new(SystemRoute::system()));

    PackagesSetup {
        runtime: handle.clone(),
        source: Arc::new(Libalpm::system()),
        log: Arc::new(PacmanLog::system()),
        aur,
        orders,
        route,
    }
}

/// Garuda's and Arch's news. They are a download, which a self-test
/// build's dry run answers with a sample.
fn news(mode: Mode) -> Arc<dyn NewsSource> {
    sampled(mode, samples::news)
        .unwrap_or_else(|| Arc::new(Feeds::system(&Paths::from_process().news_dir())))
}

/// The news, read once at start and on Read again. The cache decides
/// whether that asks the sites.
pub fn news_reader(
    handle: &Handle,
    ctx: &egui::Context,
    mode: Mode,
) -> ReaderHandle<News, NewsError> {
    let source = news(mode);
    toolbox_gui::reader::spawn_fallible(
        handle,
        toolbox_gui::waking::repaint(ctx.clone()),
        "the news",
        move || source.news(),
    )
}

/// The queue restored from `file`, written there after every change, and
/// what Home tells of it. A failed write wakes the window, which tells of
/// it. While `queue apply` runs in a terminal the file is that run's, so
/// the window keeps a queue of its own in memory until the run ends.
/// Without a `file` the queue stays in memory and no writer starts.
pub fn kept_queue(
    changes: ChangeSet,
    problems: &[RestoreError],
    file: Option<PathBuf>,
    handle: &Handle,
    ctx: &egui::Context,
) -> (Queue, Option<HomeProblem>) {
    let wake = toolbox_gui::waking::repaint(ctx.clone());
    let Some(file) = file else {
        tracing::error!("no folder for the queued changes: set HOME or XDG_STATE_HOME");
        return (Queue::in_memory(ChangeSet::default()), None);
    };
    if queue::applied_elsewhere(&file) {
        tracing::warn!("queue apply runs in a terminal, the queue comes back once it ends");
        let queue = Queue::held(file, handle, wake);
        return (queue, Some(HomeProblem::QueueHeld));
    }

    let queue = Queue::with_file(changes, file, handle, wake, Restored::of(problems));

    (queue, HomeProblem::of_queue(problems))
}
