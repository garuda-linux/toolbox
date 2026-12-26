//! `garuda-toolbox`: maintain and configure an Arch based system.

mod ports;
mod run_error;
mod start;

use core::convert::Infallible;
use core::panic::AssertUnwindSafe;
use core::time::Duration;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::sync::Arc;

use eframe::CreationContext;
use tokio::runtime::Handle;
use toolbox_cli::Exit;
use toolbox_cli::args::Cli;
use toolbox_commands::Early;
use toolbox_commands::window::{self, Opening, opening};
use toolbox_config::{Paths, Settings};
use toolbox_core::{ChangeSet, RestoreError};
use toolbox_gui::catalogs::{Catalogs, catalog_dir_from_env};
use toolbox_gui::desktop::files::DesktopFiles;
use toolbox_gui::desktop::follow::CatalogApps;
use toolbox_gui::desktop::icon_files::{Indexed, SystemIcons, app_index};
use toolbox_gui::desktop::{self, follow};
use toolbox_gui::instance::{Single, claim};
use toolbox_gui::pages::home::HomeProblem;
use toolbox_gui::reader::ReaderHandle;
use toolbox_gui::units::{self, Systemd, UnitsHandle};
use toolbox_gui::window_state::{self, WindowState};
use toolbox_gui::{App, Setup, i18n, panics, reader, snapshot, system_files};
use toolbox_gui_kit::desktop::family::Family;
use toolbox_log::subscriber;
use toolbox_plan::Toggle;
use toolbox_plan::protocol::Mode;
use toolbox_services::dkms::{Dkms as DkmsAnswer, DkmsError, dkms_answer};
use toolbox_services::page::PageId;
use toolbox_services::programs::Programs;
use toolbox_services::{log_folder, queue};
use toolbox_system::systemd::{SystemUnitSignals, UnitSignals};
use toolbox_system::{
    DesktopNotifier, Dkms, FactSources, Facts, Status, SystemLookPortal, probe_facts,
    probe_snapshot, probe_status,
};
use tracing::level_filters::LevelFilter;

use self::ports::{
    helper_services, kept_queue, machine, maintenance, network, news_reader, packages, pictures,
    repair,
};
use self::run_error::RunError;
use self::start::{load_settings, preferences, profiler, skips_autostart};

/// The Wayland `app_id`, the desktop file's name and eframe's storage folder.
const APP_ID: &str = "garuda-toolbox";
/// The log file is `<log folder>/<PROGRAM>.log`.
const PROGRAM: &str = "garuda-toolbox";
const SHUTDOWN_LIMIT: Duration = Duration::from_secs(2);

struct Start {
    handle: Handle,
    family: Family,
    /// The queue restored from `changes.json` and what did not come back,
    /// written there again once the window can tell of a failed write.
    saved: (ChangeSet, Vec<RestoreError>),
    /// `None` without an absolute `HOME` or `XDG_STATE_HOME`.
    changes_file: Option<PathBuf>,
    catalogs: Catalogs,
    desktops: Vec<String>,
    settings: (Settings, Option<HomeProblem>),
    paths: Paths,
    /// `--boot-repair`: Boot Repair shows on an installed system too.
    boot_repair: Toggle,
    /// The command bus and where later starts arrive, made before the
    /// window so a start that comes meanwhile is kept.
    instance: Single,
    /// The page a start option opens: `--setup-assistant`.
    open: Option<PageId>,
    /// The window's state from `state.json`, `None` without the file.
    state: Option<WindowState>,
}

struct Readers {
    dkms: ReaderHandle<DkmsAnswer, DkmsError>,
    status: ReaderHandle<Status, Infallible>,
    facts: ReaderHandle<Facts, Infallible>,
    programs: ReaderHandle<Programs, Infallible>,
    units: UnitsHandle,
}

type Created = Result<Box<dyn eframe::App>, Box<dyn core::error::Error + Send + Sync>>;

