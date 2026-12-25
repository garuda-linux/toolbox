//! The queued changes. They are kept in `toolbox-config`'s
//! `changes.json`, so a queue survives a restart.

mod answer;
mod applying;
pub mod clicked;
mod dropped;
pub mod edit;
mod file;
mod held;
mod outside;
#[cfg(test)]
mod tests;

use std::path::PathBuf;

use tokio::runtime::Handle;
use toolbox_core::features::{Guard, Refusal, Unchecked, may_plan};
use toolbox_core::{
    ChangeSet, ChangeView, Domains, Owners, RestoreError, SavedChanges, StepEnd, domains,
};
use toolbox_plan::{Plan, PlannedAction, StepId};
use toolbox_state::Snapshot;

pub use self::answer::Console;
use self::applying::Applying;
pub use self::dropped::{Dropped, gone_users, home_stays};
use self::edit::QueueEdit;
use self::file::Writer;
#[cfg(any(test, feature = "testing", feature = "selftest"))]
pub use self::file::lock;
pub use self::file::{Restored, applied_elsewhere, aside_path, keep_aside, lock_path, read, store};
use self::held::Held;
pub use self::outside::Looked;
use crate::waking::Wake;

/// The queue file was not written. The queue stays in memory, so only a
/// restart loses it.
#[derive(Debug, thiserror::Error)]
#[error("cannot keep the queued changes in {}: {error}", path.display())]
pub struct NotKeptError {
    pub path: PathBuf,
    pub error: std::io::Error,
}

#[derive(Debug)]
pub struct Queue {
    changes: ChangeSet,
    storage: Storage,
    /// The pages' guards the queue has not met yet. The queue restored
    /// from `changes.json` came before the first snapshot, so each guard
    /// runs once, with the first snapshot that holds what it checks.
    unchecked: Unchecked,
    /// Counts the changes to the queue and to its waiting guards, so pages
    /// tell a new queue from the one their rows were built from without
    /// comparing it.
    revision: u64,
    applying: Applying,
}

#[derive(Debug)]
enum Storage {
    /// Never written, for tests and a window without a state folder.
    Memory,
    File(Writer),
    /// The file `queue apply` in a terminal holds. The queue stays in
    /// memory until the run ends.
    Held(Held),
}

impl Queue {
    /// A queue that is never written: changes the user queued in this
    /// session, which met every guard when they were queued.
    pub fn in_memory(changes: ChangeSet) -> Self {
        Self {
            unchecked: Unchecked::default(),
            changes,
            storage: Storage::Memory,
            revision: 0,
            applying: Applying::None,
        }
    }

    /// [`Queue::in_memory`] as a restored queue, whose guards still wait.
    #[cfg(any(test, feature = "testing"))]
    pub fn restored_in_memory(changes: ChangeSet) -> Self {
        Self {
            unchecked: unchecked(&changes),
            ..Self::in_memory(changes)
        }
    }

    /// A queue written to `path` after every change. One task writes, so
    /// writes keep their order, and a burst of changes is written once.
    /// A failed write wakes the window through `wake`.
    pub fn with_file(
        changes: ChangeSet,
        path: PathBuf,
        runtime: &Handle,
        wake: Wake,
        restored: Restored,
    ) -> Self {
        let writer = Writer::spawn(changes.clone(), path, runtime, wake, restored);

        Self {
            unchecked: unchecked(&changes),
            changes,
            storage: Storage::File(writer),
            revision: 0,
            applying: Applying::None,
        }
    }

    /// An empty queue in memory while `queue apply` holds the file at
    /// `path`. A task tries the lock, and [`Queue::freed`] takes the file
    /// back once the run ended.
    pub fn held(path: PathBuf, runtime: &Handle, wake: Wake) -> Self {
        Self {
            storage: Storage::Held(Held::watch(path, runtime, wake)),
            ..Self::in_memory(ChangeSet::default())
        }
    }

