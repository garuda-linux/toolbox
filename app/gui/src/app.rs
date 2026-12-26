//! The root of the UI: the persisted [`WindowState`], the command bus and the
//! frame loop.

mod answers;
mod apply_wait;
mod appmenu;
mod asks_first;
mod closing;
mod commands;
mod console;
mod dropped;
mod fold;
mod home;
mod homeless;
mod instance;
mod kept;
mod maintenance;
mod network;
mod preferences;
mod reveal;
mod services;
mod setup;
#[cfg(test)]
mod tests;

use std::sync::Arc;

use eframe::CreationContext;
use tokio::sync::watch;
use toolbox_core::ChangeView;
use toolbox_gui_kit::icons::ThemeIcons;
use toolbox_gui_kit::row_cache::{RowCache, Same};
use toolbox_gui_kit::toasts::Toasts;
use toolbox_gui_kit::{Palettes, fonts, icons};
use toolbox_plan::protocol::Mode;
use toolbox_services::boot_menu::Menu;
use toolbox_state::Snapshot;
use toolbox_system::Notifier;

use self::apply_wait::ApplyWait;
pub use self::preferences::PreferencesSetup;
use self::preferences::{Desktop, Preferences};
use self::services::{Holds, HoldsKey};
pub use self::setup::{
    DesktopPorts, FIXED_VERSION, PagePorts, SessionPorts, Setup, StartState, SystemPorts,
};
use crate::apply::ApplyHandle;
use crate::artwork::Artwork;
use crate::boot::Boot;
use crate::bootrepair::BootRepair;
use crate::catalogs::Catalogs;
use crate::command::{CommandBus, CommandReceiver, CommandSender};
use crate::configs::Configs;
use crate::console::Console;
use crate::desktop::{DesktopLook, Fonts};
use crate::diagnostics::Diagnostics;
use crate::home::{Home, MergeReads};
use crate::instance::Arrivals;
use crate::kernels::Kernels;
use crate::launch::ProgramStarter;
use crate::locales::Locales;
use crate::maintenance::Maintenance;
use crate::network::Network;
use crate::packages::Packages;
use crate::page_service::{Services, Waiting};
use crate::pages::{PageContext, Pages, Plans};
use crate::pictures::FALLBACK_THEME;
use crate::queue::Queue;
use crate::reader::fresh;
use crate::share::ShareLink;
use crate::shell::{ChangesState, Palette};
use crate::snapshot::{Reading, SnapshotHandle, SnapshotRead};
use crate::toggle_pages::TogglePages;
use crate::units::Units;
use crate::users::Users;
use crate::window_state::WindowState;
use crate::{ahead, profiling, shell, waking, zoom};

#[derive(Debug)]
pub struct App {
    state: WindowState,
    /// The state last sent to the store, so an unchanged one is not
    /// written again.
    kept: Option<WindowState>,
    look: Option<watch::Receiver<DesktopLook>>,
    fonts: Fonts,
    /// The icon theme's glyphs in use. Rasterizing them takes a while, and
    /// most look changes keep the theme.
    glyphs: Option<Arc<ThemeIcons>>,
    sender: CommandSender,
    receiver: CommandReceiver,
    palette: Palette,
    queue: Queue,
    /// The queue's rows for the shell, built once per queue revision.
    views: RowCache<(u64, Same<Menu>), Vec<ChangeView>>,
    /// Why Apply waits and the build notes, built once per change of their inputs.
    holds: RowCache<HoldsKey, Holds>,
    changes_ui: ChangesState,
    /// What a shortcut changed this frame, for the shell to jump to.
    snap: shell::Snap,
    fold: fold::Fold,
    console: Console,
    apply: Option<ApplyHandle>,
    apply_wait: ApplyWait,
    notifier: Option<Arc<dyn Notifier>>,
    snapshot: Option<SnapshotHandle>,
    system_files: Option<watch::Receiver<()>>,
    reading: Reading,
    /// A command changed the queue while a read ran, whose finding is older
    /// than the change and must not settle it.
    overtaken: bool,
    /// The window had the focus last frame, so regaining it reads the
    /// system again.
    focused: bool,
    catalogs: Arc<Catalogs>,
    desktops: Vec<String>,
    version: &'static str,
    mode: Mode,
    launcher: Option<Arc<dyn ProgramStarter>>,
    services: Services,
    output_share: Option<ShareLink>,
    /// Told on exit, so no raise touches the closing window.
    arrivals: Option<Arc<Arrivals>>,
    plans: Plans,
    closing: closing::Closing,
    /// The probed snapshot joined with what the pages read beside it: the
    /// lock flags, the AUR's names and the settings of systemd-boot.
    seen: Arc<Snapshot>,
    pages: Pages,
    /// Notes about background results, drawn over the page.
    toasts: Toasts,
    prefs: Preferences,
    menu_bar: Option<crate::appmenu::Shown>,
}

