use std::fs;

use rustix::fs::Mode;

use crate::testing::make_fifo;
use crate::{locked, read_regular};

/// A FIFO would block the read until a writer came.
#[test]
fn only_a_regular_file_is_read() {
    let dir = tempfile::tempdir().unwrap();
    let (file, link, fifo) = (
        dir.path().join("file"),
        dir.path().join("link"),
        dir.path().join("fifo"),
    );

    fs::write(&file, "text").unwrap();
    std::os::unix::fs::symlink(&file, &link).unwrap();
    rustix::fs::mknodat(
        rustix::fs::CWD,
        &fifo,
        rustix::fs::FileType::Fifo,
        Mode::RUSR,
        0,
    )
    .unwrap();

    assert_eq!(read_regular(&link).unwrap(), "text");
    for refused in [&fifo, dir.path()] {
        assert_eq!(
            read_regular(refused).unwrap_err().to_string(),
            "it is no regular file"
        );
    }
}

/// Opening a FIFO to write would block until a reader came.
#[test]
fn a_fifo_in_place_of_a_lock_file_is_refused() {
    let dir = tempfile::tempdir().unwrap();
    let fifo = dir.path().join("lock");
    make_fifo(&fifo);

    locked(&fifo).unwrap_err();
}
