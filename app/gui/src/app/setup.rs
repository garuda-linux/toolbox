use std::sync::Arc;

use eframe::CreationContext;
use fluent_templates::LanguageIdentifier;
use tokio::sync::watch;
use toolbox_core::ChangeSet;
use toolbox_plan::protocol::Mode;
use toolbox_services::dkms::{Dkms, DkmsError};
use toolbox_system::Notifier;

use super::PreferencesSetup;
use crate::apply::ApplyHandle;
use crate::appmenu::StartMenuBar;
use crate::boot::BootSetup;
use crate::bootrepair::BootRepairSetup;
use crate::catalogs::Catalogs;
use crate::command::CommandBus;
use crate::configs::ConfigsSetup;
use crate::desktop::DesktopLook;
use crate::diagnostics::DiagnosticsLink;
use crate::home::HomeReaders;
use crate::i18n;
use crate::instance::Arrivals;
use crate::launch::ProgramStarter;
use crate::maintenance::MaintenanceSetup;
use crate::network::NetworkSetup;
use crate::packages::PackagesSetup;
use crate::page::PageId;
use crate::pages::home::HomeProblem;
use crate::pictures::Pictures;
use crate::power::Power;
use crate::queue::Queue;
use crate::reader::ReaderHandle;
use crate::share::ShareLink;
use crate::snapshot::SnapshotHandle;
use crate::units::UnitsHandle;
use crate::users::UsersSetup;
use crate::window_state::WindowState;

/// The version tests show on About, so a release changes no snapshot.
pub const FIXED_VERSION: &str = "1.2.3";

/// Tests build it by hand, so they depend on neither the desktop nor the environment.
#[derive(Debug)]
pub struct Setup {
    pub system_language: LanguageIdentifier,
    /// The queued changes, read before the window opens.
    pub queue: Queue,
    pub start: StartState,
    /// The apply service. `None` leaves Apply without effect.
    pub apply: Option<ApplyHandle>,
    pub system: SystemPorts,
    pub home: HomeReaders,
    pub session: SessionPorts,
    pub desktop: DesktopPorts,
    pub pages: PagePorts,
    pub catalogs: Catalogs,
    pub version: &'static str,
    /// The helper runs in dry-run mode: nothing is changed, the status bar
    /// says so.
    pub mode: Mode,
    /// Uploads the Console's output. `None` shares nothing.
    pub output_share: Option<ShareLink>,
    pub preferences: PreferencesSetup,
}

/// What an earlier start left, and what this one was asked for.
#[derive(Debug, Default)]
pub struct StartState {
    /// What became of the saved queue at start, named on Home until dismissed.
    pub queue_problem: Option<HomeProblem>,
    /// The environment names neither an absolute home nor a state folder,
    /// so the queue has no file. A dialog says so at start.
    pub homeless: bool,
    /// The state `state.json` kept, `None` without the file.
    pub state: Option<WindowState>,
    /// The page a start option opens, such as `--setup-assistant`.
    pub open: Option<PageId>,
}

/// The reads several pages show.
#[derive(Debug, Default)]
pub struct SystemPorts {
    /// Reads the system. `None` leaves the queue unchecked.
    pub snapshot: Option<SnapshotHandle>,
    /// Changes when another program changed the accounts or the boot
    /// options, which reads the system again.
    pub system_files: Option<watch::Receiver<()>>,
    /// Asks dkms for its modules. `None` leaves them unknown.
    pub dkms: Option<ReaderHandle<Dkms, DkmsError>>,
    pub units: Option<UnitsHandle>,
}

/// What the window asks of the session it runs in, and what reaches it from
/// there.
#[derive(Debug, Default)]
pub struct SessionPorts {
    pub notifier: Option<Arc<dyn Notifier>>,
    /// `None` leaves Restart without effect.
    pub power: Option<Arc<dyn Power>>,
    pub launcher: Option<Arc<dyn ProgramStarter>>,
    /// The command bus, made before the window when a later start may
    /// post to it. `None` makes a new one.
    pub commands: Option<CommandBus>,
    /// Where later starts arrive. `None` when this start runs alone.
    pub arrivals: Option<Arc<Arrivals>>,
    /// Starts the global menu with the window. `None` shows none.
    pub menu_bar: Option<StartMenuBar>,
}

/// How the desktop looks and which one it is.
#[derive(Debug, Default)]
pub struct DesktopPorts {
    /// The desktop's look, newest first. `None` keeps the fallback.
    pub look: Option<watch::Receiver<DesktopLook>>,
    /// `None` shows a glyph for each.
    pub pictures: Option<Pictures>,
    /// The session's `XDG_CURRENT_DESKTOP`, split at its colons.
    pub desktops: Vec<String>,
}

/// The reads and acts of single pages. A page whose port is `None` does
/// neither.
#[derive(Debug, Default)]
pub struct PagePorts {
    /// The menu reads and the file dialog.
    pub boot: Option<BootSetup>,
    pub network: Option<NetworkSetup>,
    pub packages: Option<PackagesSetup>,
    pub users: Option<UsersSetup>,
    pub configs: Option<ConfigsSetup>,
    pub boot_repair: Option<BootRepairSetup>,
    pub diagnostics: Option<DiagnosticsLink>,
    /// The ranking and the reset.
    pub maintenance: Option<MaintenanceSetup>,
}

impl Default for Setup {
    fn default() -> Self {
        Self {
            system_language: i18n::FALLBACK,
            queue: Queue::in_memory(ChangeSet::default()),
            start: StartState::default(),
            apply: None,
            system: SystemPorts::default(),
            home: HomeReaders::default(),
            session: SessionPorts::default(),
            desktop: DesktopPorts::default(),
            pages: PagePorts::default(),
            catalogs: Catalogs::default(),
            version: FIXED_VERSION,
            mode: Mode::Run,
            output_share: None,
            preferences: PreferencesSetup::default(),
        }
    }
}

/// Styles, live blur, the window for later starts and the dialog of a
/// queue without a file.
pub(super) fn install(cc: &CreationContext<'_>, setup: &Setup) {
    toolbox_gui_kit::install(&cc.egui_ctx);
    crate::ahead::install(&cc.egui_ctx);
    if let Some(state) = cc.wgpu_render_state.clone() {
        toolbox_gui_kit::frost::install(&cc.egui_ctx, state);
    }

    if let Some(arrivals) = &setup.session.arrivals {
        arrivals.set_context(cc.egui_ctx.clone());
    }

    if setup.start.homeless {
        super::homeless::raise(&cc.egui_ctx);
    }
}
