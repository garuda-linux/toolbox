use std::sync::Arc;

use toolbox_cli::Exit;
use toolbox_cli::confirm::Signal;
use toolbox_services::run_lock::try_hold;

use super::held;
use crate::interrupt::{Presses, Stopper};

fn no_note(note: &str) {
    panic!("{note}");
}

/// The default of Ctrl+\ dumps core.
#[test]
fn a_signal_ends_the_wait_with_its_own_exit() {
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("run.lock");
    let running = try_hold(&path).unwrap();

    for (signal, exit) in [
        (Signal::Quit, Exit::Quit),
        (Signal::Interrupt, Exit::Interrupted),
    ] {
        let presses = Arc::new(Presses::default());
        let waiting = Stopper::new(Arc::clone(&presses));

        let stopped = held(&path, waiting, || presses.signal(signal), no_note);

        assert_eq!(stopped.err(), Some(exit));
    }

    drop(running);
    let stopper = Stopper::new(Arc::new(Presses::default()));
    let taken = held(&path, stopper, || panic!("nothing runs"), no_note).unwrap();
    assert!(taken.is_some());
}

/// The change goes on, as a broken state folder must not keep the system
/// from being changed.
#[test]
fn a_lock_that_cannot_be_made_is_told_once_and_holds_nothing() {
    let folder = tempfile::tempdir().unwrap();
    let file = folder.path().join("file");
    std::fs::write(&file, "").unwrap();
    let path = file.join("run.lock");
    let stopper = Stopper::new(Arc::new(Presses::default()));
    let mut notes = Vec::new();

    let lock = held(
        &path,
        stopper,
        || panic!("nothing runs"),
        |note| notes.push(note.to_owned()),
    )
    .unwrap();

    assert!(lock.is_none());
    assert_eq!(notes.len(), 1);
    assert!(
        notes[0].starts_with("cannot tell whether other changes run"),
        "{notes:?}"
    );
}
