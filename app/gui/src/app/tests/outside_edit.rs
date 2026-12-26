//! A command read the system itself before it handed its change over, so
//! the window's older reading never takes the change for done.

use std::path::PathBuf;
use std::sync::{Arc, mpsc};

use egui_kittest::Harness;
use egui_kittest::kittest::Queryable as _;
use parking_lot::Mutex;
use tempfile::TempDir;
use tokio::runtime::Runtime;
use toolbox_core::ChangeSet;
use toolbox_core::domains::Packages;
use toolbox_core::testing::Queue as _;
use toolbox_instance::bus::queue::{Answered, Ask, Desk as _, Question};
use toolbox_plan::Toggle;
use toolbox_services::queue::edit::QueueEdit;
use toolbox_services::testing::until;
use toolbox_state::Snapshot;

use super::launch;
use super::orders::{click_apply, plan_sent, queued};
use super::settle::{cowsay, gated, land_first_read, system};
use crate::app::{App, SessionPorts, Setup, SystemPorts};
use crate::instance::Arrivals;
use crate::queue::{Flushed, Queue, Restored, store};
use crate::waking::Wake;

struct Window {
    harness: Harness<'static, App>,
    arrivals: Arc<Arrivals>,
    /// What the next released read finds.
    state: Arc<Mutex<Snapshot>>,
    release: mpsc::Sender<()>,
    _runtime: Runtime,
}

impl Window {
    /// `garuda-toolbox queue add packages install cowsay`.
    fn add_cowsay(&mut self) {
        let (ask, mut answered) = Ask::new(adding_cowsay());
        self.arrivals.ask(ask);

        self.harness.step();
        assert_eq!(answered.try_recv(), Ok(Ok(Answered::Edited)));
    }

    /// `garuda-toolbox queue show`.
    fn show_queue(&mut self) {
        let (ask, mut answered) = Ask::new(Question::Changes);
        self.arrivals.ask(ask);

        self.harness.step();
        assert!(matches!(answered.try_recv(), Ok(Ok(Answered::Changes(_)))));
    }

    fn land_read(&mut self) {
        let seen = Arc::clone(self.harness.state().reading.latest().unwrap());
        self.release.send(()).unwrap();
        until("the read never landed", || {
            self.harness.step();
            let now = self.harness.state().reading.latest().unwrap();
            !Arc::ptr_eq(now, &seen)
        });
    }

    fn queued(&self) -> usize {
        self.harness.state().queue.changes().len()
    }
}

/// A window whose queue is kept in a file.
struct Kept {
    harness: Harness<'static, App>,
    path: PathBuf,
    _alive: (TempDir, Runtime),
}

pub(super) fn adding_cowsay() -> Question {
    let mut wanted = ChangeSet::default();
    wanted.want::<Packages>(cowsay(), Toggle::On, &Snapshot::default());
    let edit = QueueEdit::between(&ChangeSet::default(), &wanted);
    Question::Edit(edit.to_text().unwrap())
}

/// A window that read cowsay as installed.
fn window() -> Window {
    let runtime = Runtime::new().unwrap();
    let state = Arc::new(Mutex::new(system(&[cowsay()])));
    let probed = Arc::clone(&state);
    let (release, snapshot) = gated(&runtime, move || probed.lock().clone());
    let arrivals = Arc::new(Arrivals::new(crate::command::channel().0));
    let mut harness = launch(Setup {
        system: SystemPorts {
            snapshot: Some(snapshot),
            ..SystemPorts::default()
        },
        session: SessionPorts {
            arrivals: Some(Arc::clone(&arrivals)),
            ..SessionPorts::default()
        },
        ..Setup::default()
    });

    land_first_read(&mut harness, &release);

    Window {
        harness,
        arrivals,
        state,
        release,
        _runtime: runtime,
    }
}

/// `changes` restored from the file at the path, which lives as long as the
/// folder and the runtime.
pub(super) fn kept_queue(changes: ChangeSet) -> (Queue, PathBuf, (TempDir, Runtime)) {
    let folder = TempDir::new().unwrap();
    let path = folder.path().join("changes.json");
    store(&path, &changes.to_saved()).unwrap();
    let runtime = Runtime::new().unwrap();
    let queue = Queue::with_file(
        changes,
        path.clone(),
        runtime.handle(),
        Wake::none(),
        Restored::Whole,
    );

    (queue, path, (folder, runtime))
}