fn main() -> ExitCode {
    if let Some(exit) = toolbox_commands::complete() {
        return exit.into();
    }

    let parsed = toolbox_cli::command()
        .try_get_matches()
        .and_then(|matches| Cli::try_from_matches(&matches));

    let cli = match parsed {
        Ok(cli) => cli,
        Err(error) => return toolbox_commands::parse_failed(error).into(),
    };

    let options = toolbox_commands::Options::from(&cli);
    let early = Early::new(cli.command.as_ref(), options);

    let root = rustix::process::geteuid().is_root();
    if let Err(refusal) = window::who(root, |key| std::env::var_os(key)) {
        return early.refuse(&refusal.to_string(), Exit::Failure).into();
    }

    // Before anything logs: the subscriber is also the `log` logger, which
    // only the first to ask becomes. A command logs as fully as the window,
    // but to the file alone: its own output says what the user must see.
    subscriber::init(
        LevelFilter::INFO,
        std::env::var_os(subscriber::ENV).as_deref(),
        profiler(),
    );
    if cli.command.is_some() {
        toolbox_log::quiet_terminal();
        toolbox_log::report_to(move |problem| early.log_problem(problem));
    }

    let paths = Paths::from_process();
    panics::log_panics(paths.crash_file());
    if cli.command.is_some() {
        // The window reads its settings later, a command has no later.
        load_settings(&paths);
    }

    if let Err(problem) = toolbox_log::open_file(log_folder::log_dir(&paths).as_deref(), PROGRAM) {
        early.warn(&problem.to_string());
    }

    if let Some(command) = cli.command {
        return toolbox_commands::main(command, options).into();
    }

    let opening = match opening(&cli.window) {
        Ok(_) if skips_autostart(&cli.window) => return ExitCode::SUCCESS,
        Ok(opening) => opening,
        Err(error) => return toolbox_commands::refused_start(&error).into(),
    };

    match run(&paths, opening, Toggle::from_on(cli.window.boot_repair)) {
        Ok(()) => toolbox_gui::restart::finish(),
        Err(error) => refuse(&error.to_string(), error.exit()),
    }
}

fn run(paths: &Paths, opening: Opening, boot_repair: Toggle) -> Result<(), RunError> {
    let runtime = tokio::runtime::Builder::new_multi_thread()
        .thread_name("toolbox-worker")
        .enable_all()
        .build()
        .map_err(RunError::Runtime)?;

    let Some((instance, held)) = claim(&runtime, opening) else {
        return Ok(());
    };

    window::display(|key| std::env::var_os(key)).map_err(RunError::NoDisplay)?;

    let catalog = catalog_dir_from_env();

    if !catalog.is_dir() {
        tracing::error!("the catalog folder {} is missing", catalog.display());
        return toolbox_gui::missing::run(APP_ID, catalog).map_err(RunError::Window);
    }

    let handle = runtime.handle().clone();

    // The guide is parsed here, so its first open does not stall a frame.
    drop(handle.spawn_blocking(|| {
        toolbox_guide::embedded();
    }));
    let current_desktop = std::env::var("XDG_CURRENT_DESKTOP").unwrap_or_default();

    // Restored before the system is known. The queue meets the first
    // snapshot once the service read it.
    let changes_file = paths.staged_changes_file();
    let settings = load_settings(paths);

    let start = Start {
        family: current_desktop.parse().unwrap_or_default(),
        saved: changes_file
            .as_deref()
            .map(|file| queue::read(file, &toolbox_state::Snapshot::default()))
            .unwrap_or_default(),
        changes_file,
        catalogs: Catalogs::load(&catalog),
        desktops: toolbox_services::desktop::desktops(&current_desktop),
        handle,
        settings,
        paths: paths.clone(),
        boot_repair,
        open: opening.open.map(|open| open.page),
        state: paths
            .window_state_file()
            .as_deref()
            .and_then(window_state::read),
        instance,
    };

    let options = start::native_options(APP_ID);

    // toolbox-lint: allow(catch-unwind) It only bounds the shutdown, as a dropped runtime waits for its blocking tasks without a limit. The panic goes on below.
    let ran = std::panic::catch_unwind(AssertUnwindSafe(move || {
        eframe::run_native(
            "Garuda Toolbox",
            options,
            Box::new(move |cc| create(cc, start)),
        )
    }));

    // The window wrote the queue on close, a write the task had begun
    // still gets its moment. The bus name goes first, while its runtime runs.
    drop(held);
    runtime.shutdown_timeout(SHUTDOWN_LIMIT);
    ran.unwrap_or_else(|panic| std::panic::resume_unwind(panic))
        .map_err(RunError::Window)
}

/// The snapshot's reader. Its sources include the files the catalogs edit.
fn system_snapshot(
    handle: &Handle,
    ctx: &egui::Context,
    catalogs: &Catalogs,
    mode: Mode,
) -> snapshot::SnapshotHandle {
    let sources = ports::snapshot_sources(mode).with_configs(catalogs.configs());

    let wake = toolbox_gui::waking::repaint(ctx.clone());
    snapshot::spawn(handle, wake, move || probe_snapshot(&sources))
}

