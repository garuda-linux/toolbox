use super::{WindowState, read, write};
use crate::page::PageId;
use crate::settings::{MotionChoice, ThemeChoice};
use crate::zoom::Zoom;

fn changed() -> WindowState {
    WindowState {
        page: PageId::Boot,
        sidebar_expanded: false,
        console_open: false,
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

/// Also from a file an older version wrote.
#[test]
fn the_console_is_closed_at_a_start() {
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("state.json");
    let open = WindowState {
        console_open: true,
        ..changed()
    };

    write(&path, &open).unwrap();
    assert_eq!(read(&path), Some(changed()));

    std::fs::write(&path, "{\"console_open\":true}").unwrap();
    assert_eq!(read(&path), Some(WindowState::default()));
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

/// A pipe would block the start until a writer came.
#[test]
fn a_pipe_in_place_of_the_file_gives_the_defaults() {
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("state.json");
    toolbox_fs::testing::make_fifo(&path);

    assert_eq!(read(&path), Some(WindowState::default()));
}
