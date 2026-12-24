//! What the Boot options page keeps between frames: the boot menu as last
//! read, the refused edit with its value, a kernel the Kernels page
//! proposed as the default, and the file chooser's answer.
//!
//! The menu may need the root helper, so it is read on a blocking thread
//! and only while a page that shows it is open, never at start.

mod edits;
mod jobs;
#[cfg(test)]
mod tests;

use std::sync::Arc;

use jobs::Jobs;
pub use jobs::{BootSetup, Chosen, FileChooser, FileKind, Picked};
use toolbox_gui_kit::row_cache::Same;
use toolbox_plan::PackageName;
use toolbox_services::boot_menu::Menu;
use toolbox_state::boot::CurrentLoader;

use crate::refused::{Refused, Slot};

/// An edit the page did not queue, with the value as the user gave it.
pub type BootRefusal = Refused<toolbox_core::features::boot::edit::EditCode>;

#[derive(Debug, Default)]
pub struct Boot {
    /// Shared, so the page tells a new menu from the one its entry list
    /// was built from without comparing them.
    menu: Arc<Menu>,
    /// A plan ran since the menu was read.
    stale: bool,
    /// `None` in tests that need no jobs: nothing is read or chosen.
    jobs: Option<Jobs>,
    refusal: Slot<BootRefusal>,
    proposal: Option<PackageName>,
    chooser: Chooser,
}

/// The file dialog. `Failed` lasts until the next one is asked for.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Chooser {
    #[default]
    Idle,
    /// A second dialog would drop the first one's answer.
    Open,
    Failed,
}

impl Boot {
    pub fn new(setup: Option<BootSetup>, ctx: egui::Context) -> Self {
        Self {
            jobs: setup.map(|setup| Jobs::new(setup, ctx)),
            ..Self::default()
        }
    }

    pub fn menu(&self) -> &Menu {
        &self.menu
    }

    /// The menu as last read, as an identity a row cache keys on.
    pub fn menu_identity(&self) -> Same<Menu> {
        Same::of(&self.menu)
    }

    pub fn open(&mut self, readable: bool) {
        if readable && (*self.menu == Menu::NotAsked || (self.stale && !self.reading())) {
            self.read();
        }
    }

    /// The snapshot part a loader change compares with, `None` while
    /// unknown.
    pub fn loader(&self) -> Option<CurrentLoader> {
        let menu = self.menu.sdboot().filter(|_| !self.stale)?;
        Some(CurrentLoader(menu.settings.clone()))
    }

    /// Reads the menu again, if the page ever asked for it.
    pub fn refresh(&mut self) {
        if *self.menu != Menu::NotAsked {
            self.read();
        }
    }

    /// Asks the desktop for a file of `kind`, unless its dialog is open
    /// already. Its answer comes from
    /// [`crate::page_service::PageService::take`].
    pub fn choose(&mut self, kind: FileKind, title: &str, filter: &str) {
        if self.choosing() {
            return;
        }

        if let Some(jobs) = &self.jobs {
            self.chooser = Chooser::Open;
            jobs.choose(kind, title.to_owned(), filter.to_owned());
        }
    }

    pub const fn choosing(&self) -> bool {
        matches!(self.chooser, Chooser::Open)
    }

    pub const fn chooser_failed(&self) -> bool {
        matches!(self.chooser, Chooser::Failed)
    }

    /// Whether the menu is read.
    pub fn reading(&self) -> bool {
        self.jobs.as_ref().is_some_and(Jobs::reading)
    }

    pub const fn refusal(&self) -> Option<&BootRefusal> {
        self.refusal.get()
    }

    pub fn set_refusal(&mut self, refusal: Option<BootRefusal>) {
        self.refusal.set(refusal);
    }

    pub const fn proposal(&self) -> Option<&PackageName> {
        self.proposal.as_ref()
    }

    pub fn propose(&mut self, kernel: Option<PackageName>) {
        self.proposal = kernel;
    }

    fn read(&mut self) {
        let Some(jobs) = &mut self.jobs else {
            return;
        };

        if !jobs.read_menu() {
            return;
        }

        // The last menu stays on screen while it is read again.
        if !matches!(*self.menu, Menu::Read(_)) {
            self.menu = Arc::new(Menu::Loading);
        }
    }
}

#[cfg(any(test, feature = "testing"))]
impl Boot {
    pub fn showing(
        menu: Menu,
        refusal: Option<BootRefusal>,
        proposal: Option<PackageName>,
    ) -> Self {
        let mut boot = Self {
            menu: Arc::new(menu),
            proposal,
            ..Self::default()
        };

        boot.set_refusal(refusal);
        boot
    }

    #[cfg(test)]
    #[must_use = "returns the new value, the old one stays as it was"]
    pub const fn with_failed_chooser(mut self) -> Self {
        self.chooser = Chooser::Failed;
        self
    }
}
