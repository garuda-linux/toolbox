//! What the app does with a command from the bus or a shortcut.

use toolbox_core::ChangeView;
use toolbox_core::features::console::run::RunName;
use toolbox_core::features::together;
use toolbox_gui_kit::{motion, toasts};
use toolbox_plan::Plan;

use super::App;
use super::apply_wait::ApplyWait;
use crate::apply::{ApplyCommand, PlanId};
use crate::command::{AppCommand, Command, DiscoverCommand, PackagesCommand, Sent, UiCommand};
use crate::page::PageId;
use crate::page_service::{Output, Owner, Run};
use crate::page_ui;
use crate::queue::Marked;
use crate::refused::Shown as _;
use crate::shell::Clear;
use crate::zoom::Zoom;

impl App {
    /// Runs every command that reached the app this frame: the shortcuts
    /// first, then what was sent.
    pub(super) fn run_all(&mut self, ctx: &egui::Context, pressed: Vec<UiCommand>) {
        for command in pressed {
            let command = Command::Keyed(command);
            let _command = tracing::debug_span!(
                "command",
                command = %command.for_log(),
                from = "shortcut"
            )
            .entered();

            self.run(ctx, command);
        }

        let sent: Vec<Sent> = self.receiver.drain().collect();
        for Sent { command, from } in sent {
            // `for_log` hides what is typed into the Console.
            let _command =
                tracing::debug_span!("command", command = %command.for_log(), from = %from)
                    .entered();

            self.run(ctx, command);
        }
    }

    /// The one place removing every change waits for the user's yes.
    pub(super) fn run(&mut self, ctx: &egui::Context, command: Command) {
        match command {
            Command::Ui(UiCommand::ClearChanges) => self.changes_ui.clear = Clear::Asking,
            Command::Ui(command) | Command::Confirmed(command) => self.run_ui(ctx, command),
            Command::Keyed(UiCommand::OpenPalette) if self.palette.holds_keyboard(ctx) => {
                self.palette.close();
            }
            Command::Keyed(command) => {
                let shut = !self.changes_ui.open;
                self.run(ctx, Command::Ui(command));

                // What a key toggled jumps, what the pointer toggled slides.
                self.snap.sidebar |= command == UiCommand::ToggleSidebar;
                self.snap.console |= command == UiCommand::ToggleConsole;
                if command == UiCommand::ToggleConsole && !self.state.console_open {
                    crate::shell::console_closed_by_key(ctx);
                }

                if command == UiCommand::Apply {
                    crate::shell::console_opened_by_key(ctx);
                }

                self.snap.page |= matches!(command, UiCommand::Navigate(_));
                self.changes_ui.keyed |= shut && self.changes_ui.open;
            }
            Command::App(AppCommand::Setting(setting)) => self.run_setting(ctx, setting),
            Command::App(AppCommand::Activated(arrival)) => self.arrive(ctx, arrival),
            Command::App(command) => {
                if command.reads_again() {
                    motion::read_asked(ctx);
                }

                self.run_app(ctx, command);
            }
        }
    }

    pub(super) fn run_ui(&mut self, ctx: &egui::Context, command: UiCommand) {
        match command {
            UiCommand::Navigate(page) => self.navigate(ctx, page),
            UiCommand::ToggleSidebar => self.state.sidebar_expanded ^= true,
            UiCommand::ToggleConsole => self.state.console_open ^= true,
            UiCommand::OpenPalette => self.open_palette(),
            UiCommand::Quit => ctx.send_viewport_cmd(egui::ViewportCommand::Close),
            UiCommand::ClearChanges => self.queue.clear(),
            UiCommand::Apply => self.apply(ctx),
            UiCommand::ReviewChanges => self.changes_ui.open = true,
            UiCommand::FocusSearch => toolbox_gui_kit::widgets::request_search_focus(ctx),
            UiCommand::ZoomIn => self.zoom(ctx, Zoom::larger(self.state.zoom)),
            UiCommand::ZoomOut => self.zoom(ctx, Zoom::smaller(self.state.zoom)),
            UiCommand::ZoomReset => self.zoom(ctx, Zoom::default()),
            UiCommand::ReportBug => crate::links::open(ctx, &crate::pages::about::BUGS),
            UiCommand::Help => {
                let (file, anchor) = self.state.page.guide_topic();
                self.pages.show_guide(file, anchor);

                self.run_ui(ctx, UiCommand::Navigate(PageId::Guide));
            }
        }
    }

