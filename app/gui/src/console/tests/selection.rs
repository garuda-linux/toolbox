use super::started;
use crate::console::Console;

/// The new output lies on other text than was selected.
#[test]
fn a_new_run_starts_without_the_old_selection() {
    let mut console = Console::new();
    started(&mut console);
    let start = toolbox_terminal::CellPoint::default();
    console.terminal_mut().select(Some((start, start)));

    started(&mut console);

    assert_eq!(console.terminal_mut().selection(), None);
}