impl App {
    #[must_use = "the app does nothing until eframe runs it"]
    #[expect(
        clippy::too_many_lines,
        reason = "one line per field of the app, which groups would only hide"
    )]
    pub fn new(cc: &CreationContext<'_>, setup: Setup) -> Self {
        setup::install(cc, &setup);

        let prefs = Preferences::new(setup.preferences, setup.system_language);
        let catalogs = Arc::new(setup.catalogs);
        let CommandBus { sender, receiver } = setup.session.commands.unwrap_or_default();
        let mut maintenance = Maintenance::new(setup.pages.maintenance, cc.egui_ctx.clone());
        maintenance.set_catalogs(Arc::clone(&catalogs));
        maintenance.set_launcher(setup.session.launcher.clone());
        let mut home = Home::new(
            setup.home,
            setup.session.power,
            waking::repaint(cc.egui_ctx.clone()),
        );

        home.set_problem(setup.start.queue_problem);
        if let Some(configs) = &setup.pages.configs {
            home.set_merge_reads(MergeReads::new(
                configs.runtime.clone(),
                waking::repaint(cc.egui_ctx.clone()),
                Arc::clone(&configs.source),
            ));
        }

        let app = Self {
            pages: preferences::pages_for(&prefs),
            prefs,
            state: kept::restored(cc, setup.start.state, setup.start.open),
            kept: None,
            look: setup.desktop.look,
            fonts: Fonts::default(),
            glyphs: None,
            menu_bar: crate::appmenu::Shown::start(setup.session.menu_bar, cc, &sender),
            sender,
            receiver,
            palette: Palette::default(),
            queue: setup.queue,
            views: RowCache::new(),
            holds: RowCache::new(),
            changes_ui: ChangesState::default(),
            snap: shell::Snap::default(),
            fold: fold::Fold::default(),
            console: Console::knowing(ShareLink::known_of(setup.output_share.as_ref())),
            apply: setup.apply,
            apply_wait: ApplyWait::default(),
            notifier: setup.session.notifier,
            reading: match setup.system.snapshot {
                Some(_) => Reading::Loading { previous: None },
                None => Reading::default(),
            },
            snapshot: setup.system.snapshot,
            system_files: setup.system.system_files,
            focused: true,
            catalogs: Arc::clone(&catalogs),
            desktops: setup.desktop.desktops,
            version: setup.version,
            mode: setup.mode,
            launcher: setup.session.launcher,
            services: Services {
                home,
                maintenance,
                diagnostics: Diagnostics::new(setup.pages.diagnostics),
                boot: Boot::new(setup.pages.boot, cc.egui_ctx.clone()),
                network: Network::new(setup.pages.network, cc.egui_ctx.clone()),
                packages: Packages::new(setup.pages.packages, cc.egui_ctx.clone()),
                users: Users::new(setup.pages.users, cc.egui_ctx.clone()),
                configs: Configs::new(setup.pages.configs, cc.egui_ctx.clone()),
                boot_repair: BootRepair::new(setup.pages.boot_repair, cc.egui_ctx.clone()),
                toggle_pages: TogglePages::new(catalogs, cc.egui_ctx.clone()),
                kernels: Kernels::new(setup.system.dkms),
                units: Units::new(setup.system.units),
                artwork: Artwork::new(setup.desktop.pictures),
                locales: Locales::default(),
                waiting: Waiting::default(),
                page: None,
                rechecked: None,
            },
            output_share: setup.output_share,
            arrivals: setup.session.arrivals,
            plans: Plans::default(),
            closing: closing::Closing::default(),
            seen: Arc::default(),
            overtaken: false,
            toasts: Toasts::default(),
        };

        app.apply_language(&cc.egui_ctx);
        app.apply_palettes(&cc.egui_ctx);
        app.apply_choices(&cc.egui_ctx);
        zoom::install(&cc.egui_ctx, app.state.zoom);

        // egui closes on Ctrl+Q of its own, past the Console's program and
        // the question of `closing`. The app's Quit is bound to it already.
        cc.egui_ctx
            .options_mut(|options| options.quit_shortcuts.clear());
        crate::page_ui::offer_boot_repair(&cc.egui_ctx, app.services.boot_repair.offered());
        app
    }

    fn take_look(&mut self, ctx: &egui::Context, desktop: &DesktopLook) {
        let look = &desktop.look;
        self.prefs.desktop = Desktop::of(look);
        self.prefs.palettes = Palettes {
            dark: look.dark,
            light: look.light,
        };
        self.apply_palettes(ctx);
        self.apply_choices(ctx);
        let same_glyphs = match (&self.glyphs, &desktop.icons) {
            (Some(old), Some(new)) => Arc::ptr_eq(old, new),
            (old, new) => old.is_none() && new.is_none(),
        };

        if !same_glyphs {
            self.glyphs.clone_from(&desktop.icons);
            icons::use_theme(ctx, desktop.icons.clone());
            icons::warm(ctx);
        }

        let theme = desktop
            .icons
            .as_ref()
            .map_or(FALLBACK_THEME, |icons| icons.theme());

        self.services
            .artwork
            .use_theme(desktop.app_icons.as_ref(), theme);

        let fonts = Fonts::of(desktop);
        if fonts != self.fonts {
            ctx.set_fonts(crate::desktop::font_definitions(desktop));
            fonts::apply_sizes(
                ctx,
                fonts.ui.as_ref().map(|font| font.points),
                fonts.fixed.as_ref().map(|font| font.points),
            );
            self.fonts = fonts;
        }
    }
}

