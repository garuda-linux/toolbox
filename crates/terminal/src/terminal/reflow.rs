//! Other columns wrap the lines anew.

#[cfg(test)]
mod tests;

use alacritty_terminal::grid::Dimensions as _;
use alacritty_terminal::index::Line;

use super::Dims;
use crate::{Terminal, TerminalSize};

impl Terminal {
    /// The engine lets the first lines go into the history for each line it
    /// wraps, also while rows under the output are free. They come back
    /// into those.
    pub(super) fn reflow(&mut self, size: TerminalSize) {
        let before = self.history_len();
        self.term.resize(Dims::of(size));

        let pushed = self.history_len().saturating_sub(before);
        let free = self.free_rows().min(pushed);
        if free > 0 {
            // Fewer lines drop the free rows, and more take theirs from
            // the history.
            let whole = Dims::of(size);
            let lines = whole.lines - free;
            self.term.resize(Dims { lines, ..whole });
            self.term.resize(whole);
        }
    }

    /// The empty rows under the cursor and the output.
    fn free_rows(&self) -> usize {
        let grid = self.term.grid();
        let below = grid.cursor.point.line.0 + 1_i32..=grid.bottommost_line().0;

        below
            .rev()
            .take_while(|line| grid[Line(*line)].is_clear())
            .count()
    }
}
