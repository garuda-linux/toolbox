//! A queue that cannot be written says why in its note.

use egui_kittest::Harness;
use tokio::runtime::Runtime;
use toolbox_services::testing::until;
use toolbox_state::Snapshot;

use super::orders::queued;
use crate::app::{App, Setup};
use crate::queue::{Queue, Restored};
use crate::waking::Wake;

#[test]
fn the_note_of_an_unsaved_queue_names_the_cause() {
    let folder = tempfile::TempDir::new().unwrap();
    let blocker = folder.path().join("file");
    std::fs::write(&blocker, "").unwrap();

    let runtime = Runtime::new().unwrap();
    let mut queue = Queue::with_file(
        toolbox_core::ChangeSet::default(),
        blocker.join("changes.json"),
        runtime.handle(),
        Wake::none(),
        Restored::Whole,
    );

    queue.edit(&Snapshot::default(), |changes, _| {
        *changes = queued(&["octopi-git"]);
    });

    let mut harness = Harness::builder().build_eframe(move |cc| {
        App::new(
            cc,
            Setup {
                queue,
                ..Setup::default()
            },
        )
    });

    until("no note came", || {
        harness.step();
        !harness.state().toasts.texts().is_empty()
    });

    let texts = harness.state().toasts.texts();
    assert!(texts[0].contains("Not a directory"), "{texts:?}");
}