    /// A queue that removes something applies only from the open list, so
    /// a removal queued days ago is never applied unseen. Apply from the
    /// footer, a key or the palette opens the list first. A page that shows
    /// no queue has its own way to apply.
    fn apply(&mut self, ctx: &egui::Context) {
        let shown = self.pages.view(self.state.page).queue_shown();
        if !shown.shows(self.changes_ui.open) {
            return;
        }

        let removes = self.queue.views().iter().any(ChangeView::removes);
        if removes && !crate::shell::changes_shown(ctx) {
            self.changes_ui.open = true;

            crate::shell::focus_changes_apply(ctx);
            return;
        }

        self.apply_queue(ctx);
    }

    fn zoom(&mut self, ctx: &egui::Context, zoom: Zoom) {
        self.state.zoom = zoom;
        self.keep_state();
        zoom.apply(ctx);
    }

    /// The one way to another page, also for a page or a service that asks
    /// for one, so the old page hears it was left.
    pub(super) fn navigate(&mut self, ctx: &egui::Context, page: PageId) {
        // A shortcut, an old setting or a service may name a page this
        // system hides.
        if !page_ui::listed(ctx, page) {
            return;
        }

        if page != self.state.page {
            self.pages.view(self.state.page).left(ctx);

            // A finished run's Console would cover three quarters of the
            // next page. A running one stays, its output matters.
            let finished =
                !self.console.running() && self.console.status() != crate::console::Status::Idle;

            if finished {
                self.state.console_open = false;
            }
        }

        self.state.page = page;
    }

    pub(super) fn run_app(&mut self, ctx: &egui::Context, command: AppCommand) {
        let (taken, asked) = self.hand_to_services(ctx, &command);
        if !taken {
            self.run_own(ctx, command);
        }

        for next in asked {
            self.run_app(ctx, next);
        }
    }

    /// A removal that a queued package needs stays, and a note says why, as
    /// the list of the changes has no place for a refusal.
    fn take_back(&mut self, ctx: &egui::Context, domain: &str, key: &str) {
        let mut edit = self.queue.changes().clone();
        let catalogs = self.catalogs.switches();
        match together::take_back(domain, key, &catalogs, &self.seen, &mut edit) {
            Ok(_) => self.take_edit(ctx, edit),
            Err(refused) => {
                let why = refused.text_with(ctx, &[]);
                self.toasts.add(toasts::Kind::Error, why);
            }
        }
    }

    /// App's part of `command`, after the page services had theirs.
    fn run_own(&mut self, ctx: &egui::Context, command: AppCommand) {
        match command {
            AppCommand::RemoveChange { domain, key } => {
                self.take_back(ctx, domain, &key);
            }
            AppCommand::CancelPlan => {
                self.console.ask_stop();

                self.send_apply(ApplyCommand::Cancel);
            }
            AppCommand::ConsoleInput(bytes) => {
                self.send_apply(ApplyCommand::Input(bytes));
            }
            AppCommand::ConsoleResize(size) => {
                self.send_apply(ApplyCommand::Resize(size));
            }
            AppCommand::ReadSystem => self.read_system(),
            // A page service takes these, see `hand_to_services`.
            AppCommand::ToggleEntry {
                catalog: _,
                entry: _,
                wish: _,
            }
            | AppCommand::DismissRefusal(_)
            | AppCommand::Kernel(_)
            | AppCommand::Boot(_)
            | AppCommand::Locale(_)
            | AppCommand::Tweak(_)
            | AppCommand::Diagnostics(_)
            | AppCommand::Service(_)
            | AppCommand::Users(_)
            | AppCommand::Configs(_)
            | AppCommand::BootRepair(_) => {
                tracing::warn!("no page service took {command:?}");
            }
            AppCommand::Toast { kind, text } => self.toasts.add(kind, text),
            AppCommand::Home(home) => self.run_home(&home),
            AppCommand::Discover(discover) => self.run_discover(ctx, discover),
            AppCommand::Reveal(reveal) => self.run_reveal(ctx, &reveal),
            AppCommand::Maintenance(maintenance) => self.run_maintenance(ctx, &maintenance),
            AppCommand::Network(network) => self.run_network(&network),
            AppCommand::Packages(packages) => self.run_packages(&packages),
            AppCommand::Console(console) => self.run_console(ctx, console),
            AppCommand::Answer(answer) => self.answer(ctx, answer),
            // `run` takes these first, as they need the window.
            AppCommand::Activated(arrival) => {
                tracing::warn!("an activation missed its turn: {arrival:?}");
            }
            AppCommand::Setting(setting) => {
                tracing::warn!("a setting missed its turn: {setting:?}");
            }
        }
    }

