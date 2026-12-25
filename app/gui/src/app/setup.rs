use core::convert::Infallible;
use std::sync::Arc;

use eframe::CreationContext;
use fluent_templates::LanguageIdentifier;
use tokio::sync::watch;
use toolbox_core::ChangeSet;
use toolbox_news::{News, NewsError};
use toolbox_plan::protocol::Mode;
use toolbox_services::dkms::{Dkms, DkmsError};
use toolbox_system::{Facts, Notifier, Status};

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
use crate::programs::Programs;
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
    /// The desktop's look, newest first. `None` keeps the fallback.
    pub look: Option<watch::Receiver<DesktopLook>>,
    pub system_language: LanguageIdentifier,
    /// The queued changes, read before the window opens.
    pub queue: Queue,
    /// What became of the saved queue at start, named on Home until dismissed.
    pub queue_problem: Option<HomeProblem>,
    /// The environment names neither an absolute home nor a state folder,
    /// so the queue has no file. A dialog says so at start.
    pub homeless: bool,
    /// The apply service. `None` leaves Apply without effect.
    pub apply: Option<ApplyHandle>,
    pub notifier: Option<Arc<dyn Notifier>>,
    /// Reads the system. `None` leaves the queue unchecked.
    pub snapshot: Option<SnapshotHandle>,
    /// Changes when another program changed the accounts or the boot
    /// options, which reads the system again.
    pub system_files: Option<watch::Receiver<()>>,
    /// Asks dkms for its modules. `None` leaves them unknown.
    pub dkms: Option<ReaderHandle<Dkms, DkmsError>>,
    /// Checks updates, files to merge, the last update and garuda-health
    /// for Home. `None` leaves Home without a status.
    pub status: Option<ReaderHandle<Status, Infallible>>,
    /// Reads the packages, the kernel, the disk and the checks besides the
    /// updates for Home. `None` leaves them unknown.
    pub facts: Option<ReaderHandle<Facts, Infallible>>,
    /// Reads Garuda's and Arch's news for Home. `None` shows none.
    pub news: Option<ReaderHandle<News, NewsError>>,
    pub programs: Option<ReaderHandle<Programs, Infallible>>,
    /// `None` leaves Restart without effect.
    pub power: Option<Arc<dyn Power>>,
    pub launcher: Option<Arc<dyn ProgramStarter>>,
    pub units: Option<UnitsHandle>,
    /// `None` shows a glyph for each.
    pub pictures: Option<Pictures>,
    pub catalogs: Catalogs,
    /// The session's `XDG_CURRENT_DESKTOP`, split at its colons.
    pub desktops: Vec<String>,
    pub version: &'static str,
    /// The helper runs in dry-run mode: nothing is changed, the status bar
    /// says so.
    pub mode: Mode,
    /// The Boot options page's menu reads and file dialog. `None` does
    /// neither.
    pub boot: Option<BootSetup>,
    /// The Network page's reads and acts. `None` reads nothing.
    pub network: Option<NetworkSetup>,
    /// The Packages page's reads. `None` reads nothing.
    pub packages: Option<PackagesSetup>,
    pub users: Option<UsersSetup>,
    pub configs: Option<ConfigsSetup>,
    pub boot_repair: Option<BootRepairSetup>,
    /// The state `state.json` kept, `None` without the file.
    pub state: Option<WindowState>,
    /// The page a start option opens, such as `--setup-assistant`.
    pub open: Option<PageId>,
    /// The Diagnostics page's service. `None` collects nothing.
    pub diagnostics: Option<DiagnosticsLink>,
    /// Uploads the Console's output. `None` shares nothing.
    pub output_share: Option<ShareLink>,
    /// The command bus, made before the window when a later start may
    /// post to it. `None` makes a new one.
    pub commands: Option<CommandBus>,
    /// Where later starts arrive. `None` when this start runs alone.
    pub arrivals: Option<Arc<Arrivals>>,
    /// The Maintenance page's ranking and reset. `None` does neither.
    pub maintenance: Option<MaintenanceSetup>,
    /// Starts the global menu with the window. `None` shows none.
    pub menu_bar: Option<StartMenuBar>,
    pub preferences: PreferencesSetup,
}

impl Default for Setup {
    fn default() -> Self {
        Self {
            look: None,
            system_language: i18n::FALLBACK,
            queue: Queue::in_memory(ChangeSet::default()),
            queue_problem: None,
            homeless: false,
            apply: None,
            notifier: None,
            snapshot: None,
            system_files: None,
            dkms: None,
            status: None,
            facts: None,
            news: None,
            programs: None,
            power: None,
            launcher: None,
            units: None,
            pictures: None,
            catalogs: Catalogs::default(),
            desktops: Vec::new(),
            version: FIXED_VERSION,
            mode: Mode::Run,
            maintenance: None,
            menu_bar: None,
            diagnostics: None,
            output_share: None,
            commands: None,
            arrivals: None,
            boot: None,
            network: None,
            packages: None,
            users: None,
            configs: None,
            boot_repair: None,
            state: None,
            open: None,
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

    if let Some(arrivals) = &setup.arrivals {
        arrivals.set_context(cc.egui_ctx.clone());
    }

    if setup.homeless {
        super::homeless::raise(&cc.egui_ctx);
    }
}
