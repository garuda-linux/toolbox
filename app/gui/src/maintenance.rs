//! What the Maintenance page keeps between frames: why the last tool did
//! not start or the mirrors were not ranked, the ranking under way, the
//! install a missing tool waits for and the settings reset.
//!
//! The ranking and the reset block, so they run on tokio's blocking
//! threads and the frame takes their results.

mod checks;
mod jobs;
mod mirrorlist;
mod sample;
#[cfg(test)]
mod tests;

use std::path::Path;
use std::sync::Arc;

use jobs::Jobs;
pub use jobs::MaintenanceSetup;
use mirrorlist::Install;
pub use sample::SampleMirrors;
use toolbox_catalog::SkelCatalog;
use toolbox_core::ChangeSet;
use toolbox_core::features::PlanEnd;
use toolbox_core::features::maintenance::opening::{Next, Opening};
use toolbox_core::features::maintenance::page::{self, LaunchCause, PageTool, ToolRow};
use toolbox_core::features::maintenance::{RATE_MIRRORS_PACKAGE, Tool};
use toolbox_plan::{EntryId, Plan, RootAction, Toggle};
use toolbox_services::shelf::{Question, Shelf};
use toolbox_state::Snapshot;
use toolbox_system::mirrors::RankError;
#[cfg(any(test, feature = "testing"))]
use toolbox_system::skel::shelf;

use crate::catalogs::Catalogs;
use crate::command::{AppCommand, MaintenanceCommand};
use crate::launch::ProgramStarter;
use crate::page::PageId;
use crate::page_service::{Answer, Handled, PageService, answers};

/// Why the last tool did not start or the mirrors were not ranked.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum MaintenanceProblem {
    /// The tool `tool` could not start. `reason` is the system's own text.
    Launch {
        tool: PageTool,
        cause: LaunchCause,
        reason: String,
    },
    Mirrors(RankError),
    /// A run of the page was not started, as another plan runs.
    Busy,
}

#[derive(Debug, Default)]
pub struct Maintenance {
    problem: Option<MaintenanceProblem>,
    /// When the ranking under way started. It takes minutes, so the page
    /// shows its time.
    ranking: Option<std::time::Instant>,
    /// The install of the last ranked list, until it started.
    mirrorlist: Install,
    /// The settings reset: what is on offer, what is chosen, what happened.
    shelf: Shelf,
    opening: Opening,
    /// `None` in tests that need no jobs: nothing is ranked or reset.
    jobs: Option<Jobs>,
    /// The install that ended and waits for the disk check to land.
    checking: Option<Next>,
    /// Starts the tool that waited for its install.
    launcher: Option<Arc<dyn ProgramStarter>>,
    /// Shared with App, which loads them once at the start. The reset
    /// copies what the skel catalog names.
    catalogs: Arc<Catalogs>,
}

impl Maintenance {
    pub fn new(setup: Option<MaintenanceSetup>, ctx: egui::Context) -> Self {
        Self {
            jobs: setup.map(|setup| Jobs::new(setup, ctx)),
            ..Self::default()
        }
    }

    pub fn set_launcher(&mut self, launcher: Option<Arc<dyn ProgramStarter>>) {
        self.launcher = launcher;
    }

    /// Also offers what `/etc/skel` holds of their skel catalog.
    pub fn set_catalogs(&mut self, catalogs: Arc<Catalogs>) {
        self.catalogs = catalogs;
        self.restock();
    }

    /// Offers what `/etc/skel` holds now, which an apply may have changed.
    pub fn restock(&mut self) {
        let catalogs = Arc::clone(&self.catalogs);
        match &self.jobs {
            Some(jobs) => jobs.offer(catalogs),
            None => self.shelf.stock(Vec::new()),
        }
    }

    /// Offers what `/etc/skel` holds now of `catalog`.
    #[cfg(test)]
    pub fn stock(&mut self, catalog: Option<&SkelCatalog>) {
        let rows = catalog
            .zip(self.jobs.as_ref())
            .map(|(catalog, jobs)| shelf::offered(catalog, jobs.skel_root()))
            .unwrap_or_default();

        self.shelf.stock(rows);
    }