    /// Runs `plan` past the queue and opens the Console, which shows the
    /// run. A plan that runs already keeps it, and the buttons wait for its
    /// end. Returns the id `plan` was sent under, `None` when it was not.
    pub(super) fn run_at_once(&mut self, plan: Plan) -> Option<PlanId> {
        let name = RunName::of(&plan);
        let id = self.send_plan(plan, name, Marked::nothing())?;
        self.show_run();
        Some(id)
    }

    /// [`Self::run_at_once`] for a plan whose owner waits for its start.
    /// Returns whether it was sent.
    pub(super) fn run_owned(&mut self, ctx: &egui::Context, run: Run) -> bool {
        self.run_marked(ctx, run, Marked::nothing())
    }

    /// [`Self::run_owned`] for the queue's plan, which starts once the
    /// queue's file says so.
    pub(super) fn run_marked(&mut self, ctx: &egui::Context, run: Run, marked: Marked) -> bool {
        let Run {
            plan,
            owner,
            output,
        } = run;

        let name = if owner == Owner::Queue {
            RunName::Queue
        } else {
            RunName::of(&plan)
        };

        let Some(id) = self.send_plan(plan, name, marked) else {
            self.owner_refused(ctx, owner);
            return false;
        };

        self.services.waiting.sent(id, owner);
        if output == Output::Console {
            self.show_run();
        }

        true
    }

    /// `None` while another plan runs, which keeps the Console.
    fn send_plan(&mut self, plan: Plan, name: RunName, marked: Marked) -> Option<PlanId> {
        if self.console.running() {
            return None;
        }

        let id = self.console.plan_sent(&plan, name);
        self.send_apply(ApplyCommand::Run { id, plan, marked });
        Some(id)
    }

    /// The list of changes would only cover the run.
    const fn show_run(&mut self) {
        self.state.console_open = true;
        self.changes_ui.open = false;
    }

    pub(super) fn send_apply(&self, command: ApplyCommand) {
        if let Some(apply) = &self.apply {
            apply.send(command);
        }
    }
}

/// The clicks of Discover and Packages that need App beyond their
/// services: a reveal opens Discover, and Refresh on Packages also reads
/// Home's status and facts.
impl App {
    fn run_discover(&mut self, ctx: &egui::Context, command: DiscoverCommand) {
        match command {
            DiscoverCommand::Reveal(title) => {
                self.pages.reveal_app(&title);

                self.navigate(ctx, PageId::Discover);
            }
            // `TogglePages` takes these, see `hand_to_services`.
            DiscoverCommand::Toggle { app: _, wish: _ } => {
                tracing::warn!("no page service took {command:?}");
            }
        }
    }

    fn run_packages(&mut self, command: &PackagesCommand) {
        match command {
            PackagesCommand::Refresh => {
                self.services.packages.refresh();
                self.read_system();
                self.services.home.refresh_packages();
            }
            PackagesCommand::CancelApply => self.apply_wait = ApplyWait::None,
            // The service takes these, see `hand_to_services`.
            PackagesCommand::Show(_)
            | PackagesCommand::OpenAur
            | PackagesCommand::ReadOrders
            | PackagesCommand::Toggle {
                package: _,
                wish: _,
            }
            | PackagesCommand::ToggleAur {
                package: _,
                wish: _,
            } => {}
        }
    }
}
