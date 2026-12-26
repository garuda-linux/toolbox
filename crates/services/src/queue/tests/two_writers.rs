//! Two windows, or a window and a command that cannot reach it, write one
//! file. Neither loses a change of the other.

use std::path::{Path, PathBuf};

use tempfile::TempDir;
use tokio::runtime::Runtime;
use toolbox_core::ChangeSet;
use toolbox_core::domains::Packages;
use toolbox_core::testing::Queue as _;
use toolbox_plan::Toggle;
use toolbox_state::Snapshot;

use super::{keys, package};
use crate::queue::{Flushed, Looked, Queue, Restored, lock, read, store};
use crate::testing::until;
use crate::waking::Wake;

struct Desk {
    path: PathBuf,
    /// Never runs, so only a flush writes.
    runtime: Runtime,
    _folder: TempDir,
}

impl Desk {
    fn new() -> Self {
        let folder = TempDir::new().unwrap();
        Self {
            path: folder.path().join("changes.json"),
            runtime: tokio::runtime::Builder::new_current_thread()
                .build()
                .unwrap(),
            _folder: folder,
        }
    }

    fn window(&self) -> Queue {
        window(&self.path, &self.runtime)
    }
}

fn window(path: &Path, runtime: &Runtime) -> Queue {
    let (changes, problems) = read(path, &Snapshot::default());
    Queue::with_file(
        changes,
        path.to_path_buf(),
        runtime.handle(),
        Wake::none(),
        Restored::of(&problems),
    )
}

fn install(queue: &mut Queue, name: &str) {
    queue.edit(&Snapshot::default(), |changes, system| {
        changes.want::<Packages>(package(name), Toggle::On, system);
    });
}

fn in_file(path: &Path) -> Vec<String> {
    let (changes, _) = read(path, &Snapshot::default());
    changes.views().into_iter().map(|view| view.key).collect()
}

#[test]
fn a_change_of_each_window_is_kept() {
    let desk = Desk::new();
    let (mut first, mut second) = (desk.window(), desk.window());

    install(&mut second, "figlet");
    assert_eq!(second.flush().unwrap(), Flushed::Kept);
    install(&mut first, "cmatrix");
    assert_eq!(first.flush().unwrap(), Flushed::Kept);

    assert_eq!(in_file(&desk.path), ["cmatrix", "figlet"]);
    assert!(first.take_outside(), "the other change came to light");
    assert_eq!(keys(&first), ["cmatrix", "figlet"]);
    assert!(!first.take_outside(), "it is told once");
}

#[test]
fn a_change_taken_back_elsewhere_does_not_come_back() {
    let desk = Desk::new();
    let mut first = desk.window();
    install(&mut first, "figlet");
    assert_eq!(first.flush().unwrap(), Flushed::Kept);
    let mut second = desk.window();
    assert_eq!(keys(&second), ["figlet"]);

    store(&desk.path, &ChangeSet::default().to_saved()).unwrap();
    assert_eq!(second.look_now(), Looked::Changed);
    assert!(second.changes().is_empty());

    install(&mut first, "cmatrix");
    assert_eq!(first.flush().unwrap(), Flushed::Kept);
    assert_eq!(in_file(&desk.path), ["cmatrix"]);
}

/// A look that gave up would let Apply run what another window took back.
#[test]
fn a_look_while_the_task_writes_says_so_and_loses_nothing() {
    let desk = Desk::new();
    let mut window = desk.window();
    install(&mut window, "figlet");
    assert_eq!(window.flush().unwrap(), Flushed::Kept);
    store(&desk.path, &ChangeSet::default().to_saved()).unwrap();

    let writing = window.writing().unwrap();
    let task = writing.hold();
    assert_eq!(window.look_now(), Looked::Busy);
    assert_eq!(keys(&window), ["figlet"]);

    drop(task);
    assert_eq!(window.look_now(), Looked::Changed);
    assert!(window.changes().is_empty());
    assert_eq!(window.look_now(), Looked::Same, "it is told once");
}

#[test]
fn an_own_write_is_no_change_from_outside() {
    let desk = Desk::new();
    let mut window = desk.window();

    install(&mut window, "figlet");
    assert_eq!(window.flush().unwrap(), Flushed::Kept);

    assert_eq!(window.look_now(), Looked::Same);
    assert!(!window.take_outside());
}

#[test]
fn a_broken_file_takes_nothing_back() {
    let desk = Desk::new();
    let mut window = desk.window();
    install(&mut window, "figlet");
    assert_eq!(window.flush().unwrap(), Flushed::Kept);

    std::fs::write(&desk.path, "not json").unwrap();
    assert_eq!(window.look_now(), Looked::Same);
    install(&mut window, "cmatrix");
    assert_eq!(window.flush().unwrap(), Flushed::Kept);

    assert_eq!(in_file(&desk.path), ["cmatrix", "figlet"]);
}

/// A command holds the lock from its read to its write, so a write in
/// between would be lost.
#[test]
fn a_write_waits_for_the_lock_of_a_command() {
    let folder = TempDir::new().unwrap();
    let path = folder.path().join("changes.json");
    let runtime = Runtime::new().unwrap();
    let mut window = window(&path, &runtime);
    let held = lock(&path).unwrap();

    install(&mut window, "cmatrix");
    let mut theirs = ChangeSet::default();
    theirs.want::<Packages>(package("figlet"), Toggle::On, &Snapshot::default());
    store(&path, &theirs.to_saved()).unwrap();
    drop(held);

    until("the write never came", || {
        in_file(&path) == ["cmatrix", "figlet"]
    });
}
