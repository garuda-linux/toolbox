use crate::TerminalSize;
use crate::testing::{fed, texts};

fn narrowed(bytes: &[u8]) -> Vec<String> {
    let mut terminal = fed(12, 5, bytes);

    terminal.resize(TerminalSize {
        columns: 6,
        rows: 5,
    });
    texts(&terminal)
}

#[test]
fn a_narrower_screen_with_free_rows_keeps_its_first_line() {
    assert_eq!(
        narrowed(b"first line\r\nlast"),
        ["first", "line", "last", "", ""]
    );
}

#[test]
fn lines_past_the_free_rows_go_into_the_history() {
    assert_eq!(
        narrowed(b"first line\r\nother line\r\nthird line\r\n"),
        ["other", "line", "third", "line", ""]
    );
}

/// A program that moved the cursor up may write under it later on.
#[test]
fn a_line_below_the_cursor_is_no_free_row() {
    assert_eq!(
        narrowed(b"first line\r\nabc\r\ndef\r\nghi\x1b[2A"),
        ["first", "line", "abc", "def", "ghi"]
    );
}
