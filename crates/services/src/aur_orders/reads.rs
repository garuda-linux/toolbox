//! When the window reads the build orders: one read at a time, started
//! for a queued build that no read named yet, and again for every apply.

#[cfg(test)]
mod tests;

use std::collections::BTreeSet;

use toolbox_core::ChangeSet;
use toolbox_core::domains::waiting_orders;
use toolbox_core::features::packages::aur::needing_orders;
use toolbox_plan::PackageName;
use toolbox_state::Snapshot;

use super::{NoOrder, Orders, fill_changes};

/// Which builds a read is asked for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ask {
    /// Every queued build, as an apply or Read again asks.
    Every,
    /// Only a waiting build no read named yet.
    Waiting,
}

/// The read state of the build orders. A read names every queued build
/// that needs an order, so the builds of one read share its run.
#[derive(Debug, Default)]
pub struct OrderReads {
    read: Option<Ask>,
    /// The builds a read already named. A build without an order stays
    /// waiting and is not asked again until an apply or Read again asks.
    named: BTreeSet<PackageName>,
    missing: Vec<(PackageName, NoOrder)>,
    /// Counts the changes to `missing`, so the window tells a new list
    /// from the one its texts were built from without comparing it.
    revision: u64,
    /// The builds the last read took out of the queue, until they are told.
    dropped: Vec<PackageName>,
}

impl OrderReads {
    /// The builds the next read names, when one should start now.
    pub fn ask(&mut self, changes: &ChangeSet, ask: Ask) -> Option<Vec<PackageName>> {
        let queued = needing_orders(changes);
        let waiting = waiting_orders(changes);

        self.named.retain(|name| queued.contains(name));
        let known = self.missing.len();
        self.missing.retain(|(name, _)| waiting.contains(name));
        if self.missing.len() != known {
            self.revision = self.revision.wrapping_add(1);
        }

        if self.read.is_some() {
            return None;
        }

        let wanted = match ask {
            Ask::Every => !queued.is_empty(),
            Ask::Waiting => waiting.iter().any(|name| !self.named.contains(name)),
        };

        if !wanted {
            return None;
        }

        self.read = Some(ask);
        self.named.extend(queued.iter().cloned());
        Some(queued)
    }

    /// The read of the last [`Self::ask`] came back with `orders`. A build
    /// that left the queue meanwhile is not put back. A build that has an
    /// order keeps it when paru could not be asked, except for an apply,
    /// which runs no order of an earlier read. Returns what that read was
    /// asked for.
    pub fn landed(
        &mut self,
        changes: &mut ChangeSet,
        snapshot: &Snapshot,
        mut orders: Orders,
    ) -> Option<Ask> {
        let ask = self.read.take();
        if ask == Some(Ask::Waiting) {
            let waiting = waiting_orders(changes);
            orders.retain(|(name, outcome)| {
                !matches!(outcome, Err(NoOrder::Unread(_))) || waiting.contains(name)
            });
        }

        let missing = fill_changes(changes, snapshot, orders);

        let waiting = waiting_orders(changes);
        let (dropped, missing): (Vec<_>, Vec<_>) = missing
            .into_iter()
            .partition(|(_, reason)| matches!(reason, NoOrder::Missing(_)));

        self.dropped
            .extend(dropped.into_iter().map(|(name, _)| name));
        self.missing = missing
            .into_iter()
            .filter(|(name, _)| waiting.contains(name))
            .collect();
        self.revision = self.revision.wrapping_add(1);
        ask
    }

    /// The builds that left the queue as the AUR cannot build them, once.
    pub fn take_dropped(&mut self) -> Vec<PackageName> {
        core::mem::take(&mut self.dropped)
    }

    /// The last read could not run at all. No order came back, and no
    /// build is asked again on its own. Returns what that read was asked for.
    pub const fn failed(&mut self) -> Option<Ask> {
        self.read.take()
    }

    pub const fn running(&self) -> bool {
        self.read.is_some()
    }

    /// Why each waiting build has no order, from the last read.
    pub fn missing(&self) -> &[(PackageName, NoOrder)] {
        &self.missing
    }

    pub const fn revision(&self) -> u64 {
        self.revision
    }
}
