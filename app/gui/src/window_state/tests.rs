use super::{WindowState, read, write};
use crate::page::PageId;
use crate::settings::{MotionChoice, ThemeChoice};
use crate::zoom::Zoom;

fn changed() -> WindowState {
    WindowState {
        page: PageId::Boot,
        sidebar_expanded: false,
        console_open: true,
        theme: ThemeChoice::Light,
        motion: MotionChoice::Reduced,
        recent: vec![PageId::Boot, PageId::Home],
        setup_finished: true,
        zoom: Zoom::default().larger(),
    }
}

#[test]
fn a_written_state_reads_back_the_same() {
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("state").join("state.json");

    write(&path, &changed()).unwrap();

    assert_eq!(read(&path), Some(changed()));
}

#[test]
fn without_a_file_there_is_no_state() {
    let folder = tempfile::tempdir().unwrap();

    assert_eq!(read(&folder.path().join("state.json")), None);
}

/// A broken file gives the defaults, never the old `app.ron`, which may
/// be far older.
#[test]
fn a_broken_file_gives_the_defaults() {
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("state.json");
    std::fs::write(&path, "{\"page\":").unwrap();

    assert_eq!(read(&path), Some(WindowState::default()));
}
