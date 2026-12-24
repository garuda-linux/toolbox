//! The Users and groups page's own state: the lock flags the helper read
//! from `/etc/shadow`, and the password or account run the page started.
//!
//! The flags are asked once the page opens, on Refresh, and after a plan
//! as soon as the page is in view. Every read is a pkexec run, which may
//! ask for a password, so no other page asks and at most one read is in
//! flight.

mod edits;
mod homes;
#[cfg(test)]
mod tests;

use core::sync::atomic::{AtomicBool, Ordering};
use std::collections::BTreeMap;
use std::fmt;
use std::sync::Arc;

use tokio::runtime::Handle;
use toolbox_core::features::users::run::{PageRun, RunKind};
use toolbox_plan::{Toggle, UserName};
use toolbox_services::locks::Locks;
use toolbox_state::accounts::AccountLockFlags;
use toolbox_system::pkexec::HelperError;
use toolbox_system::{LockError, LockSource};

pub use self::homes::GoneUser;
use self::homes::Homes;
use crate::lane::Asked;
use crate::refused::{Refused, Slot};

pub type UsersRefusal = Refused<toolbox_core::features::users::Refusal>;

type Answer = Result<BTreeMap<UserName, Toggle>, LockError>;

pub struct UsersSetup {
    pub runtime: Handle,
    pub locks: Arc<dyn LockSource>,
}

#[derive(Debug, Default)]
pub struct Users {
    locks: Locks,
    /// A plan ran since `locks` were read. The page still shows them, the
    /// guards no longer trust them.
    stale: bool,
    run: PageRun,
    refusal: Slot<UsersRefusal>,
    /// `None` in tests that need no reads.
    reads: Option<Asked<Answer>>,
    homes: Option<Homes>,
}

/// Ends the read under way when the window closes, so no password dialog
/// outlives the app.
#[derive(Default)]
struct CancelOnDrop(Arc<AtomicBool>);

impl fmt::Debug for UsersSetup {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("UsersSetup").finish_non_exhaustive()
    }
}

impl Drop for CancelOnDrop {
    fn drop(&mut self) {
        self.0.store(true, Ordering::Relaxed);
    }
}

impl Users {
    pub fn new(setup: Option<UsersSetup>, ctx: egui::Context) -> Self {
        let homes = setup
            .as_ref()
            .map(|setup| Homes::new(setup.runtime.clone(), crate::waking::repaint(ctx.clone())));

        Self {
            homes,
            reads: setup.map(|setup| {
                let cancel = CancelOnDrop::default();

                Asked::new(
                    setup.runtime.clone(),
                    crate::waking::repaint(ctx),
                    move |lane| {
                        let source = Arc::clone(&setup.locks);
                        let cancel = Arc::clone(&cancel.0);
                        lane.blocking(
                            (),
                            move || source.locks(&cancel),
                            |answer| answer.unwrap_or(Err(LockError::Failed(HelperError::Stopped))),
                        );
                    },
                )
            }),
            ..Self::default()
        }
    }

    pub const fn locks(&self) -> &Locks {
        &self.locks
    }

    pub const fn run(&self) -> &PageRun {
        &self.run
    }

    pub const fn refusal(&self) -> Option<&UsersRefusal> {
        self.refusal.get()
    }

    /// For a run the page starts at once, which App sends.
    pub fn set_refusal(&mut self, refusal: Option<UsersRefusal>) {
        self.refusal.set(refusal);
    }

    /// The snapshot part the guards check, `None` while unknown.
    pub fn flags(&self) -> Option<AccountLockFlags> {
        if self.stale { None } else { self.locks.flags() }
    }

    pub fn open(&mut self) {
        if self.locks == Locks::NotAsked || (self.stale && !self.reading()) {
            self.read();
        }
    }

    /// For Refresh, because a lock set outside the app shows in no probe.
    pub fn refresh(&mut self) {
        self.read();
    }

    /// Whether the accounts are read.
    pub fn reading(&self) -> bool {
        self.reads.as_ref().is_some_and(Asked::running)
    }

    pub fn started(&mut self, kind: RunKind, user: UserName) {
        self.run = PageRun::sent(kind, user);
    }

    pub fn dismiss_run(&mut self) {
        self.run = PageRun::None;
    }

    /// Looks whether the home folder of `user`, who is gone, is still
    /// there, for [`Self::gone_users`].
    pub fn look_for_home(&self, user: UserName) {
        if let Some(homes) = &self.homes {
            homes.look_for(user);
        }
    }

    /// The gone users whose home folder was looked for since the last call.
    pub fn gone_users(&self) -> Vec<GoneUser> {
        self.homes.as_ref().map(Homes::found).unwrap_or_default()
    }

    fn read(&mut self) {
        let Some(reads) = &mut self.reads else {
            return;
        };

        if reads.read() && !matches!(self.locks, Locks::Known(_)) {
            self.locks = Locks::Loading;
        }
    }
}

#[cfg(any(test, feature = "testing"))]
impl Users {
    pub fn showing(locks: Locks, run: PageRun) -> Self {
        Self {
            locks,
            run,
            ..Self::default()
        }
    }
}
