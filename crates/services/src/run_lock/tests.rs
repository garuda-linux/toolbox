use tempfile::TempDir;

use super::{clear, hold, mark, try_hold, was_cut};

fn a_moment() -> bool {
    std::thread::sleep(core::time::Duration::from_millis(5));
    true
}

#[test]
fn a_command_says_that_it_waits_and_goes_on_once_the_run_ends() {
    let folder = TempDir::new().unwrap();
    let path = folder.path().join("run.lock");
    let running = try_hold(&path).unwrap();

    let (noted, note) = crossbeam_channel::bounded(1);
    let waiting = std::thread::Builder::new()
        .name("services restart".to_owned())
        .spawn(move || hold(&path, || noted.send(()).unwrap(), a_moment))
        .unwrap();

    note.recv().unwrap();
    assert!(!waiting.is_finished(), "the command did not wait");

    drop(running);
    assert!(waiting.join().unwrap().unwrap().is_some());
}

#[test]
fn a_run_beside_another_gets_no_lock() {
    let folder = TempDir::new().unwrap();
    let path = folder.path().join("run.lock");
    let running = try_hold(&path).unwrap();

    assert!(running.is_some());
    assert!(try_hold(&path).unwrap().is_none());

    drop(running);
    assert!(try_hold(&path).unwrap().is_some());
}

#[test]
fn a_run_that_never_took_its_mark_was_cut_off() {
    let folder = TempDir::new().unwrap();
    let path = folder.path().join("run.lock");
    assert!(!was_cut(&path).unwrap());

    let running = try_hold(&path).unwrap().unwrap();
    mark(&running).unwrap();
    assert!(!was_cut(&path).unwrap(), "it still runs");

    drop(running);
    assert!(was_cut(&path).unwrap());
    assert!(!was_cut(&path).unwrap(), "told once");

    let ended = try_hold(&path).unwrap().unwrap();
    mark(&ended).unwrap();
    clear(&ended).unwrap();
    drop(ended);
    assert!(!was_cut(&path).unwrap());
}

#[test]
fn a_wait_that_is_stopped_ends_without_the_lock() {
    let folder = TempDir::new().unwrap();
    let path = folder.path().join("run.lock");
    let _running = try_hold(&path).unwrap();

    assert!(hold(&path, || {}, || false).unwrap().is_none());
}
