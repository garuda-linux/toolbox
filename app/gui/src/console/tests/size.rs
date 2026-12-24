//! The program and the drawn grid share one size, but for the least one a
//! program gets.

use toolbox_terminal::TerminalSize;

use super::{Console, finished, started};

const TINY: TerminalSize = TerminalSize {
    columns: 5,
    rows: 2,
};

#[test]
fn the_fitting_size_is_clamped_and_reported_once() {
    let mut console = Console::new();
    started(&mut console);

    let first = console.resize(TINY).unwrap();
    let again = console.resize(TINY);

    assert!(first.columns >= 40 && first.rows >= 10, "{first:?}");
    assert_eq!(again, None);
    assert_eq!(console.terminal_mut().size().columns, first.columns);
}

#[test]
fn after_the_run_the_output_wraps_in_a_width_no_program_gets() {
    let mut console = Console::new();
    started(&mut console);
    console.take(finished(true));

    let told = console.resize(TINY).unwrap();

    assert_eq!(console.terminal_mut().size(), TINY);
    assert!(told.columns >= 40 && told.rows >= 10, "{told:?}");

    started(&mut console);
    assert_eq!(console.resize(TINY), Some(told), "the next program is told");
    assert_eq!(console.terminal_mut().size().columns, told.columns);
}
