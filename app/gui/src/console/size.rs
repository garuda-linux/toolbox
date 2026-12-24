//! The size of the grid the Console draws and of the terminal a program gets.

use toolbox_plan::protocol;
use toolbox_terminal::TerminalSize;

use super::Console;

impl Console {
    /// Returns the size to tell the program when it changed, so a running
    /// program and the drawn grid always agree.
    pub fn resize(&mut self, fitting: TerminalSize) -> Option<protocol::TerminalSize> {
        let told = toolbox_pty::clamped(fitting);

        // The least size is for programs. Without one the output wraps in
        // whatever room there is.
        let size = if self.running() {
            told
        } else {
            TerminalSize {
                columns: fitting.columns.min(told.columns),
                rows: fitting.rows.min(told.rows),
            }
        };

        if size == self.terminal.size() {
            return None;
        }

        self.terminal.resize(size);
        Some((told.columns, told.rows).into())
    }
}
