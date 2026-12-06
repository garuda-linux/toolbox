use toolbox_plan::protocol::TerminalSize;

use super::program_size;

#[test]
fn the_program_gets_the_terminal_less_the_gutter() {
    assert_eq!(
        program_size(80, 24),
        TerminalSize {
            columns: 77,
            rows: 24
        }
    );
}

#[test]
fn a_terminal_narrower_than_the_gutter_leaves_nothing() {
    assert_eq!(program_size(2, 24).columns, 0);
}
