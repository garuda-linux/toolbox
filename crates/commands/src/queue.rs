//! `garuda-toolbox queue`: the window's queue on the command line. While
//! the window runs, every edit goes to it over the session bus and it
//! queues the change as a click would. Otherwise the command edits
//! `changes.json`, which the window restores at its next start.

mod add;
mod added;
mod build;
mod homes;
mod ready;
mod run;
mod said;
mod show;
mod store;
#[cfg(test)]
mod tests;

use tokio::runtime::Runtime;
use toolbox_aur::AurSource;
use toolbox_catalog::ToggleCatalog;
use toolbox_cli::Exit;
use toolbox_cli::args::{QueueAdd, QueueCommand};
use toolbox_cli::confirm::{Asking, Typed};
use toolbox_config::Paths;
use toolbox_core::domains::Packages;
use toolbox_core::features::Unchecked;
use toolbox_core::features::together::take_back;
use toolbox_core::{ChangeSet, ChangeView, Domain as _, Owners, SavedChanges, StepEnd, domains};
use toolbox_plan::{PlannedAction, StepId, Toggle};
use toolbox_services::catalogs::Catalogs;
use toolbox_services::queue::edit::QueueEdit;
use toolbox_services::unprobed::UnprobedReads;
use toolbox_state::Snapshot;

use self::added::{Added, queue_change};
use self::said::{changes, done, say, waiting, words};
use self::show::Unpicked;
use self::store::{Store, StoreError};
use super::change::Refused;
use super::out::warn;
use super::terminal::Terminal;
use super::{catalogs, packages, root, snapshot, spinner};
use crate::interrupt::{self, Ask, asked};
use crate::out::Out;
use crate::packages::kept_package;

#[derive(Clone, Debug)]
pub enum Failed {
    /// The change's own command would refuse it the same way.
    Refused(Refused),
    Unpicked(Unpicked),
    Store(StoreError),
    /// No absolute `HOME` or `XDG_STATE_HOME`, so the queue has no file.
    Homeless,
    /// The queue holds the change already.
    Nothing,
    /// The system is as the change asks, so the queue takes nothing.
    Met,
}

#[derive(Clone, Copy)]
struct Context<'a> {
    store: &'a dyn Store,
    catalogs: &'a Catalogs,
    system: &'a Snapshot,
    runtime: &'a Runtime,
    /// Read only by an AUR install, which may download once a day.
    aur: &'a dyn AurSource,
}

pub fn command(command: QueueCommand, runtime: &Runtime, out: &mut Out<'_>) -> Exit {
    // Before the system read, so its spinner does not stand above the error.
    let Some(path) = Paths::from_process().staged_changes_file() else {
        return Failed::Homeless.say(out);
    };

    // Before the system and the queue are read, as the run it waits for
    // changes both.
    let _alone = match run::alone(&command, &path, runtime.handle(), out) {
        Ok(lock) => lock,
        Err(exit) => return exit,
    };

    let catalogs = catalogs();
    let mut system = spinner::while_reading(out.spin(), || snapshot(&catalogs));
    if let Some(signal) = interrupt::heard() {
        return signal.exit();
    }

    root::sudo_route(out.settings(), &mut system);

    let store = match store::open(runtime.handle(), path, out.settings()) {
        Ok(store) => store,
        Err(problem) => return Failed::Store(problem).say(out),
    };

    let aur = packages::aur_copy();
    let context = Context {
        store: &*store,
        catalogs: &catalogs,
        system: &system,
        runtime,
        aur: &aur,
    };

    match command {
        QueueCommand::Show(read) => show::print(&*store, &system, read, out),
        QueueCommand::Add(args) => add(&args, &context, out),
        QueueCommand::Remove(args) => remove(args.change.as_str(), &context, out),
        QueueCommand::Clear(args) => clear(
            &*store,
            |out| {
                let mut terminal = Terminal {
                    color: out.settings().color,
                };

                asked(
                    &mut terminal,
                    Asking::of_yes(args.yes),
                    Ask::CONTINUE,
                    runtime.handle(),
                    out,
                )
            },
            out,
        ),
        QueueCommand::Apply(confirm) => run::apply_queue(confirm, &context, out),
    }
}