    /// Once the held file is free: its changes join what the window queued
    /// meanwhile, which wins over the file's wish for the same thing, and
    /// the queue is written to the file from then on. The problems are the
    /// changes that did not come back, empty when all did. `None` while
    /// the file is held or for a queue that never was.
    pub fn freed(&mut self) -> Option<Vec<RestoreError>> {
        let Storage::Held(watch) = &self.storage else {
            return None;
        };

        let (changes, mut problems) = watch.freed()?;
        let Storage::Held(held) = core::mem::replace(&mut self.storage, Storage::Memory) else {
            return None;
        };

        let (path, runtime, wake) = held.into_parts();
        let own = self.changes.to_saved();
        let mut kept = Self::with_file(changes, path, &runtime, wake, Restored::of(&problems));

        match domains::all() {
            Ok(domains) => {
                let lost = domains.restore(&mut kept.changes, &own, &Snapshot::default());
                problems.extend(lost);
            }
            Err(error) => tracing::error!("the change domains are broken: {error}"),
        }

        kept.unchecked = unchecked(&kept.changes);
        kept.revision = self.revision;
        let had_own = !own.changes.is_empty();
        *self = kept;
        self.revision = self.revision.wrapping_add(1);

        if had_own {
            self.save();
        }

        Some(problems)
    }

    /// The newest failed write since the last call, so the window tells
    /// of a burst of failures once. A writer task that stopped is started
    /// once more first.
    pub fn not_kept(&mut self) -> Option<NotKeptError> {
        match &mut self.storage {
            Storage::File(writer) => writer.failure(),
            Storage::Memory | Storage::Held(_) => None,
        }
    }

    /// Writes the queue on the calling thread, for the window's close.
    ///
    /// # Errors
    ///
    /// [`NotKeptError`] when the file cannot be written.
    pub fn flush(&self) -> Result<(), NotKeptError> {
        match &self.storage {
            Storage::File(writer) => writer.flush(&self.changes),
            Storage::Memory | Storage::Held(_) => Ok(()),
        }
    }

    /// Drops what `snapshot` shows the system already fulfils (an apply
    /// that worked, or a change made outside the app), and what a page's
    /// guard refuses once the snapshot holds what it checks. Returns what
    /// the user would not know of otherwise.
    pub fn meet(&mut self, snapshot: &Snapshot) -> Vec<Dropped> {
        let before = self.changes.to_saved();
        let waited = self.unchecked.clone();

        // The queue's own run removes its users too, and the helper names
        // the home folder that stays. A change may also show as done
        // between two of its steps, and the second may still fail.
        let gone = if self.applying == Applying::None {
            let gone = gone_users(&self.changes, snapshot);
            self.changes.reconcile(snapshot);
            gone
        } else {
            Vec::new()
        };

        let mut rejected = self.unchecked.recheck(&mut self.changes, snapshot);

        // A read during the run may show an account half done, or a unit
        // that a package is about to bring.
        if self.applying == Applying::None {
            rejected.extend(
                self.unchecked
                    .recheck_deletable(&mut self.changes, snapshot),
            );
        }

        self.settle(&before, &waited);

        gone.into_iter()
            .map(Dropped::Home)
            .chain(rejected.into_iter().map(Dropped::Rejected))
            .collect()
    }

    /// Lets feature logic change several wishes against `snapshot` at
    /// once. The file is written once, and only when the queue changed.
    pub fn edit<R>(
        &mut self,
        snapshot: &Snapshot,
        edit: impl FnOnce(&mut ChangeSet, &Snapshot) -> R,
    ) -> R {
        let before = self.changes.to_saved();
        let result = edit(&mut self.changes, snapshot);

        self.save_if_changed(&before);

        result
    }

    pub const fn changes(&self) -> &ChangeSet {
        &self.changes
    }

    pub fn views(&self) -> Vec<ChangeView> {
        self.changes.views()
    }