fn kept_window(names: &[&str]) -> Kept {
    let (queue, path, alive) = kept_queue(queued(names));
    let harness = launch(Setup {
        queue,
        ..Setup::default()
    });

    Kept {
        harness,
        path,
        _alive: alive,
    }
}

/// Queued in this session, so no guard of a restored queue holds it back.
pub(super) fn queue_cowsay(queue: &mut Queue) {
    queue.edit(&Snapshot::default(), |changes, system| {
        changes.want::<Packages>(cowsay(), Toggle::On, system);
    });
}

fn shows_what_changed(harness: &Harness<'static, App>) {
    let app = harness.state();
    assert_eq!(
        app.toasts.texts(),
        ["The queue was changed outside this window."]
    );
    let left: Vec<String> = app.queue.views().into_iter().map(|view| view.key).collect();
    assert_eq!(left, ["paru-git"]);
    assert!(!plan_sent(harness));
}

/// Another window took the change back and queued its own. Apply shows
/// that first and never runs what is gone.
#[test]
fn apply_stops_for_a_queue_another_window_changed() {
    let mut window = kept_window(&["octopi-git"]);

    store(&window.path, &queued(&["paru-git"]).to_saved()).unwrap();
    click_apply(&mut window.harness);

    shows_what_changed(&window.harness);
}

/// The writer task has the file for the length of a write, so the window
/// cannot tell yet what another one did to it.
#[test]
fn apply_waits_while_the_queue_is_written() {
    let mut window = kept_window(&[]);
    queue_cowsay(&mut window.harness.state_mut().queue);
    assert_eq!(window.harness.state().queue.flush().unwrap(), Flushed::Kept);

    let writing = window.harness.state().queue.writing().unwrap();
    let task = writing.hold();

    store(&window.path, &queued(&["paru-git"]).to_saved()).unwrap();
    click_apply(&mut window.harness);
    window.harness.step();
    assert!(!plan_sent(&window.harness));

    drop(task);
    until("the other window's change never came", || {
        window.harness.step();
        !window.harness.state().toasts.texts().is_empty()
    });
    shows_what_changed(&window.harness);
}

/// The change queued last is still being written when Apply is clicked.
#[test]
fn an_apply_that_waited_for_the_write_runs() {
    let mut window = kept_window(&[]);
    let writing = window.harness.state().queue.writing().unwrap();
    let task = writing.hold();
    queue_cowsay(&mut window.harness.state_mut().queue);

    click_apply(&mut window.harness);
    window.harness.step();
    assert!(!plan_sent(&window.harness));

    drop(task);
    until("the plan was never sent", || {
        window.harness.step();
        plan_sent(&window.harness)
    });

    window.harness.step();
    assert!(window.harness.get_by_label("Hide the Console").is_focused());
}

#[test]
fn a_package_removed_in_a_terminal_is_queued_again_from_there() {
    let mut window = window();
    *window.state.lock() = system(&[]);

    window.add_cowsay();
    assert_eq!(window.queued(), 1);

    window.land_read();
    assert_eq!(window.queued(), 1);
}

#[test]
fn a_change_the_fresh_read_finds_done_leaves_the_queue() {
    let mut window = window();

    window.add_cowsay();
    window.land_read();

    assert_eq!(window.queued(), 0);
}

#[test]
fn a_read_that_began_before_the_change_does_not_settle_it() {
    let mut window = window();
    window.harness.state().read_system();
    until("the read never started", || {
        window.harness.step();
        window.harness.state().reading.is_loading()
    });

    window.add_cowsay();
    window.land_read();
    assert_eq!(window.queued(), 1, "that read is older than the change");

    *window.state.lock() = system(&[]);
    window.land_read();
    assert_eq!(window.queued(), 1);
}

/// The command reads the system afresh and leaves out what is done, so the
/// window beside it must not go on listing that.
#[test]
fn a_command_that_shows_the_queue_makes_the_window_read_too() {
    let mut window = window();
    *window.state.lock() = system(&[]);
    window.add_cowsay();
    window.land_read();
    assert_eq!(window.queued(), 1);

    *window.state.lock() = system(&[cowsay()]);
    window.show_queue();
    window.land_read();

    assert_eq!(window.queued(), 0);
}
