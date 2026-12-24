//! `queue apply`: the plan of the queue, carried out and settled, as the
//! window's Apply does it.

#[cfg(test)]
mod tests;

use std::fs::File;
use std::path::Path;

use tokio::runtime::Handle;
use toolbox_cli::Exit;
use toolbox_cli::args::{Confirm, QueueCommand};
use toolbox_core::features::Rejected;
use toolbox_core::{ChangeSet, StepEnd, planned};
use toolbox_plan::{Plan, PlannedAction};
use toolbox_services::queue::edit::{QueueEdit, Removal};
use toolbox_state::Snapshot;
use toolbox_system::{Paru, RouteSource as _, SystemRoute};

use super::said::say;
use super::store::{Store, open};
use super::{Context, Failed, edit, homes, ready, restore, settle, snapshot};
use crate::out::{Out, OutputSettings, warn};
use crate::terminal::Terminal;
use crate::{apply, interrupt, root};

/// The lock of the run `command` is about to start, `None` for one that
/// changes no system.
///
/// # Errors
///
/// The exit of a signal that came while it waited, or of a queue that the
/// window holds or that cannot be reached.
pub(super) fn alone(
    command: &QueueCommand,
    queue: &Path,
    runtime: &Handle,
    out: &mut Out<'_>,
) -> Result<Option<File>, Exit> {
    let changes_system = matches!(command, QueueCommand::Apply(confirm) if !confirm.dry_run);
    if !changes_system {
        return Ok(None);
    }

    let store = open(runtime, queue.to_owned(), out.settings())
        .map_err(|problem| Failed::Store(problem).say(out))?;

    held_alone(&*store, |settings| apply::hold_run(runtime, settings), out)
}

/// The lock `hold` waits for, never asked for while the window holds the
/// queue of `store`.
///
/// # Errors
///
/// [`Exit::Unavailable`] for the window's queue, or the exit of `hold`.
fn held_alone(
    store: &dyn Store,
    hold: impl FnOnce(OutputSettings) -> Result<Option<File>, Exit>,
    out: &mut Out<'_>,
) -> Result<Option<File>, Exit> {
    if store.in_window() {
        return Err(held_by_window(out));
    }

    hold(out.settings())
}

fn held_by_window(out: &mut Out<'_>) -> Exit {
    say(
        out,
        "the window holds the queue, so only the window applies it",
        "apply it in the window, or close the window",
    );

    Exit::Unavailable
}

/// The window's queue belongs to the window, so a change never runs twice.
/// The caller holds the run lock of [`alone`].
pub(super) fn apply_queue(confirm: Confirm, context: &Context<'_>, out: &mut Out<'_>) -> Exit {
    let Context {
        store,
        catalogs,
        system,
        runtime,
        aur,
    } = *context;

    if store.in_window() {
        return held_by_window(out);
    }

    let reads = ready::HelperReads {
        settings: out.settings(),
        aur,
    };

    let restored = held(store, system, confirm, out);
    let runnable = restored.and_then(|queue| runnable(queue, context, &reads, confirm, out));
    let changes = match runnable {
        Ok(changes) => changes,
        Err(exit) => return exit,
    };

    let (planned, owners) = planned(&changes);
    let launcher = root::launcher(out.settings());
    let dry_run = confirm.dry_run || launcher.mode().is_dry_run();
    let ended = apply::carry_out_steps(
        planned.clone(),
        confirm,
        None,
        runtime.handle(),
        launcher,
        &mut Terminal {
            color: out.settings().color,
        },
        out,
    );

    if !settles(dry_run, &ended) {
        return ended.exit;
    }

    let done = done_actions(&planned, &ended);
    let settling = settle(
        store,
        &ready::after(snapshot(catalogs), &changes, &reads),
        &owners,
        |step| ended.end_of(step),
        &done,
    );

    settled(ended.exit, settling, out)
}

