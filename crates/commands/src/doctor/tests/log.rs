use std::fs;
use std::os::unix::fs::symlink;

use toolbox_fs::testing::make_fifo;

use super::super::facts::{LogState, log_state};
use super::super::{State, checks};
use super::{find, healthy};

/// Opening a pipe to write waits for a reader, so `doctor` itself would
/// hang on it.
#[test]
fn a_pipe_or_a_link_in_place_of_the_log_is_named() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("garuda-toolbox.log");
    assert_eq!(log_state(&file), LogState::Unwritable);

    fs::write(&file, "").unwrap();
    assert_eq!(log_state(&file), LogState::Writable);

    let link = dir.path().join("link.log");
    symlink(&file, &link).unwrap();
    assert_eq!(log_state(&link), LogState::NoRegularFile);

    fs::remove_file(&file).unwrap();
    make_fifo(&file);
    assert_eq!(log_state(&file), LogState::NoRegularFile);
}

/// The commands are there to be pasted into a shell, which has to expand
/// `$USER` alone.
#[test]
fn the_commands_for_the_log_are_quoted_for_a_shell() {
    let mut facts = healthy();
    facts.log.file = Some("/home/o'brien/my state/app.log".into());

    for (state, command) in [
        (
            LogState::NoRegularFile,
            r"move it away: mv '/home/o'\''brien/my state/app.log' '/home/o'\''brien/my state/app.log.old'",
        ),
        (
            LogState::Unwritable,
            r"make the folder yours: sudo chown -R $USER '/home/o'\''brien/my state'",
        ),
    ] {
        facts.log.state = state;
        let found = checks(&facts);

        assert_eq!(find(&found, "log folder").hint.as_deref(), Some(command));
    }
}

#[test]
fn a_log_that_is_no_regular_file_is_moved_away() {
    let mut facts = healthy();
    facts.log.state = LogState::NoRegularFile;
    let found = checks(&facts);
    let log = find(&found, "log folder");

    assert_eq!(log.state, State::Problem);
    assert!(log.text.contains("is no regular file"), "{}", log.text);
    assert!(
        log.hint
            .as_deref()
            .unwrap()
            .starts_with("move it away: mv "),
        "{:?}",
        log.hint
    );
}