impl eframe::App for App {
    fn logic(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        profiling::frame_mark();
        let _logic = tracing::trace_span!("app logic").entered();
        if let Some(desktop) = self.look.as_mut().and_then(fresh) {
            self.take_look(ctx, &desktop);
        }

        let width = ctx.content_rect().width();
        self.state.sidebar_expanded = self.fold.fit(width, self.state.sidebar_expanded);
        self.take_reading(ctx);
        self.take_services(ctx);
        self.take_reports(ctx);
        self.answer_queue(ctx);
        self.guard_close(ctx);
        self.follow_menu_bar(ctx);
        zoom::keep_smallest_window(ctx);
        self.run_all(ctx, closing::pressed(ctx, &self.palette));
    }

    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let _ui = tracing::trace_span!("app ui").entered();
        self.remember_page();
        self.drop_dismissed_apply();
        self.services
            .recheck(self.queue.changes(), self.queue.revision(), &self.seen);
        let boot = &self.services.boot;
        let key = (self.queue.revision(), boot.menu_identity());
        let changes = self.views.get(&[], key, || {
            let named = boot.menu().name_defaults(self.queue.views());
            self.catalogs.name_packages(named)
        });

        let holds = self.holds(ui.ctx());
        let (hold, build_notes) = &*holds;
        let context = PageContext {
            snapshot: &self.seen,
            probed: self.reading.get().is_some(),
            snapshot_read: SnapshotRead::of(&self.reading),
            changes: self.queue.changes(),
            revision: self.queue.revision(),
            catalogs: &self.catalogs,
            busy: self.console.running(),
            console_open: self.state.console_open,
            home: self
                .services
                .home
                .shown(&self.state.recent, self.state.setup_finished),
            services: &self.services,
            plans: self.plans,
            desktops: &self.desktops,
            version: self.version,
            commands: &self.sender,
            preferences: preferences::view(&self.prefs, self.state.theme, self.state.motion),
        };

        let view = shell::View {
            pages: &mut self.pages,
            context: &context,
            mode: self.mode,
            page: self.state.page,
            sidebar_expanded: &mut self.state.sidebar_expanded,
            console_open: self.state.console_open,
            snap: core::mem::take(&mut self.snap),
            console: &mut self.console,
            palette: &mut self.palette,
            changes: &changes,
            changes_ui: &mut self.changes_ui,
            reading: &self.reading,
            stopping: self.closing.stopping(),
            held: hold.as_ref(),
            build_notes,
            toasts: &mut self.toasts,
        };

        shell::show(ui, view, &self.sender);
        self.ask_before_apply(ui.ctx());
        self.ask(ui.ctx());
        homeless::show(ui.ctx());

        // Only a frame after input runs again by itself, and the commands
        // sent in this one wait for the next `logic`.
        if !self.receiver.is_empty() {
            ahead::settle(ui.ctx());
            ui.ctx().request_repaint();
        }
    }

    /// eframe's default is a translucent grey, which shows at the edges
    /// while the window grows.
    fn clear_color(&self, visuals: &egui::Visuals) -> [f32; 4] {
        visuals.panel_fill.to_normalized_gamma_f32()
    }

    /// The state goes to `state.json` through the store's thread. The old
    /// key leaves `app.ron`, so a later start never takes it again.
    fn save(&mut self, storage: &mut dyn eframe::Storage) {
        storage.remove_string(eframe::APP_KEY);
        self.keep_state();
    }

    fn on_exit(&mut self) {
        self.keep_state();
        self.leave();
        if self.closing.restarts() {
            crate::restart::ask();
        }
    }
}
