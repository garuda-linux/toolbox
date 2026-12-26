//! The user's wishes that differ from the system: the queue the list
//! of changes shows and Apply turns into a plan. One queue per [`Domain`],
//! created on first use, so new domains need no registration here.

mod queue;
#[cfg(test)]
mod tests;

use core::any::{Any, TypeId};
use std::collections::HashMap;
use std::fmt;

use queue::{DomainQueue, Entry, Queue, is_done, is_satisfied};
use toolbox_plan::{PlannedAction, StepId};

use crate::Snapshot;
use crate::domain::{ChangeView, Domain, Staged};
use crate::domains::carried_by_builds;
use crate::features::Guard;
use crate::outcome::{Outcome, Owners, StepEnd};
use crate::saved::{SAVED_VERSION, SavedChanges};

#[derive(Default)]
pub struct ChangeSet {
    queues: HashMap<TypeId, Box<dyn Queue>>,
}

impl Clone for ChangeSet {
    fn clone(&self) -> Self {
        Self {
            queues: self
                .queues
                .iter()
                .map(|(id, queue)| (*id, queue.boxed_clone()))
                .collect(),
        }
    }
}

impl ChangeSet {
    /// Records the wish for `item`, replacing an earlier one and its outcome.
    /// A wish the system fulfils removes the item, so toggling twice leaves
    /// nothing queued. One that does not [`Domain::fits`] changes nothing.
    pub(crate) fn want<D>(&mut self, item: D::Item, wish: D::Wish, snapshot: &Snapshot)
    where
        D: Domain,
    {
        if !D::fits(&item, &wish) {
            tracing::warn!("ignored a wish of {} that names another target", D::ID);
            return;
        }

        if is_satisfied::<D>(&item, &wish, snapshot) {
            self.remove::<D>(&item);
            return;
        }

        if let Some(queue) = self.queue_mut::<D>() {
            queue.changes.insert(item, Entry::new(wish));
        }
    }

    /// A saved change. It comes back unless [`is_done`].
    pub(crate) fn restore<D>(
        &mut self,
        item: D::Item,
        wish: D::Wish,
        outcome: Outcome,
        snapshot: &Snapshot,
    ) where
        D: Domain,
    {
        if is_done::<D>(&item, &wish, outcome, snapshot) {
            self.remove::<D>(&item);
            return;
        }

        if let Some(queue) = self.queue_mut::<D>() {
            queue.changes.insert(item, Entry { wish, outcome });
        }
    }

    /// Takes the change of `item` out while `check` judges it against the
    /// rest of the queue, and puts it back as it was, its outcome
    /// included, when `check` allows it. A failed change stays queued
    /// even when the system shows its wish.
    ///
    /// # Errors
    ///
    /// The refusal of `check`, and then the change is gone.
    pub(crate) fn recheck<D, R>(
        &mut self,
        item: &D::Item,
        check: impl FnOnce(&D::Wish, &Self) -> Result<(), R>,
    ) -> Result<(), R>
    where
        D: Domain,
    {
        let Some(entry) = self
            .queue_mut::<D>()
            .and_then(|queue| queue.changes.remove(item))
        else {
            return Ok(());
        };

        check(&entry.wish, self)?;

        if let Some(queue) = self.queue_mut::<D>() {
            queue.changes.insert(item.clone(), entry);
        }

        Ok(())
    }

    /// Another wish for the queued `item`, whose outcome stays.
    pub(crate) fn replace_wish<D>(&mut self, item: &D::Item, wish: D::Wish)
    where
        D: Domain,
    {
        if let Some(entry) = self
            .queue_mut::<D>()
            .and_then(|queue| queue.changes.get_mut(item))
        {
            entry.wish = wish;
        }
    }

    pub fn wish<D>(&self, item: &D::Item) -> Option<&D::Wish>
    where
        D: Domain,
    {
        self.queue::<D>()?
            .changes
            .get(item)
            .map(|entry| &entry.wish)
    }

    /// The queued changes of `D` as they are held, for a caller that only
    /// reads them.
    pub fn queued_iter<D>(&self) -> impl Iterator<Item = (&D::Item, &D::Wish)>
    where
        D: Domain,
    {
        self.queue::<D>().into_iter().flat_map(|queue| {
            queue
                .changes
                .iter()
                .map(|(item, entry)| (item, &entry.wish))
        })
    }

    pub fn queued<D>(&self) -> Vec<(D::Item, D::Wish)>
    where
        D: Domain,
    {
        self.queued_iter::<D>()
            .map(|(item, wish)| (item.clone(), wish.clone()))
            .collect()
    }

    pub(crate) fn remove<D>(&mut self, item: &D::Item)
    where
        D: Domain,
    {
        if let Some(queue) = self.queue_mut::<D>() {
            queue.changes.remove(item);
        }
    }

    pub fn remove_key(&mut self, domain: &str, key: &str) -> bool {
        self.queue_of_mut(domain)
            .is_some_and(|queue| queue.remove_key(key))
    }