/// The queue restored against `system`. It is held from the read to the
/// settled write, so a window that starts meanwhile neither restores nor
/// applies what runs here. Its emptiness is told before the restore,
/// which leaves out what the system met meanwhile: a queue of those is as
/// asked already, not empty.
fn held(
    store: &dyn Store,
    system: &Snapshot,
    confirm: Confirm,
    out: &mut Out<'_>,
) -> Result<ChangeSet, Exit> {
    let saved = store
        .hold()
        .and_then(|()| store.saved())
        .map_err(|problem| Failed::Store(problem).say(out))?;

    if saved.changes.is_empty() {
        return Err(empty(confirm, out));
    }

    let queued = restore(&saved, &Snapshot::default()).map_err(|failed| failed.say(out))?;
    for home in homes::left(&queued, system, Path::new("/")) {
        warn(out.settings(), &home);
    }

    restore(&saved, system).map_err(|failed| failed.say(out))
}

/// The `restored` queue after every guard and with its build orders, or how
/// the command ends: a guard still waits, only changes that cannot run are
/// queued, a build has no order, or a signal came.
fn runnable(
    restored: ChangeSet,
    context: &Context<'_>,
    reads: &ready::HelperReads<'_>,
    confirm: Confirm,
    out: &mut Out<'_>,
) -> Result<ChangeSet, Exit> {
    let checked = ready::checked(restored, context.system, reads)
        .map_err(|refusal| ready::refused(refusal, out))?;

    let nothing_runs = ready::say_left_out(&checked, out);
    if !confirm.dry_run {
        take_out(context.store, &checked.rejected).map_err(|failed| failed.say(out))?;
    }

    if let Some(exit) = nothing_runs {
        return Err(exit);
    }

    let mut changes = checked.changes;
    let sudo = root::through_sudo(out.settings());
    let route = SystemRoute::system().route();
    let paru = Paru::default();
    ready::prepared(&mut changes, (context.system, reads), sudo, route, &paru)
        .map_err(|refused| Failed::Refused(refused).say(out))?;

    // The run counts signals from its own start, so one that came during
    // these reads would not stop it.
    interrupt::heard().map_or(Ok(changes), |signal| Err(signal.exit()))
}

/// The rejected changes leave the saved queue once they are told, as they
/// leave the window's.
pub(super) fn take_out(store: &dyn Store, rejected: &[Rejected]) -> Result<(), Failed> {
    if rejected.is_empty() {
        return Ok(());
    }

    let removals = rejected
        .iter()
        .map(|gone| Removal {
            domain: gone.domain.to_owned(),
            key: gone.key.clone(),
        })
        .collect();

    edit(store, &QueueEdit::removing(removals))
}

fn empty(confirm: Confirm, out: &mut Out<'_>) -> Exit {
    apply::say_nothing(confirm, "Nothing to do: the queue is empty.", out)
}

/// A run that worked fails when its changes stay queued, as the next apply
/// would plan them again. A run that failed keeps its own exit.
fn settled(run: Exit, settling: Result<(), Failed>, out: &mut Out<'_>) -> Exit {
    match settling {
        Ok(()) => run,
        Err(failed) if run == Exit::Success => failed.say(out),
        Err(failed) => {
            failed.say(out);
            run
        }
    }
}

/// Whether the run changed what the queue should hold. A plan that was
/// declined before it started ran nothing. One declined at the review of an
/// AUR build ran the steps before it.
const fn settles(dry_run: bool, ended: &apply::Ended) -> bool {
    let some_ended = !ended.succeeded.is_empty() || !ended.skipped.is_empty();
    let never_started = matches!(ended.exit, Exit::Declined | Exit::NeedsYes | Exit::Usage);

    !dry_run && (some_ended || !never_started)
}

/// The actions of the steps of `planned` that ended well. A step that found
/// nothing to do is one, or its one-off change would wait for ever.
fn done_actions(planned: &Plan, ended: &apply::Ended) -> Vec<PlannedAction> {
    planned
        .steps()
        .iter()
        .filter(|step| ended.end_of(step.id) == StepEnd::Well)
        .map(|step| step.action.clone())
        .collect()
}
