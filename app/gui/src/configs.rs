//! The Config Files page's own state: which files exist, the edit of a
//! file and the view of a read-only one.
//!
//! Core's [`Session`] and [`Viewing`] decide every step. This part carries
//! out what a step asks for: work on a blocking thread, or a plan the app
//! runs in the Console. No editor ever runs as root.

mod clicks;
pub(crate) mod jobs;
#[cfg(test)]
mod tests;
mod turns;

use toolbox_catalog::{ConfigFileCatalog, LoadProblem};
use toolbox_core::features::configs::session::{Edited, EditedFile, Phase, Session, Work};
use toolbox_core::features::configs::viewing::Viewing;
use toolbox_core::features::configs::{
    ConfigKey, Refusal, edit_plan, target as target_of, view_target, write_plan,
};
use toolbox_plan::{ConfigEntryLocation, Plan, WritableConfigPath};
use toolbox_state::configs::Listing;

pub use self::jobs::ConfigsSetup;
use self::jobs::Jobs;
use crate::page_service::{Answer, Owner, Run};
use crate::refused::{Refused, Slot};

#[derive(Debug)]
pub struct Configs {
    catalog: Result<ConfigFileCatalog, LoadProblem>,
    listing: Option<Listing>,
    /// Counts the listings that landed, so the page tells a new listing
    /// from the one its rows were built from without comparing it.
    revision: u64,
    /// Counts the comparisons that landed, the same for the review's diff.
    compared: u64,
    /// A listing is on its way. The page opens every frame, and a second
    /// read would make the first one's answer stale before it lands.
    listing_asked: bool,
    session: Session,
    viewing: Viewing,
    /// The phase the last take saw, so every step that brings
    /// an edit to the user is told once, whatever made it.
    seen: Phase,
    refusal: Slot<ConfigsRefusal>,
    /// `None` in tests that need no reads.
    jobs: Option<Jobs>,
}

pub type ConfigsRefusal = Refused<Refusal>;

impl Default for Configs {
    fn default() -> Self {
        Self {
            catalog: Ok(ConfigFileCatalog::default()),
            listing: None,
            revision: 0,
            compared: 0,
            listing_asked: false,
            session: Session::default(),
            viewing: Viewing::default(),
            seen: Phase::Idle,
            refusal: Slot::default(),
            jobs: None,
        }
    }
}

impl Configs {
    pub const fn refusal(&self) -> Option<&ConfigsRefusal> {
        self.refusal.get()
    }

    /// A refused open, edit or view stays on the page until dismissed or
    /// the next one is taken.
    pub fn set_refusal(&mut self, refusal: Option<ConfigsRefusal>) {
        self.refusal.set(refusal);
    }

    pub fn new(setup: Option<ConfigsSetup>, ctx: egui::Context) -> Self {
        let Some(setup) = setup else {
            return Self::default();
        };

        let (jobs, catalog) = Jobs::new(setup, ctx);
        Self {
            catalog,
            jobs: Some(jobs),
            ..Self::default()
        }
    }

    pub const fn catalog(&self) -> &Result<ConfigFileCatalog, LoadProblem> {
        &self.catalog
    }

    /// The files of the catalog that exist, `None` before the first look.
    pub const fn listing(&self) -> Option<&Listing> {
        self.listing.as_ref()
    }

    /// Changes with every listing that lands. The catalog is read once,
    /// before any.
    pub const fn revision(&self) -> u64 {
        self.revision
    }

    /// Changes with every comparison that lands, and so with the changes
    /// the review shows.
    pub const fn compared(&self) -> u64 {
        self.compared
    }

    pub const fn session(&self) -> &Session {
        &self.session
    }

    pub const fn viewing(&self) -> &Viewing {
        &self.viewing
    }

    /// The file the user edited and has not written yet, so closing the
    /// window would drop the edit.
    pub const fn unapplied(&self) -> Option<&EditedFile> {
        match &self.session {
            Session::Comparing(edit, _)
            | Session::Rereading(Edited { edit, changes: _ })
            | Session::Review(Edited { edit, changes: _ }, _) => Some(&edit.path),
            Session::Idle
            | Session::Reading(_)
            | Session::Editing(_, _)
            | Session::Writing(_, _)
            | Session::Saved { path: _, backup: _ }
            | Session::Unchanged(_)
            | Session::Failed(_, _) => None,
        }
    }

    /// The window closes. The private copies go now, as one may hold the
    /// text of a file only root reads. It blocks, which the end of the
    /// app allows.
    pub fn leave(&self) {
        if let Some(jobs) = &self.jobs {
            jobs.clear_copies();
        }
    }

    /// The page shows: its first look lists the files.
    pub fn open(&mut self) {
        if self.listing.is_none() && !self.listing_asked {
            self.list();
        }
    }

    pub fn refresh(&mut self) {
        self.list();
    }

    /// Whether a listing is on its way.
    pub const fn reading(&self) -> bool {
        self.listing_asked
    }

