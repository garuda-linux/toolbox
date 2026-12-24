//! Queued changes that hang together.
//!
//! The queue holds single changes and does not know which click brought them.
//! What belongs to a change follows from the catalogs, the kernels, the groups,
//! the locales and the services of packages, so every way to take a change back
//! asks here: a page, the list of the changes and the command line.

#[cfg(test)]
mod tests;

use toolbox_catalog::ToggleCatalog;

use super::packages::clash;
use super::packages::queue::Refusal;
use super::toggles::Subject;
use super::{Refused, kernels, locales, toggles, users};
use crate::{ChangeSet, ChangeView, Snapshot};

/// Takes the change `key` of `domain` back with everything that came
/// along with it. Returns what left the queue, in plan order.
///
/// # Errors
///
/// [`Refusal`] when what stays queued needs the change, and `changes` stay
/// as they are.
pub fn take_back(
    domain: &str,
    key: &str,
    catalogs: &[&ToggleCatalog],
    snapshot: &Snapshot,
    changes: &mut ChangeSet,
) -> Result<Vec<ChangeView>, Refused<Refusal, Subject>> {
    let mut next = changes.clone();
    next.remove_key(domain, key);
    let gone = settle(changes, &mut next, catalogs, snapshot);
    clash::commit(changes, next, snapshot)?;
    Ok(gone)
}

/// Takes back what came along with the changes `before` held and
/// `changes` does not. A partner another change needs stays. Returns all
/// that left the queue, in plan order.
///
/// The queue cannot tell a partner the user queued before on its own from
/// one the change brought, so both leave, as with Unqueue on a switch.
pub fn settle(
    before: &ChangeSet,
    changes: &mut ChangeSet,
    catalogs: &[&ToggleCatalog],
    snapshot: &Snapshot,
) -> Vec<ChangeView> {
    let mut left = gone(before, changes);

    loop {
        toggles::follow(before, changes, catalogs, snapshot);
        kernels::follow(before, changes);
        users::follow(before, changes, snapshot);
        locales::follow(before, changes, snapshot);
        clash::follow(before, changes, snapshot);

        let now = gone(before, changes);
        if now.len() == left.len() {
            return now;
        }

        left = now;
    }
}

/// The changes of `before` whose item `after` holds no wish for.
fn gone(before: &ChangeSet, after: &ChangeSet) -> Vec<ChangeView> {
    let kept = after.views();

    before
        .views()
        .into_iter()
        .filter(|view| {
            !kept
                .iter()
                .any(|other| other.domain == view.domain && other.key == view.key)
        })
        .collect()
}