    /// Takes an edit from a command or another window. The next
    /// [`Queue::meet`] settles it and runs every page's guard once more, so
    /// it needs a snapshot read after this.
    fn take(&mut self, edit: &QueueEdit, domains: &Domains) {
        let before = self.changes.to_saved();
        let waited = self.unchecked.clone();
        for problem in edit.apply(&mut self.changes, domains, &Snapshot::default()) {
            tracing::warn!("dropped a change from outside: {problem}");
        }

        self.unchecked = Unchecked::all();
        self.settle(&before, &waited);
    }

    pub fn clear(&mut self) {
        self.changes.clear();
        self.save();
    }

    /// # Errors
    ///
    /// While a page's guard has not checked a restored change yet, or while
    /// a queued AUR build has no build order yet.
    pub fn ready(&self) -> Result<(), Refusal> {
        may_plan(&self.unchecked, &self.changes)
    }

    /// The guards that hold a restored change back until the snapshot
    /// holds their part, so the window asks for the parts a page reads.
    pub fn holding(&self) -> impl Iterator<Item = Guard> + '_ {
        self.unchecked.holding(&self.changes)
    }

    /// The steps that carry out the queue, in the planner's order.
    ///
    /// # Errors
    ///
    /// While a page's guard has not checked a restored change yet: the
    /// plan could run what that page refuses.
    pub fn plan(&self) -> Result<Plan, Refusal> {
        self.ready()?;
        Ok(toolbox_core::plan(&self.changes))
    }

    /// Apply sent `plan`, made of this queue. A plan that is not this
    /// queue's tells none of its changes how it went.
    pub fn sent(&mut self, plan: &Plan) {
        let (own, owners) = toolbox_core::planned(&self.changes);
        let owners = if own == *plan {
            owners
        } else {
            tracing::warn!("the sent plan is not the queue's, its end marks no change");
            Owners::default()
        };

        self.applying = Applying::Sent(plan.clone(), owners);
    }

    pub fn plan_started(&mut self) {
        self.applying = core::mem::take(&mut self.applying).started();
    }

    pub fn plan_refused(&mut self) {
        self.applying = core::mem::take(&mut self.applying).refused();
    }

    /// After the queue's plan: each change learns from `end` (`None`
    /// in a dry run) how its steps went. One-off changes (DKMS builds,
    /// accounts, maintenance) whose steps ended well leave the queue.
    /// The end of another plan changes nothing. Desired state stays until a
    /// snapshot shows the system fulfils it and its plan finished.
    pub fn plan_finished(&mut self, end: Option<&dyn Fn(StepId) -> StepEnd>) {
        let Some((plan, owners)) = self.applying.finished() else {
            return;
        };

        if let Some(end) = end {
            let done: Vec<PlannedAction> = plan
                .steps()
                .iter()
                .filter(|step| end(step.id) == StepEnd::Well)
                .map(|step| step.action.clone())
                .collect();

            self.changes.finished(&owners, end);
            self.changes.drop_done_one_offs(&done);
        }

        self.save();
    }

    pub const fn revision(&self) -> u64 {
        self.revision
    }

    fn save(&mut self) {
        self.revision = self.revision.wrapping_add(1);
        if let Storage::File(writer) = &self.storage {
            writer.send(self.changes.clone());
        }
    }

    fn save_if_changed(&mut self, before: &SavedChanges) {
        if self.changes.to_saved() != *before {
            self.save();
        }
    }

    /// [`Queue::save_if_changed`], and a new revision when only the
    /// waiting guards changed, as [`Queue::ready`] and [`Queue::holding`]
    /// read them.
    fn settle(&mut self, before: &SavedChanges, waited: &Unchecked) {
        if self.changes.to_saved() != *before {
            self.save();
            return;
        }

        if self.unchecked != *waited {
            self.revision = self.revision.wrapping_add(1);
        }
    }
}

/// Every guard waits for a queue that came in before the system was read.
fn unchecked(changes: &ChangeSet) -> Unchecked {
    if changes.is_empty() {
        Unchecked::default()
    } else {
        Unchecked::all()
    }
}