    /// Opens the file of the user behind the row `key` in the desktop's
    /// app for it.
    ///
    /// # Errors
    ///
    /// [`Refusal::Unknown`] for a row that is no file of the user, or one that is
    /// gone.
    pub fn open_home(&self, key: &ConfigKey) -> Result<(), Refusal> {
        let target = self.target(key).ok_or(Refusal::Unknown)?;
        let jobs = self.jobs.as_ref().ok_or(Refusal::Unknown)?;
        jobs.open_home(&target)
            .then_some(())
            .ok_or(Refusal::Unknown)
    }

    /// One file is edited at a time. The file whose edit waits for review
    /// opens in the editor again.
    pub fn editable(&self, key: &ConfigKey) -> bool {
        let Session::Review(edited, _) = &self.session else {
            return self.session.is_free();
        };

        let file: Option<EditedFile> = self.target(key).and_then(|target| match target {
            ConfigEntryLocation::Root(path) => {
                WritableConfigPath::try_from(path).ok().map(Into::into)
            }
            ConfigEntryLocation::Home(path) => Some(path.into()),
        });

        file.as_ref() == Some(&edited.edit.path)
    }

    /// Starts the edit of the file behind the row `key`.
    ///
    /// # Errors
    ///
    /// [`Refusal::Busy`] while another edit is open, [`Refusal::Unknown`] for a row that is
    /// no file, [`Refusal::ReadOnly`] for a file the catalog only shows.
    pub fn edit(&mut self, key: &ConfigKey) -> Result<Option<Answer>, Refusal> {
        let file: EditedFile = match self.target(key).ok_or(Refusal::Unknown)? {
            // The row offers no edit. A caller that asks anyway learns why
            // before the user edits a copy the helper would never write.
            ConfigEntryLocation::Root(path) => WritableConfigPath::try_from(path)
                .map_err(|_read_only| Refusal::ReadOnly)?
                .into(),
            ConfigEntryLocation::Home(path) => path.into(),
        };

        let work = self.session.start(file)?;
        Ok(self.perform(work))
    }

    /// Reads the read-only file behind the row `key` for the view.
    ///
    /// # Errors
    ///
    /// [`Refusal::Unknown`] for a row with nothing to view, [`Refusal::Busy`] while a read
    /// for the view runs.
    pub fn view(&mut self, key: &ConfigKey) -> Result<(), Refusal> {
        let (Ok(catalog), Some(listing)) = (&self.catalog, &self.listing) else {
            return Err(Refusal::Unknown);
        };

        let path = view_target(catalog, listing, key).ok_or(Refusal::Unknown)?;
        let number = self.viewing.start(path.clone())?;
        if let Some(jobs) = &self.jobs {
            jobs.view(number, path);
        }

        Ok(())
    }

    /// The view closed. The text goes with it.
    pub fn close_view(&mut self) {
        self.viewing.close();
    }

    pub fn apply(&mut self) -> Option<Answer> {
        let work = self.session.apply()?;
        self.perform(work)
    }

    pub fn reread(&mut self) -> Option<Answer> {
        let work = self.session.reread()?;
        self.perform(work)
    }

    /// A running editor is stopped first.
    pub fn discard(&mut self) -> Option<Answer> {
        let work = self.session.discard()?;
        self.perform(work)
    }

    pub fn dismiss(&mut self) {
        self.session.dismiss();
    }

    fn target(&self, key: &ConfigKey) -> Option<ConfigEntryLocation> {
        let catalog = self.catalog.as_ref().ok()?;
        target_of(catalog, self.listing.as_ref()?, key)
    }

    fn list(&mut self) {
        if let (Some(jobs), Ok(catalog)) = (&self.jobs, &self.catalog) {
            jobs.list(catalog);
            self.listing_asked = true;
        }
    }

    /// Carries out what a step of the edit asks for: work on a thread
    /// here, or what the app does.
    fn perform(&self, work: Work) -> Option<Answer> {
        let jobs = self.jobs.as_ref();
        match work {
            Work::Fetch(path) => jobs.map(|jobs| jobs.fetch(path)).and(None),
            Work::RunEditor(editor, copy) => Some(run(edit_plan(editor, copy))),
            Work::Compare(copy, original) => {
                jobs.map(|jobs| jobs.compare(copy, original)).and(None)
            }
            Work::Reread(path, edited) => jobs.map(|jobs| jobs.reread(path, edited)).and(None),
            Work::Write(write) => Some(run(write_plan(write))),
            Work::RemoveCopy(copy) => jobs.map(|jobs| jobs.remove(copy)).and(None),
            Work::Cancel => Some(Answer::CancelRun),
        }
    }
}

#[cfg(any(test, feature = "testing"))]
impl Configs {
    pub fn showing(catalog: ConfigFileCatalog, listing: Listing) -> Self {
        Self {
            catalog: Ok(catalog),
            listing: Some(listing),
            ..Self::default()
        }
    }

    #[must_use = "returns the new value, the old one stays as it was"]
    pub fn with(mut self, session: Session, viewing: Viewing) -> Self {
        self.session = session;
        self.viewing = viewing;
        self
    }
}

/// The editor, or the write as root.
const fn run(plan: Plan) -> Answer {
    Answer::Run(Run::in_console(plan, Owner::Configs))
}
