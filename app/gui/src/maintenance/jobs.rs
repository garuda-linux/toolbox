//! The Maintenance page's slow work: ranking the Chaotic-AUR mirrors and
//! copying settings from `/etc/skel`. Each runs on a blocking thread and
//! sends its result back for the next frame, which it wakes.

use core::sync::atomic::{AtomicBool, Ordering};
use std::fmt;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use tokio::runtime::Handle;
use toolbox_catalog::SkelEntry;
use toolbox_plan::Mirrorlist;
use toolbox_services::shelf::{Look, LookFailed};
use toolbox_system::mirrors::{MirrorRanking, RankError, StartError};
use toolbox_system::skel::shelf::{self, Outcome, Pending, SkelRow};

use crate::catalogs::Catalogs;
use crate::lane::Lane;

type Ranked = Result<Mirrorlist, RankError>;
type Looked = Result<Vec<Pending>, LookFailed>;
/// `Err` when the read of `/etc/skel` panicked.
type Offered = Result<Vec<SkelRow>, LookFailed>;

/// What the page's jobs need from outside.
pub struct MaintenanceSetup {
    pub runtime: Handle,
    /// Ranks the Chaotic-AUR mirrors. The self-test's stand-in asks no
    /// mirror.
    pub mirrors: Arc<dyn MirrorRanking>,
    /// Where reset settings go.
    pub home: PathBuf,
    /// Where they come from, `/etc/skel` outside tests.
    pub skel_root: PathBuf,
}

#[derive(Debug)]
pub struct Jobs {
    setup: MaintenanceSetup,
    ranked: Lane<Ranked>,
    reset: Lane<Outcome>,
    looked: Lane<(Look, Looked)>,
    offered: Lane<Offered>,
    checked: Lane<bool>,
    /// Stops the ranking under way, which kills rate-mirrors.
    cancel: Arc<AtomicBool>,
}

impl fmt::Debug for MaintenanceSetup {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("MaintenanceSetup")
            .field("home", &self.home)
            .field("skel_root", &self.skel_root)
            .finish_non_exhaustive()
    }
}

impl Drop for Jobs {
    fn drop(&mut self) {
        self.cancel_rank();
    }
}

impl Jobs {
    pub fn new(setup: MaintenanceSetup, ctx: egui::Context) -> Self {
        Self {
            ranked: Lane::new(setup.runtime.clone(), crate::waking::repaint(ctx.clone())),
            reset: Lane::new(setup.runtime.clone(), crate::waking::repaint(ctx.clone())),
            looked: Lane::new(setup.runtime.clone(), crate::waking::repaint(ctx.clone())),
            cancel: Arc::default(),
            offered: Lane::new(setup.runtime.clone(), crate::waking::repaint(ctx.clone())),
            checked: Lane::new(setup.runtime.clone(), crate::waking::repaint(ctx)),
            setup,
        }
    }

    /// A ranking that panicked counts as one that never started, so the
    /// page stops waiting for it.
    pub fn rank(&self) {
        let ranking = Arc::clone(&self.setup.mirrors);
        let cancel = Arc::clone(&self.cancel);
        cancel.store(false, Ordering::Relaxed);
        self.ranked.blocking(
            (),
            move || ranking.rank(&cancel),
            |ranked| ranked.unwrap_or(Err(RankError::NotStarted(StartError::Panicked))),
        );
    }

    /// Stops the ranking under way. Its result comes back as
    /// [`RankError::Cancelled`].
    pub(super) fn cancel_rank(&self) {
        self.cancel.store(true, Ordering::Relaxed);
    }

    /// A reset that panicked counts as one that failed for every entry.
    pub fn reset(&self, entries: Vec<SkelEntry>) {
        let stopped = Outcome::stopped(&entries);
        let (skel_root, home) = (self.setup.skel_root.clone(), self.setup.home.clone());
        self.reset.blocking(
            (),
            move || shelf::reset(&entries, &skel_root, &home),
            |outcome| outcome.unwrap_or(stopped),
        );
    }

    /// Compares the files of `entries` in the home with `/etc/skel`, off
    /// the frame. A look that panicked is logged and fails.
    pub fn look(&self, look: Look, entries: Vec<SkelEntry>) {
        let (skel_root, home) = (self.setup.skel_root.clone(), self.setup.home.clone());
        self.looked.blocking(
            (),
            move || {
                entries
                    .iter()
                    .flat_map(|entry| shelf::pending(entry, &skel_root, &home))
                    .collect()
            },
            move |files| {
                let files = files.map_err(|error| {
                    tracing::error!("comparing the settings with /etc/skel failed: {error}");
                    LookFailed
                });

                (look, files)
            },
        );
    }

    /// Reads what `/etc/skel` offers for the skel catalog, off the frame.
    pub fn offer(&self, catalogs: Arc<Catalogs>) {
        let skel_root = self.setup.skel_root.clone();
        self.offered.blocking(
            (),
            move || {
                catalogs
                    .skel
                    .as_ref()
                    .map(|catalog| shelf::offered(catalog, &skel_root))
                    .unwrap_or_default()
            },
            |rows| {
                rows.map_err(|error| {
                    tracing::error!("reading the default settings failed: {error}");
                    LookFailed
                })
            },
        );
    }

    /// Asks the disk whether `program` is there, off the frame.
    pub fn check(&self, program: &'static str, exists: fn(&Path) -> bool) {
        self.checked.blocking(
            (),
            move || exists(Path::new(program)),
            |found| found.unwrap_or(false),
        );
    }

    pub fn checked(&self) -> Option<bool> {
        self.checked.last_landed()
    }

    pub fn offered(&self) -> Option<Offered> {
        self.offered.last_landed()
    }

    pub fn ranked(&self) -> Option<Ranked> {
        self.ranked.last_landed()
    }

    pub(super) fn looked(&self) -> Option<(Look, Looked)> {
        self.looked.last_landed()
    }

    pub(super) fn reset_outcome(&self) -> Option<Outcome> {
        self.reset.last_landed()
    }
}