fn remove(selector: &str, context: &Context<'_>, out: &mut Out<'_>) -> Exit {
    let reads = ready::HelperReads {
        settings: out.settings(),
        aur: context.aur,
    };

    let removed = remove_change(
        context.store,
        context.system,
        &context.catalogs.switches(),
        &reads,
        selector,
    );

    match removed {
        Ok((taken, left)) => done(&took_back(&taken, left), left, context.store, out),
        Err(failed) => failed.say(out),
    }
}

fn took_back(taken: &[ChangeView], left: usize) -> String {
    let words = words();
    let taken: Vec<String> = taken.iter().map(|view| words(&view.summary)).collect();
    format!("Took back {}, {}", taken.join(", "), waiting(left))
}

/// An empty queue has nothing to take back, so nothing is asked.
fn clear(
    store: &dyn Store,
    ask: impl FnOnce(&mut Out<'_>) -> Option<Exit>,
    out: &mut Out<'_>,
) -> Exit {
    let saved = store.saved().map_err(Failed::Store);
    match saved.and_then(|saved| restored(&saved, &Snapshot::default())) {
        Ok(changes) if changes.is_empty() => {
            writeln!(out, "Nothing to do: the queue is empty.");
            return Exit::Success;
        }
        Ok(_) => {}
        Err(failed) => return failed.say(out),
    }

    if let Some(exit) = ask(out) {
        return exit;
    }

    match clear_all(store) {
        Ok(count) => done(&format!("Took back {}", changes(count)), 0, store, out),
        Err(failed) => failed.say(out),
    }
}

/// The queue as the window would show it against `snapshot`, after every
/// page's guard.
///
/// # Errors
///
/// As [`restore`].
fn restored(saved: &SavedChanges, snapshot: &Snapshot) -> Result<ChangeSet, Failed> {
    let mut changes = restore(saved, snapshot)?;
    Unchecked::all().recheck(&mut changes, snapshot);
    Ok(changes)
}

/// The queue `saved` against `snapshot`, before any page's guard.
///
/// # Errors
///
/// [`StoreError::Domains`] when the build's domains do not fit together.
fn restore(saved: &SavedChanges, snapshot: &Snapshot) -> Result<ChangeSet, Failed> {
    let domains = domains::all().map_err(|error| Failed::Store(StoreError::Domains(error)))?;
    let mut changes = ChangeSet::default();
    for problem in domains.restore(&mut changes, saved, snapshot) {
        tracing::warn!("dropped a queued change: {problem}");
    }

    Ok(changes)
}

/// The change taken back and what came along with it, and how many
/// are left.
///
/// # Errors
///
/// [`Failed`] for no such change, one the queue needs, or a queue that did
/// not take it back.
fn remove_change(
    store: &dyn Store,
    snapshot: &Snapshot,
    catalogs: &[&ToggleCatalog],
    reads: &dyn UnprobedReads,
    selector: &str,
) -> Result<(Vec<ChangeView>, usize), Failed> {
    store.hold().map_err(Failed::Store)?;
    let before = restored(&store.saved().map_err(Failed::Store)?, snapshot)?;
    let rows = show::rows(&before.views(), words());
    let picked = show::pick(&rows, selector).map_err(Failed::Unpicked)?;

    let named = (picked.domain == Packages::ID)
        .then(|| ready::beside_builds(&before, snapshot, reads))
        .flatten();

    let system = named.as_ref().unwrap_or(snapshot);
    let mut after = before.clone();
    let taken = take_back(&picked.domain, &picked.key, catalogs, system, &mut after).map_err(
        |refused| {
            let along = Some(refused.subject.as_str());
            Failed::Refused(kept_package(&picked.key, refused.refusal, along))
        },
    )?;

    edit(store, &QueueEdit::between(&before, &after))?;
    Ok((taken, after.len()))
}

/// Takes back every change, also those the system fulfils by now.
///
/// # Errors
///
/// [`Failed::Nothing`] for an empty queue, or a queue that did not take
/// it back.
fn clear_all(store: &dyn Store) -> Result<usize, Failed> {
    store.hold().map_err(Failed::Store)?;
    let changes = restored(&store.saved().map_err(Failed::Store)?, &Snapshot::default())?;
    let removals = changes
        .views()
        .into_iter()
        .map(toolbox_services::queue::edit::Removal::from)
        .collect();

    edit(store, &QueueEdit::removing(removals))?;
    Ok(changes.len())
}

/// After a run, as the window does: each change the plan of `owners`
/// carried out learns how it went from `end`. What `after` shows
/// done and its plan finished leaves the queue, and the one-off work
/// whose actions are in `done`, the steps that ended well.
///
/// # Errors
///
/// [`Failed::Store`] when the queue could not be written.
fn settle(
    store: &dyn Store,
    after: &Snapshot,
    owners: &Owners,
    end: impl Fn(StepId) -> StepEnd,
    done: &[PlannedAction],
) -> Result<(), Failed> {
    let before = restored(&store.saved().map_err(Failed::Store)?, &Snapshot::default())?;
    let mut left = before.clone();
    left.finished(owners, end);
    left.reconcile(after);
    left.drop_done_one_offs(done);

    match edit(store, &QueueEdit::between(&before, &left)) {
        Ok(()) | Err(Failed::Nothing) => Ok(()),
        Err(failed) => Err(failed),
    }
}

fn edit(store: &dyn Store, edit: &QueueEdit) -> Result<(), Failed> {
    if edit.is_empty() {
        return Err(Failed::Nothing);
    }

    store.edit(edit).map_err(Failed::Store)
}

fn add(args: &QueueAdd, context: &Context<'_>, out: &mut Out<'_>) -> Exit {
    let Context {
        store,
        catalogs,
        system,
        runtime,
        aur: _,
    } = *context;

    let command = match args.command() {
        Ok(command) => command,
        Err(error) => return crate::start::parse_failed(error),
    };

    let change = match add::queueable(&command) {
        Ok(change) => change,
        Err(not) => {
            let (error, hint) = not.words();
            say(out, error, hint);
            return Exit::Usage;
        }
    };

    if let Some(exit) = change
        .typed(system)
        .and_then(|typed| name_typed(&typed, runtime, out))
    {
        return exit;
    }

    if change.names_packages() {
        packages::warn_unread_of(out.settings(), system);
    }

    let Added {
        waiting: left,
        taken_back,
        before,
    } = match queue_change(&change, context, out.settings()) {
        Ok(added) => added,
        Err(failed) => return failed.say(out),
    };

    for note in change
        .left_out(system, &before)
        .into_iter()
        .chain(needed_notes(&change, system, &before))
        .chain(aur_note(&change, system))
        .chain(change.rivals_staying(catalogs, system, &before))
    {
        warn(out.settings(), &note);
    }

    let said = if taken_back.is_empty() {
        format!("Queued, {}", waiting(left))
    } else {
        took_back(&taken_back, left)
    };

    done(&said, left, store, out)
}

/// A change with a risk goes on once its name is typed.
fn name_typed(typed: &Typed, runtime: &Runtime, out: &mut Out<'_>) -> Option<Exit> {
    let mut terminal = Terminal {
        color: out.settings().color,
    };

    asked(
        &mut terminal,
        Asking::Ask,
        Ask::Typed(typed),
        runtime.handle(),
        out,
    )
}

/// What still needs the packages of a removal, unless it is queued to go.
fn needed_notes(change: &add::Queueable<'_>, system: &Snapshot, before: &ChangeSet) -> Vec<String> {
    let add::Queueable::Package(args, Toggle::Off) = change else {
        return Vec::new();
    };

    packages::still_needed(&args.packages, system, before)
}

/// The note of an AUR install queued on the old paru path, with the reason.
fn aur_note(change: &add::Queueable<'_>, system: &Snapshot) -> Option<String> {
    let add::Queueable::Install(args) = change else {
        return None;
    };

    if !args.aur {
        return None;
    }

    system
        .part::<toolbox_state::aur::AurRoute>()
        .and_then(packages::aur::old_path_note)
}