    /// Opens `tool`, or returns the install of its package. `tools` is
    /// what the last check found.
    pub fn open_tool(&mut self, tool: PageTool, tools: &[ToolRow]) -> Option<Plan> {
        let installed = page::installed(tools, tool);
        let tool = match tool {
            PageTool::ChaoticMirrors if installed => {
                self.rank();
                return None;
            }
            PageTool::ChaoticMirrors => {
                self.opening = Opening::Sent(Next::RankMirrors);
                return Some(page::install(&RATE_MIRRORS_PACKAGE));
            }
            PageTool::Program(tool) => tool,
        };

        if installed {
            self.launch(tool);
            return None;
        }

        self.opening = Opening::Sent(Next::Tool(tool));
        Some(page::install(&tool.package()))
    }

    pub const fn problem(&self) -> Option<&MaintenanceProblem> {
        self.problem.as_ref()
    }

    /// How long the ranking under way has run.
    pub fn ranking_elapsed(&self) -> Option<core::time::Duration> {
        self.ranking.map(|since| since.elapsed())
    }

    pub const fn ranking(&self) -> bool {
        self.ranking.is_some()
    }

    pub const fn shelf(&self) -> &Shelf {
        &self.shelf
    }

    /// Chooses the settings `entry` for the reset, or drops it.
    pub fn choose(&mut self, entry: &EntryId, wish: Toggle) {
        self.shelf.choose(entry, wish);
    }

    pub fn dismiss_problem(&mut self) {
        self.problem = None;
    }

    /// App did not send a run of the page, as another plan runs.
    pub fn refuse_busy(&mut self) {
        self.problem = Some(MaintenanceProblem::Busy);
    }

    /// The install of the ranked list began.
    pub fn mirrorlist_started(&mut self) {
        self.mirrorlist = core::mem::take(&mut self.mirrorlist).started();
    }

    /// Another plan was running, so the list waits for its end.
    pub fn mirrorlist_refused(&mut self) {
        self.mirrorlist = core::mem::take(&mut self.mirrorlist).refused();
    }

    /// Copies the chosen settings from `/etc/skel` on a blocking thread.
    pub fn reset(&mut self, catalog: Option<&SkelCatalog>) {
        let Some(jobs) = &self.jobs else {
            return;
        };

        if let Some(entries) = catalog.and_then(|catalog| self.shelf.begin_reset(catalog)) {
            jobs.reset(entries);
        }
    }

    /// Looks on a blocking thread which chosen files differ in the home.
    fn look(&mut self) {
        let Some(jobs) = &self.jobs else {
            return;
        };

        if let Some((look, entries)) = self
            .catalogs
            .skel
            .as_ref()
            .and_then(|catalog| self.shelf.look(catalog))
        {
            jobs.look(look, entries);
        }
    }

    /// The ranking stops at once. Its result, as a cancel, says nothing.
    fn cancel_ranking(&self) {
        if let Some(jobs) = &self.jobs {
            jobs.cancel_rank();
        }
    }

    /// A second ranking while one runs would test every mirror twice.
    fn rank(&mut self) {
        let Some(jobs) = &self.jobs else {
            return;
        };

        if self.ranking.is_some() {
            return;
        }

        self.ranking = Some(std::time::Instant::now());
        self.problem = None;
        jobs.rank();
    }

    /// Without this the "Install and open…" click would end in silence.
    fn absent(&mut self, tool: PageTool, program: &str) {
        tracing::error!("{program} is missing after its install ended well");
        self.problem = Some(MaintenanceProblem::Launch {
            tool,
            cause: LaunchCause::AbsentAfterInstall,
            reason: program.to_owned(),
        });
    }

    /// A start that fails is a toast from the launcher.
    fn launch(&mut self, tool: Tool) {
        let Some(launcher) = &self.launcher else {
            return;
        };

        self.problem = None;
        launcher.start(Path::new(tool.program()), tool.args());
    }
}

