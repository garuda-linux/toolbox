//! A change built onto the queue, as `queue add` puts it there.

use toolbox_core::domains::Packages;
use toolbox_core::features::together::settle;
use toolbox_core::{ChangeSet, ChangeView};
use toolbox_services::queue::edit::QueueEdit;
use toolbox_services::unprobed::UnprobedReads;
use toolbox_state::Snapshot;

use super::add::Queueable;
use super::build::{LiveReads, Sources, build};
use super::ready::HelperReads;
use super::store::Store;
use super::{Context, Failed, edit, ready, restored};
use crate::change::Refused;
use crate::out::OutputSettings;

#[derive(Debug)]
pub(super) struct Added {
    /// How many changes wait after it.
    pub waiting: usize,
    /// The queued changes it took back without one of its own, as a
    /// change opposite to a queued one does.
    pub taken_back: Vec<ChangeView>,
    pub before: ChangeSet,
}

/// `change` built onto the queue of `context`, with what comes along.
///
/// # Errors
///
/// As [`add_change`].
pub(super) fn queue_change(
    change: &Queueable<'_>,
    context: &Context<'_>,
    settings: OutputSettings,
) -> Result<Added, Failed> {
    let Context {
        store,
        catalogs,
        system,
        runtime,
        aur,
    } = *context;

    let reads = HelperReads { settings, aur };
    let sources = Sources {
        catalogs,
        system: &LiveReads { runtime, settings },
        aur,
    };

    add_change(store, system, |changes| {
        beside_builds(system, &reads, changes, |system, changes| {
            let before = changes.clone();
            build(change, &sources, system, changes)?;
            settle(&before, changes, &catalogs.switches(), system);
            Ok(())
        })
    })
}

/// # Errors
///
/// [`Failed`] for a refused change, one the queue has already, or a queue
/// that did not take it.
pub(super) fn add_change(
    store: &dyn Store,
    snapshot: &Snapshot,
    build: impl Fn(&mut ChangeSet) -> Result<(), Refused>,
) -> Result<Added, Failed> {
    store.hold().map_err(Failed::Store)?;
    let saved = store.saved().map_err(Failed::Store)?;
    let before = restored(&saved, snapshot)?;
    let mut after = restored(&saved, snapshot)?;

    if let Err(refused) = build(&mut after) {
        return Err(if queued_already(&before, &build) {
            Failed::Nothing
        } else {
            Failed::Refused(refused)
        });
    }

    let change = QueueEdit::between(&before, &after);
    if change.is_empty() && alone(build).is_none() {
        return Err(Failed::Met);
    }

    edit(store, &change)?;

    let taken_back = if change.add.is_empty() {
        before
            .views()
            .into_iter()
            .filter(|view| {
                change
                    .remove
                    .iter()
                    .any(|removal| removal.domain == view.domain && removal.key == view.key)
            })
            .collect()
    } else {
        Vec::new()
    };

    Ok(Added {
        waiting: after.len(),
        taken_back,
        before,
    })
}

/// Builds onto `changes`, a second time with the AUR's names when the
/// first one touched a package beside a queued AUR build. Only the names
/// tell what that build conflicts with, and reading them may download.
///
/// # Errors
///
/// As `build`.
fn beside_builds(
    snapshot: &Snapshot,
    reads: &dyn UnprobedReads,
    changes: &mut ChangeSet,
    build: impl Fn(&Snapshot, &mut ChangeSet) -> Result<(), Refused>,
) -> Result<(), Refused> {
    let before = changes.clone();
    build(snapshot, changes)?;
    if changes.queued::<Packages>() == before.queued::<Packages>() {
        return Ok(());
    }

    let Some(named) = ready::beside_builds(&before, snapshot, reads) else {
        return Ok(());
    };

    *changes = before;
    build(&named, changes)
}

/// What `build` queues onto an empty queue. `None` when it is refused or
/// the system is as it asks already.
fn alone(build: impl Fn(&mut ChangeSet) -> Result<(), Refused>) -> Option<ChangeSet> {
    let mut alone = ChangeSet::default();
    (build(&mut alone).is_ok() && !alone.is_empty()).then_some(alone)
}

/// Whether `queue` holds all that `build` queues, which an empty queue
/// tells: a domain may refuse a second wish of one name, such as a new
/// group.
fn queued_already(
    queue: &ChangeSet,
    build: impl Fn(&mut ChangeSet) -> Result<(), Refused>,
) -> bool {
    let Some(alone) = alone(build) else {
        return false;
    };

    let queued = queue.to_saved().changes;
    alone
        .to_saved()
        .changes
        .iter()
        .all(|change| queued.contains(change))
}