    /// Drops every change the system now fulfils, after an apply or when
    /// something outside the app changed the system. A change whose last
    /// apply failed or was cut off stays: its first step may show the wish
    /// while a later one never ran. Domains with [`Domain::SHOWN_IS_DONE`]
    /// are the exception.
    pub fn reconcile(&mut self, snapshot: &Snapshot) {
        #[expect(
            clippy::iter_over_hash_type,
            reason = "each queue looks at its own changes alone"
        )]
        for queue in self.queues.values_mut() {
            queue.reconcile(snapshot);
        }
    }

    /// Drops each [`Domain::ONE_OFF`] change whose actions are all in
    /// `done`, the steps that ended well. No probe sees that such work ran, so
    /// after an apply that stopped early this keeps the rest for a retry.
    pub fn drop_done_one_offs(&mut self, done: &[PlannedAction]) {
        for queue in self.queues.values_mut().filter(|queue| queue.one_off()) {
            queue.drop_done(done);
        }
    }

    /// Marks the changes the plan `owners` came with is about to carry out,
    /// in what is saved before the plan is sent. One that failed before
    /// stays failed.
    pub fn started(&mut self, owners: &Owners) {
        for (domain, key, _) in owners.outcomes(|_| StepEnd::NeverRan) {
            if let Some(queue) = self.queue_of_mut(domain) {
                queue.set_outcome(key, Outcome::Started);
            }
        }
    }

    /// Takes the marks of [`Self::started`] back. Each change has the
    /// outcome again that it has in `earlier`.
    pub fn unmark_started(&mut self, earlier: &Self) {
        for view in earlier.views() {
            if let Some(queue) = self.queue_of_mut(view.domain) {
                queue.unmark_started(&view.key, view.outcome);
            }
        }
    }

    /// Records how the plan `owners` came with ended for each change it
    /// carried out, `end` how each step did. One that failed or was cut off
    /// before stays so when none of its steps ran.
    pub fn finished(&mut self, owners: &Owners, end: impl Fn(StepId) -> StepEnd) {
        for (domain, key, outcome) in owners.outcomes(end) {
            if let Some(queue) = self.queue_of_mut(domain) {
                queue.set_outcome(key, outcome);
            }
        }
    }

    pub fn clear(&mut self) {
        self.queues.clear();
    }

    pub fn to_saved(&self) -> SavedChanges {
        SavedChanges {
            version: SAVED_VERSION,
            changes: self.in_plan_order().flat_map(Queue::save).collect(),
        }
    }

    pub fn views(&self) -> Vec<ChangeView> {
        self.in_plan_order().flat_map(Queue::views).collect()
    }

    pub fn len(&self) -> usize {
        self.queues.values().map(|queue| queue.len()).sum()
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// Whether a queued change is one `guard` may drop.
    pub(crate) fn waits_for(&self, guard: Guard) -> bool {
        self.queues
            .values()
            .any(|queue| queue.guards().names(guard) && queue.len() > 0)
    }

    /// Whether a change of the domain with the id `domain` is queued.
    #[cfg(any(test, feature = "testing"))]
    pub fn holds(&self, domain: &str) -> bool {
        self.queues
            .values()
            .any(|queue| queue.domain() == domain && queue.len() > 0)
    }

    /// The actions of every domain with the domain's id, sorted by their
    /// own stage. Ties keep the order of the domains (stage, then id) and
    /// of each domain's plan.
    pub(crate) fn actions(&self) -> Vec<(&'static str, PlannedAction)> {
        let elsewhere = carried_by_builds(self);
        let mut staged: Vec<(&'static str, Staged)> = self
            .in_plan_order()
            .flat_map(|queue| {
                let domain = queue.domain();
                queue
                    .plan(&elsewhere)
                    .into_iter()
                    .map(move |step| (domain, step))
            })
            .collect();

        staged.sort_by_key(|(_, step)| step.stage);
        staged
            .into_iter()
            .map(|(domain, step)| (domain, step.action))
            .collect()
    }

    /// The changes of `domain` that `action` of its plan carries out.
    pub(crate) fn keys_of(&self, domain: &str, action: &PlannedAction) -> Vec<String> {
        let elsewhere = carried_by_builds(self);
        self.queues
            .values()
            .filter(|queue| queue.domain() == domain)
            .flat_map(|queue| queue.keys_of(action, &elsewhere))
            .collect()
    }

    fn in_plan_order(&self) -> impl Iterator<Item = &dyn Queue> {
        let mut queues: Vec<&dyn Queue> = self.queues.values().map(AsRef::as_ref).collect();

        // Registered domains never share a stage (`domains/tests.rs`), so
        // the id only keeps test domains of one stage in a fixed order.
        queues.sort_by_key(|queue| (queue.stage(), queue.domain()));
        queues.into_iter()
    }

    fn queue_of_mut(&mut self, domain: &str) -> Option<&mut Box<dyn Queue>> {
        self.queues
            .values_mut()
            .find(|queue| queue.domain() == domain)
    }

    fn queue<D>(&self) -> Option<&DomainQueue<D>>
    where
        D: Domain,
    {
        self.queues
            .get(&TypeId::of::<D>())
            .and_then(|queue| <dyn Any>::downcast_ref(&**queue))
    }

    /// `None` only if the queue under `D`'s type id belongs to another
    /// domain, which `queue_mut` itself never stores.
    fn queue_mut<D>(&mut self) -> Option<&mut DomainQueue<D>>
    where
        D: Domain,
    {
        let queue: &mut dyn Any = &mut **self
            .queues
            .entry(TypeId::of::<D>())
            .or_insert_with(|| Box::new(DomainQueue::<D>::default()));

        let queue = queue.downcast_mut();

        if queue.is_none() {
            tracing::error!("the queue of {} holds another domain's changes", D::ID);
        }

        queue
    }
}

impl fmt::Debug for ChangeSet {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_list().entries(self.views()).finish()
    }
}
