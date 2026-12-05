//! A step's output cut into lines as a terminal leaves them, for a pipe, a
//! file, a run without colour and JSON: no escape sequences, and of a
//! progress bar's redraws only the last. `update > file` would otherwise
//! keep every redraw of every bar.

use toolbox_pty::final_line;

#[derive(Debug, Default)]
pub struct Lines {
    /// Output after the last line break, its earlier redraws dropped.
    pending: String,
}

impl Lines {
    /// The lines `data` completes. The rest waits for its line break, the
    /// step's end or a pause.
    pub fn push(&mut self, data: &str) -> Vec<String> {
        self.pending.push_str(data);

        let mut done = Vec::new();
        if let Some(end) = self.pending.rfind('\n') {
            let rest = self.pending.split_off(end + 1);
            let whole = core::mem::replace(&mut self.pending, rest);
            done.extend(whole.split_inclusive('\n').map(final_line));
        }

        // A bar that redraws for minutes stays one redraw long. A `\r` at
        // the end may still be the start of a CRLF.
        if let Some(redraw) = self.pending.trim_end_matches('\r').rfind('\r') {
            self.pending.drain(..=redraw);
        }

        done
    }

    /// What waits for a line break, as the terminal shows it now. `None`
    /// when that is no text, such as a cursor shown again.
    pub fn rest(&mut self) -> Option<String> {
        let rest = core::mem::take(&mut self.pending);
        Some(final_line(&rest)).filter(|line| !line.is_empty())
    }

    pub fn clear(&mut self) {
        self.pending.clear();
    }
}