/// Starts the services that need the window's context, then the app.
#[cfg_attr(
    not(feature = "selftest"),
    expect(clippy::unnecessary_wraps, reason = "only the self-test can fail here")
)]
#[expect(
    clippy::too_many_lines,
    reason = "one line per service the window starts with"
)]
fn create(cc: &CreationContext<'_>, start: Start) -> Created {
    let Start {
        handle,
        family,
        saved,
        changes_file,
        catalogs,
        desktops,
        settings: (settings, settings_problem),
        paths,
        boot_repair,
        open,
        state,
        instance,
    } = start;

    let mut preferences = preferences(&paths, settings, &cc.egui_ctx);
    start::follow_window(cc, &mut preferences);

    let system_language = i18n::language_from_env(|key| std::env::var_os(key));
    let shown = i18n::shown(
        preferences.settings.general.language.as_ref(),
        &system_language,
    );

    let helper = helper_services(&handle, &cc.egui_ctx, shown);
    let mode = helper.mode;

    let readers = readers(&handle, &cc.egui_ctx, &preferences.settings);
    let commands = instance.commands.sender.clone();
    let (power, starter) = machine(&handle, mode, commands, &cc.egui_ctx);
    let (desktop_look, app_pictures) = look(&handle, &cc.egui_ctx, family, &catalogs);
    #[cfg(feature = "selftest")]
    toolbox_gui::selftest::install_from_env(&cc.egui_ctx, changes_file.as_deref())?;

    let homeless = changes_file.is_none();
    let (queue, queue_problem) = kept_queue(saved, changes_file, &handle, &cc.egui_ctx);
    let setup = Setup {
        look: Some(desktop_look),
        system_language,
        queue,
        queue_problem: queue_problem.or(settings_problem),
        homeless,
        apply: Some(helper.apply),
        notifier: Some(Arc::new(DesktopNotifier::new(handle.clone()))),
        snapshot: Some(system_snapshot(&handle, &cc.egui_ctx, &catalogs, mode)),
        system_files: Some(system_files::spawn(
            &handle,
            toolbox_gui::waking::repaint(cc.egui_ctx.clone()),
            Path::new("/"),
        )),
        dkms: Some(readers.dkms),
        status: Some(readers.status),
        facts: Some(readers.facts),
        news: Some(news_reader(&handle, &cc.egui_ctx, mode)),
        programs: Some(readers.programs),
        units: Some(readers.units),
        pictures: Some(pictures(&cc.egui_ctx, app_pictures)),
        power: Some(power),
        launcher: Some(starter),
        maintenance: Some(maintenance(&handle, mode)),
        menu_bar: Some(toolbox_gui::appmenu::on_session_bus(handle.clone())),
        network: Some(network(&handle, mode)),
        packages: Some(packages(&handle, mode)),
        users: Some(helper.users),
        configs: Some(helper.configs),
        boot_repair: Some(repair(&handle, mode, boot_repair)),
        open,
        state,
        commands: Some(instance.commands),
        arrivals: instance.arrivals,
        diagnostics: Some(helper.diagnostics),
        output_share: Some(helper.output_share),
        boot: Some(helper.boot),
        catalogs,
        desktops,
        version: env!("CARGO_PKG_VERSION"),
        mode,
        preferences,
    };

    Ok(Box::new(App::new(cc, setup)))
}

/// The slow reads besides the snapshot. The status checks again on the
/// period the settings name.
fn readers(handle: &Handle, ctx: &egui::Context, settings: &Settings) -> Readers {
    let repaint = || toolbox_gui::waking::repaint(ctx.clone());
    let program = Dkms::system();
    let status = reader::spawn(handle, repaint(), "the status", || {
        probe_status(&ports::status_sources())
    });

    status.every(settings.status.refresh().period());

    // One set of sources, so libalpm unpacks the sync databases once.
    let fact_sources = FactSources::system();
    let facts = reader::spawn(handle, repaint(), "the facts", move || {
        probe_facts(&fact_sources)
    });

    let units = units::spawn(handle, repaint(), Arc::new(Systemd), units::SETTLE);

    let signals: Arc<dyn UnitSignals> = Arc::new(SystemUnitSignals);
    units::watch::spawn(handle, &units.requests(), &signals);

    Readers {
        dkms: reader::spawn_fallible(handle, repaint(), "dkms", move || {
            dkms_answer(program.status())
        }),
        status,
        facts,
        programs: reader::spawn(handle, repaint(), "the programs", Programs::check),
        units,
    }
}

fn refuse(message: &str, exit: Exit) -> ExitCode {
    // The log may not exist yet, so the error line is the place to look,
    // and the log line would only say it twice there.
    toolbox_log::quiet_terminal();
    window::refuse(message, exit).into()
}

/// The look the desktop sets, and the app pictures' lookup, which the
/// catalogs' apps and the rows that ask as they show share.
fn look(
    handle: &Handle,
    ctx: &egui::Context,
    family: Family,
    catalogs: &Catalogs,
) -> (
    tokio::sync::watch::Receiver<desktop::DesktopLook>,
    Arc<Indexed<SystemIcons>>,
) {
    let files = DesktopFiles::from_process();
    let pictures = app_index(files.icon_folders());
    let look = follow::spawn(
        handle,
        ctx.clone(),
        family,
        (files, Arc::new(SystemLookPortal::default())),
        CatalogApps {
            names: catalogs.app_icon_names().into(),
            pictures: Arc::clone(&pictures),
        },
    );

    (look, pictures)
}
