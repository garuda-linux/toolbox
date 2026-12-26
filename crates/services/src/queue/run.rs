//! The queue around a run of its own plan. The file says that the changes
//! are started before the first step may run, so a cut run is known at the
//! next start. The queue in memory keeps the outcomes from before.

use tokio::sync::oneshot;
use tokio::task::JoinHandle;
use toolbox_core::{ChangeSet, Owners, StepEnd};
use toolbox_plan::protocol::Mode;
use toolbox_plan::{Plan, PlannedAction, StepId};

use super::applying::Applying;
use super::{Queue, Storage};

/// What the apply service waits for around the queue's plan.
#[derive(Debug, Default)]
#[must_use = "the plan that goes out without it may run a step before the file says so"]
pub struct Marked {
    written: Option<JoinHandle<()>>,
    settled: Option<oneshot::Receiver<()>>,
}

impl Marked {
    /// For a plan of no queued change, or one its sender marked itself.
    pub fn nothing() -> Self {
        Self::default()
    }

    pub(crate) const fn new(written: JoinHandle<()>, settled: oneshot::Receiver<()>) -> Self {
        Self {
            written: Some(written),
            settled: Some(settled),
        }
    }

    /// Until the file holds the marks or could not take them. A queue that
    /// cannot be written keeps no system from its repair.
    pub(crate) async fn written(&mut self) {
        if let Some(written) = self.written.take()
            && let Err(error) = written.await
        {
            tracing::warn!("the queue is not marked as started: {error}");
        }
    }

    /// Until the file holds how the run ended, or nobody is left to write
    /// it. Another run that read the file before would take the changes for
    /// cut off.
    pub(crate) async fn settled(self) {
        if let Some(settled) = self.settled {
            // toolbox-lint: allow(discarded-result) The sender only ever goes, it sends nothing.
            settled.await.ok();
        }
    }
}

impl Queue {
    /// Apply is about to send `plan`, made of this queue. A plan that is not
    /// this queue's tells none of its changes how it went. A dry run marks
    /// none.
    pub fn sent(&mut self, plan: &Plan, mode: Mode) -> Marked {
        let (own, owners) = toolbox_core::planned(&self.changes);
        let is_own = own == *plan;
        if !is_own {
            tracing::warn!("the sent plan is not the queue's, its end marks no change");
        }

        if !is_own || mode.is_dry_run() {
            self.applying = Applying::Sent(plan.clone(), Owners::default());
            return Marked::nothing();
        }

        self.applying = Applying::Sent(plan.clone(), owners);

        match &self.storage {
            Storage::File(writer) => {
                let (unsettled, settled) = oneshot::channel();
                let written = writer.flush_soon(self.kept(), None);
                self.unsettled = Some(unsettled);
                Marked::new(written, settled)
            }
            Storage::Memory | Storage::Held(_) => Marked::nothing(),
        }
    }

    pub fn plan_started(&mut self) {
        self.applying = core::mem::take(&mut self.applying).started();
    }

    pub fn plan_refused(&mut self) {
        self.applying = core::mem::take(&mut self.applying).refused();

        if self.applying == Applying::None && self.unsettled.take().is_some() {
            self.save();
        }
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

        let Some(end) = end else {
            return;
        };

        let done: Vec<PlannedAction> = plan
            .steps()
            .iter()
            .filter(|step| end(step.id) == StepEnd::Well)
            .map(|step| step.action.clone())
            .collect();

        self.changes.finished(&owners, end);
        self.changes.drop_done_one_offs(&done);
        self.revision = self.revision.wrapping_add(1);

        if let Storage::File(writer) = &self.storage {
            drop(writer.flush_soon(self.changes.clone(), self.unsettled.take()));
        }
    }

    /// The queue as its file holds it, with the marks of a plan that is on
    /// its way.
    pub(super) fn kept(&self) -> ChangeSet {
        let mut kept = self.changes.clone();
        if let Some(owners) = self.applying.owners() {
            kept.started(owners);
        }

        kept
    }
}
