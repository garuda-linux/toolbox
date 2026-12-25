//! A change built onto the queue, as `queue add` puts it there.

use toolbox_cli::args::UnitChange;
use toolbox_core::domains::Packages;
use toolbox_core::features::boot::leaving_beside_default;
use toolbox_core::features::packages::aur::needing_orders;
use toolbox_core::features::together::settle;
use toolbox_core::{ChangeSet, ChangeView};
use toolbox_plan::UnitScope;
use toolbox_services::queue::edit::QueueEdit;
use toolbox_services::unprobed::{Needs, UnprobedReads, joined};
use toolbox_state::Snapshot;

use super::add::Queueable;
use super::build::{LiveReads, Sources, SystemReads, build};
use super::ready::HelperReads;
use super::store::Store;
use super::{Context, Failed, edit, restored};
use crate::change::{Refused, dead_link};
use crate::out::OutputSettings;

#[derive(Debug)]
pub(super) struct Added {
    /// The queued changes it took back without one of its own, as a
    /// change opposite to a queued one does.
    pub taken_back: Vec<ChangeView>,
    pub before: ChangeSet,
    pub after: ChangeSet,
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
    let live = LiveReads { runtime, settings };
    let sources = Sources {
        catalogs,
        system: &live,
        aur,
    };

    add_change(store, system, |changes| {
        beside_queue(system, &reads, changes, |system, changes| {
            let before = changes.clone();
            build(change, &sources, system, changes)?;
            settle(&before, changes, &catalogs.switches(), system);
            Ok(())
        })
    })
    .map_err(|failed| links_left(failed, change, &live))
}

/// `failed`, or the links a deleted unit file left behind when `change`
/// switches a unit off that is off already.
pub(super) fn links_left(
    failed: Failed,
    change: &Queueable<'_>,
    system: &dyn SystemReads,
) -> Failed {
    match (failed, change) {
        (Failed::Met, Queueable::Unit(UnitChange::Disable, args)) => {
            let scope = UnitScope::from_user(args.user);
            let links = system.links_left(scope, &args.unit);
            dead_link(scope, &args.unit, &links).map_or(Failed::Met, Failed::Refused)
        }
        (failed, _) => failed,
    }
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
    if change.is_empty() && is_met(build) {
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
        taken_back,
        before,
        after,
    })
}

/// Builds onto `changes`, a second time with what no probe reads when the
/// first one touched a package and a queued change may forbid it. Only the
/// AUR's names tell what a queued build conflicts with, and only the
/// systemd-boot menu whether a queued default entry is a removed kernel's.
/// The first may download, the second may ask for a password.
///
/// # Errors
///
/// As `build`.
pub(super) fn beside_queue(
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

    let leaving = leaving_beside_default(changes, snapshot);
    let needs = Needs {
        aur: !needing_orders(&before).is_empty(),
        loader: !leaving.is_subset(&leaving_beside_default(&before, snapshot)),
        ..Needs::default()
    };

    let Some(read) = joined(snapshot, needs, reads) else {
        return Ok(());
    };

    *changes = before;
    build(&read, changes)
}

/// What `build` queues onto an empty queue. `None` when it is refused or
/// the system is as it asks already.
fn alone(build: impl Fn(&mut ChangeSet) -> Result<(), Refused>) -> Option<ChangeSet> {
    let mut alone = ChangeSet::default();
    (build(&mut alone).is_ok() && !alone.is_empty()).then_some(alone)
}

/// Whether `build` finds nothing to do on an empty queue. One refused there
/// rests on what the queue holds, such as a default entry on a queued
/// `remember off`.
fn is_met(build: impl Fn(&mut ChangeSet) -> Result<(), Refused>) -> bool {
    let mut alone = ChangeSet::default();
    build(&mut alone).is_ok() && alone.is_empty()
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