impl PageService for Maintenance {
    /// The runs, the queue and Refresh need what App holds: the Console
    /// and garuda-update's program.
    fn handle(
        &mut self,
        command: &AppCommand,
        _changes: &ChangeSet,
        _snapshot: &Snapshot,
    ) -> Handled {
        let AppCommand::Maintenance(command) = command else {
            return Handled::Passed;
        };

        match command {
            MaintenanceCommand::DismissProblem => self.dismiss_problem(),
            MaintenanceCommand::CancelRanking => self.cancel_ranking(),
            MaintenanceCommand::Choose { entry, on } => self.choose(entry, *on),
            MaintenanceCommand::Look => self.look(),
            MaintenanceCommand::CloseQuestion => self.shelf.close_question(),
            MaintenanceCommand::Reset => {
                let catalogs = Arc::clone(&self.catalogs);
                self.reset(catalogs.skel.as_ref());
            }
            MaintenanceCommand::RunOperation(_)
            | MaintenanceCommand::RunRepair(_)
            | MaintenanceCommand::Queue {
                operation: _,
                on: _,
            }
            | MaintenanceCommand::OpenTool(_)
            | MaintenanceCommand::InstallMissing
            | MaintenanceCommand::Reveal(_)
            | MaintenanceCommand::Refresh => return Handled::Passed,
        }

        Handled::taken()
    }

    /// The results that came in since the last frame. A ranked list comes
    /// back as the plan that installs it, and so does one that waited for
    /// the end of another plan. The question before a reset closes
    /// unanswered when the page is left.
    fn take(&mut self, page: PageId, _snapshot: &Snapshot) -> Vec<AppCommand> {
        self.land_check();
        if page != PageId::Maintenance && *self.shelf.question() != Question::Idle {
            self.shelf.close_question();
        }

        let Some(jobs) = self.jobs.as_ref() else {
            return Vec::new();
        };

        if let Some(rows) = jobs.offered() {
            self.shelf.stock(rows);
        }

        if let Some((look, files)) = jobs.looked() {
            self.shelf.land_look(look, files);
        }

        if let Some(outcome) = jobs.reset_outcome() {
            self.shelf.finish_reset(outcome);
        }

        if let Some(plan) = self.mirrorlist.due() {
            return answers([Answer::InstallMirrorlist(plan)]);
        }

        let Some(ranked) = jobs.ranked() else {
            return Vec::new();
        };

        self.ranking = None;
        let plan = match ranked {
            Ok(mirrorlist) => {
                let plan = Plan::root(RootAction::InstallMirrorlist { mirrorlist });
                Some(self.mirrorlist.landed(plan))
            }
            Err(RankError::Cancelled) => {
                tracing::info!("ranking the Chaotic-AUR mirrors was stopped");
                None
            }
            Err(problem) => {
                tracing::error!("ranking the Chaotic-AUR mirrors failed: {problem}");
                self.problem = Some(MaintenanceProblem::Mirrors(problem));
                None
            }
        };

        answers(plan.map(Answer::InstallMirrorlist))
    }

    /// The run of a plan began, the one this page sent if it waits.
    fn plan_started(&mut self) -> Vec<AppCommand> {
        self.opening = self.opening.started();
        Vec::new()
    }

    /// Another plan was running, so the install never started.
    fn plan_refused(&mut self) -> Vec<AppCommand> {
        self.opening = self.opening.refused();
        Vec::new()
    }

    /// The last check of the programs may predate the end, so the disk is
    /// asked.
    fn plan_finished(&mut self, end: PlanEnd) -> Vec<AppCommand> {
        self.finish_plan(end, Path::exists);
        Vec::new()
    }
}

#[cfg(any(test, feature = "testing"))]
impl Maintenance {
    /// Whether a finished install waits for its disk check.
    #[cfg(test)]
    pub const fn checking(&self) -> bool {
        self.checking.is_some()
    }

    /// The question after a look at the home found `files`, or while it
    /// runs, for a page test.
    pub fn asked(&mut self, files: Option<Vec<shelf::Pending>>) {
        self.shelf.asked(files);
    }

    /// What a page test shows: `problem`, a ranking under way or not, the
    /// `rows` on offer for the reset and the last reset's `outcome`.
    pub fn showing(
        problem: Option<MaintenanceProblem>,
        ranking: bool,
        rows: Vec<shelf::SkelRow>,
        outcome: Option<shelf::Outcome>,
    ) -> Self {
        let mut shelf = Shelf::default();
        shelf.stock(rows);
        if let Some(outcome) = outcome {
            shelf.finish_reset(outcome);
        }

        Self {
            problem,
            ranking: ranking.then(std::time::Instant::now),
            shelf,
            ..Self::default()
        }
    }
}
