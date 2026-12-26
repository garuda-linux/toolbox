//! One domain's queue, behind a trait so the change set holds every
//! domain in one map.

use core::any::Any;
use std::collections::{BTreeMap, BTreeSet};

use toolbox_plan::PlannedAction;

use crate::Snapshot;
use crate::domain::{ChangeView, Domain, Stage, Staged};
use crate::features::Guarded;
use crate::outcome::Outcome;
use crate::saved::SavedChange;

/// The changes that a step of another domain carries out, by domain and key.
pub(super) type Elsewhere<'a> = BTreeSet<(&'static str, &'a str)>;

/// `Any`, so the change set finds a domain's own queue behind the trait.
pub(super) trait Queue: Any + Send + Sync {
    fn domain(&self) -> &'static str;
    fn stage(&self) -> Stage;
    fn one_off(&self) -> bool;
    fn guards(&self) -> Guarded;
    fn len(&self) -> usize;
    fn reconcile(&mut self, snapshot: &Snapshot);
    fn drop_done(&mut self, done: &[PlannedAction]);
    /// Without the changes a step of another domain carries out.
    fn plan(&self, elsewhere: &Elsewhere<'_>) -> Vec<Staged>;
    fn views(&self) -> Vec<ChangeView>;
    fn keys_of(&self, action: &PlannedAction, elsewhere: &Elsewhere<'_>) -> Vec<String>;
    fn save(&self) -> Vec<SavedChange>;
    fn remove_key(&mut self, key: &str) -> bool;
    fn set_outcome(&mut self, key: &str, outcome: Outcome);
    fn unmark_started(&mut self, key: &str, earlier: Outcome);
    fn boxed_clone(&self) -> Box<dyn Queue>;
}

pub(super) struct DomainQueue<D>
where
    D: Domain,
{
    pub(super) changes: BTreeMap<D::Item, Entry<D::Wish>>,
}

#[derive(Clone)]
pub(super) struct Entry<W> {
    pub(super) wish: W,
    pub(super) outcome: Outcome,
}

impl<W> Entry<W> {
    pub(super) const fn new(wish: W) -> Self {
        Self {
            wish,
            outcome: Outcome::Untried,
        }
    }
}

impl<D> Default for DomainQueue<D>
where
    D: Domain,
{
    fn default() -> Self {
        Self {
            changes: BTreeMap::new(),
        }
    }
}

impl<D> DomainQueue<D>
where
    D: Domain,
{
    /// The changes the domain's own steps carry out.
    fn own_changes(&self, elsewhere: &Elsewhere<'_>) -> Vec<(&D::Item, &D::Wish)> {
        self.changes
            .iter()
            .filter(|(item, _)| !elsewhere.contains(&(D::ID, &*D::key(item))))
            .map(|(item, entry)| (item, &entry.wish))
            .collect()
    }

    fn outcome_mut(&mut self, key: &str) -> Option<&mut Outcome> {
        self.changes
            .iter_mut()
            .find(|(item, _)| D::key(item) == key)
            .map(|(_, entry)| &mut entry.outcome)
    }
}

impl<D> Queue for DomainQueue<D>
where
    D: Domain,
{
    fn domain(&self) -> &'static str {
        D::ID
    }

    fn stage(&self) -> Stage {
        D::STAGE
    }

    fn one_off(&self) -> bool {
        D::ONE_OFF
    }

    fn guards(&self) -> Guarded {
        D::GUARDS
    }

    fn len(&self) -> usize {
        self.changes.len()
    }

    fn reconcile(&mut self, snapshot: &Snapshot) {
        self.changes
            .retain(|item, entry| !is_done::<D>(item, &entry.wish, entry.outcome, snapshot));
    }

    /// Planned alone, each change names its own actions.
    fn drop_done(&mut self, done: &[PlannedAction]) {
        self.changes.retain(|item, entry| {
            !D::plan(&[(item, &entry.wish)])
                .iter()
                .all(|staged| done.contains(&staged.action))
        });
    }

    fn plan(&self, elsewhere: &Elsewhere<'_>) -> Vec<Staged> {
        let changes = self.own_changes(elsewhere);
        if changes.is_empty() {
            return Vec::new();
        }

        D::plan(&changes)
    }

    fn views(&self) -> Vec<ChangeView> {
        self.changes
            .iter()
            .map(|(item, entry)| ChangeView {
                domain: D::ID,
                key: D::key(item).into_owned(),
                summary: D::summary(item, &entry.wish),
                outcome: entry.outcome,
            })
            .collect()
    }

    /// An action that a plan without a change lacks is that change's, as
    /// the removal is of the packages it names. One that every such plan
    /// still holds, as `locale-gen`, belongs to all of them.
    fn keys_of(&self, action: &PlannedAction, elsewhere: &Elsewhere<'_>) -> Vec<String> {
        let changes = self.own_changes(elsewhere);
        let needs = |changed: &D::Item| {
            let others: Vec<(&D::Item, &D::Wish)> = changes
                .iter()
                .filter(|(item, _)| *item != changed)
                .copied()
                .collect();

            others.is_empty()
                || !D::plan(&others)
                    .iter()
                    .any(|staged| staged.action == *action)
        };

        let key = |item: &D::Item| D::key(item).into_owned();
        let items = || changes.iter().map(|(item, _)| *item);
        let own: Vec<String> = items().filter(|item| needs(item)).map(key).collect();

        if own.is_empty() {
            items().map(key).collect()
        } else {
            own
        }
    }

    fn save(&self) -> Vec<SavedChange> {
        self.changes
            .iter()
            .filter_map(|(item, entry)| {
                let key = D::key(item);
                let saved = |value: serde_json::Result<serde_json::Value>| {
                    value
                        .map_err(|error| {
                            tracing::warn!("skipped unsavable {key} of {}: {error}", D::ID);
                        })
                        .ok()
                };

                let item = saved(serde_json::to_value(item))?;
                let wish = saved(serde_json::to_value(&entry.wish))?;

                Some(SavedChange {
                    domain: D::ID.to_owned(),
                    item,
                    wish,
                    outcome: entry.outcome,
                })
            })
            .collect()
    }

    fn remove_key(&mut self, key: &str) -> bool {
        let found = self
            .changes
            .keys()
            .find(|item| D::key(item) == key)
            .cloned();

        found.is_some_and(|item| self.changes.remove(&item).is_some())
    }

    fn set_outcome(&mut self, key: &str, outcome: Outcome) {
        let Some(kept) = self.outcome_mut(key) else {
            return;
        };

        let nothing_ran = match outcome {
            Outcome::NotRun | Outcome::Started => true,
            Outcome::Untried | Outcome::Succeeded | Outcome::Failed { step: _ } => false,
        };

        if !nothing_ran || !kept.is_unfinished() {
            *kept = outcome;
        }
    }

    fn unmark_started(&mut self, key: &str, earlier: Outcome) {
        if let Some(kept) = self.outcome_mut(key)
            && kept.is_started()
        {
            *kept = earlier;
        }
    }

    fn boxed_clone(&self) -> Box<dyn Queue> {
        Box::new(Self {
            changes: self.changes.clone(),
        })
    }
}

/// Unknown state (no probe yet) never counts as fulfilled: the change stays.
pub(super) fn is_satisfied<D>(item: &D::Item, wish: &D::Wish, snapshot: &Snapshot) -> bool
where
    D: Domain,
{
    D::state(snapshot).is_some_and(|state| D::is_satisfied(item, wish, state))
}

/// Whether the change leaves the queue: the system shows its wish, and its
/// last plan finished or needs no second try ([`Domain::SHOWN_IS_DONE`]).
pub(super) fn is_done<D>(
    item: &D::Item,
    wish: &D::Wish,
    outcome: Outcome,
    snapshot: &Snapshot,
) -> bool
where
    D: Domain,
{
    (D::SHOWN_IS_DONE || !outcome.is_unfinished()) && is_satisfied::<D>(item, wish, snapshot)
}
