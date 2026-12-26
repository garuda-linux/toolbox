//! `queue apply` in a terminal held the queue at start. The window keeps
//! an empty queue until the run ends, then takes the file back.

use egui_kittest::Harness;
use egui_kittest::kittest::Queryable as _;
use tokio::runtime::Runtime;
use toolbox_core::features::maintenance::{Task, queue};
use toolbox_core::{ChangeSet, planned};
use toolbox_plan::Toggle;
use toolbox_services::testing::until;
use toolbox_state::Snapshot;

use super::orders::{app_with_queue, click_apply, gated, plan_sent, queued};
use crate::app::apply_wait::ApplyWait;
use crate::app::{App, Setup, StartState};
use crate::pages::home::HomeProblem;
use crate::queue::{Queue, Restored, lock, store};
use crate::waking::Wake;

const HELD: &str = "queue apply runs in a terminal";
const WAITS: &str = "Apply waits until garuda-toolbox queue apply in the terminal is done.";

fn held_app(queue: Queue) -> Harness<'static, App> {
    let mut harness = Harness::builder().build_eframe(move |cc| {
        App::new(
            cc,
            Setup {
                queue,
                start: StartState {
                    queue_problem: Some(HomeProblem::QueueHeld),
                    ..StartState::default()
                },
                ..Setup::default()
            },
        )
    });

    harness.run();
    harness
}

#[test]
fn the_held_queue_comes_back_once_queue_apply_ends() {
    let folder = tempfile::TempDir::new().unwrap();
    let path = folder.path().join("changes.json");
    store(&path, &queued(&["octopi-git"]).to_saved()).unwrap();
    let runtime = Runtime::new().unwrap();
    let held = lock(&path).unwrap();

    let mut harness = held_app(Queue::held(path, runtime.handle(), Wake::none()));
    assert!(harness.query_by_label_contains(HELD).is_some());
    assert!(harness.state().queue.changes().is_empty());

    drop(held);
    until("the queue never came back", || {
        harness.step();
        !harness.state().queue.changes().is_empty()
    });
    harness.run();

    assert!(harness.query_by_label_contains(HELD).is_none());
}

/// `queue apply` was killed in its first step.
#[test]
fn a_change_of_a_cut_run_in_the_terminal_comes_back_marked() {
    let folder = tempfile::TempDir::new().unwrap();
    let path = folder.path().join("changes.json");
    let mut cut = ChangeSet::default();
    queue(
        Task::CleanPackageCache,
        Toggle::On,
        &mut cut,
        &Snapshot::default(),
    );

    let (_, owners) = planned(&cut);
    cut.started(&owners);
    store(&path, &cut.to_saved()).unwrap();
    let runtime = Runtime::new().unwrap();
    let held = lock(&path).unwrap();

    let mut harness = held_app(Queue::held(path, runtime.handle(), Wake::none()));
    drop(held);
    until("the queue never came back", || {
        harness.step();
        !harness.state().queue.changes().is_empty()
    });
    harness.run();
    harness.get_by_label("Review").click();
    harness.run();

    assert!(harness.query_by_label("Cut off").is_some());
}

/// Apply in the window while the run holds the file would run the queue
/// a second time.
#[test]
fn apply_on_a_held_queue_waits_for_queue_apply() {
    let folder = tempfile::TempDir::new().unwrap();
    let path = folder.path().join("changes.json");
    let runtime = Runtime::new().unwrap();
    let _held = lock(&path).unwrap();

    let mut harness = held_app(Queue::held(path, runtime.handle(), Wake::none()));
    click_apply(&mut harness);

    assert_eq!(harness.state().toasts.texts(), [WAITS]);
    assert!(harness.query_by_label_contains(HELD).is_some());
}

/// The apply that waited for build orders sends its plan on its own once
/// the read landed. A `queue apply` that started meanwhile holds it back.
#[test]
fn an_apply_waiting_for_orders_checks_the_lock_before_it_sends() {
    let folder = tempfile::TempDir::new().unwrap();
    let path = folder.path().join("changes.json");
    let runtime = Runtime::new().unwrap();
    let (release, orders) = gated();

    // Queued in this session, so no guard holds the apply back.
    let mut queue = Queue::with_file(
        ChangeSet::default(),
        path.clone(),
        runtime.handle(),
        Wake::none(),
        Restored::Whole,
    );

    queue.edit(&Snapshot::default(), |changes, _| {
        *changes = queued(&["octopi-git"]);
    });

    let mut harness = app_with_queue(&runtime, orders, queue);
    harness.run();
    click_apply(&mut harness);

    let _held = lock(&path).unwrap();
    release.send(()).unwrap();
    release.send(()).unwrap();
    until("the apply never ended", || {
        harness.step();
        let app = harness.state();
        !app.services.packages.reading_orders() && app.apply_wait == ApplyWait::None
    });
    harness.run();

    assert!(!plan_sent(&harness));
    assert_eq!(harness.state().toasts.texts(), [WAITS]);
    assert_eq!(harness.state().apply_wait, ApplyWait::None);
}
