//! What the app does with a click on Home that its service cannot: a run
//! at once, a restart, the installer and the end of the Setup Assistant.

use std::path::Path;

use toolbox_core::features::live::{INSTALLER, INSTALLER_ARGS};
use toolbox_core::features::maintenance::RunNow;
use toolbox_core::features::recent::remember;
use toolbox_gui_kit::toasts;

use super::App;
use crate::command::HomeCommand;
use crate::i18n;
use crate::page::PageId;
use crate::pages::home::HomeProblem;
use crate::queue::Looked;

impl App {
    pub(super) fn run_home(&mut self, command: &HomeCommand) {
        match command {
            HomeCommand::RunNow(RunNow::AurUpgrade) => self.start_aur_upgrade(),
            HomeCommand::RunNow(run) => self.run_now(*run),
            // The page disables Restart while a plan runs. A command from
            // elsewhere waits for the plan the same way.
            HomeCommand::Restart if self.console.running() => {}
            HomeCommand::Restart => self.services.home.restart(),
            HomeCommand::StartInstaller => self.start_installer(),
            HomeCommand::SetupFinished => self.state.setup_finished = true,
            // The service takes these, see `hand_to_services`.
            HomeCommand::QueueUpgrade(_)
            | HomeCommand::DismissProblem
            | HomeCommand::Refresh
            | HomeCommand::ReadMerges
            | HomeCommand::CloseMerges
            | HomeCommand::Merge { copy: _, choice: _ } => {}
        }
    }

    fn run_now(&mut self, run: RunNow) {
        let plan = run.plan(&self.seen, self.services.home.garuda_update());

        if self.run_at_once(plan).is_none() {
            self.services.home.set_problem(Some(HomeProblem::Busy));
        }
    }

    /// The installer asks for root itself. The launcher is shared with
    /// Maintenance and Network, so App holds it.
    fn start_installer(&mut self) {
        let Some(launcher) = &self.launcher else {
            return;
        };

        launcher.start(Path::new(INSTALLER), &INSTALLER_ARGS);
        self.services.home.set_problem(None);
    }
}

impl App {
    /// Notes the open page for Home's shortcuts. Home itself is no
    /// shortcut on Home.
    pub(super) fn remember_page(&mut self) {
        let page = self.state.page;
        if page != PageId::Home && self.state.recent.first() != Some(&page) {
            remember(&mut self.state.recent, page);
        }
    }

    /// Takes the queue back once the `queue apply` that held it at start
    /// ended. Read before the system was known, it meets the snapshot the
    /// window has as a restore at start meets the first one.
    pub(super) fn take_freed_queue(&mut self, ctx: &egui::Context) {
        let Some(problems) = self.queue.freed() else {
            return;
        };

        self.services.home.queue_freed(&problems);
        if self.reading.get().is_some() {
            self.meet_queue(ctx);
        }
    }

    /// Apply while `queue apply` runs in a terminal would run the queue a
    /// second time, so it says why it waits. A queue another window or
    /// command changed is shown first, never applied unseen. Checked by the
    /// click and by the apply that waited for build orders.
    pub(super) fn look_at_queue(&mut self, ctx: &egui::Context) -> Looked {
        let looked = self.queue.look_now();
        match looked {
            Looked::Applied => {
                let refused = i18n::text(ctx, "changes-wait-command");
                self.toasts.add(toasts::Kind::Error, refused);
            }
            Looked::Changed => {
                self.edited_outside(ctx, "toast-queue-edited-elsewhere");
            }
            Looked::Busy | Looked::Same => {}
        }

        looked
    }
}
