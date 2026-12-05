//! A step's output cut into lines as a terminal leaves them, for a pipe, a
//! file, a run without colour and JSON: no escape sequences, and of a
//! progress bar's redraws only the last. `update > file` would otherwise
//! keep every redraw of every bar. The last lines say why a step failed.

use std::collections::VecDeque;

use toolbox_pty::final_line;

/// What a failed step shows of its output without `--verbose`.
const KEPT: usize = 5;

#[derive(Debug, Default)]
pub struct Lines {
    /// Output after the last line break, its earlier redraws dropped.
    pending: String,
    /// The last lines with text.
    last: VecDeque<String>,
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

        for line in &done {
            self.keep(line);
        }

        done
    }

    /// What waits for a line break, as the terminal shows it now. `None`
    /// when that is no text, such as a cursor shown again.
    pub fn rest(&mut self) -> Option<String> {
        let rest = core::mem::take(&mut self.pending);
        let line = Some(final_line(&rest)).filter(|line| !line.is_empty())?;
        self.keep(&line);
        Some(line)
    }

    pub fn last(&self) -> impl Iterator<Item = &str> {
        self.last.iter().map(String::as_str)
    }

    pub fn clear(&mut self) {
        self.pending.clear();
        self.last.clear();
    }

    fn keep(&mut self, line: &str) {
        if line.trim().is_empty() {
            return;
        }

        if self.last.len() == KEPT {
            self.last.pop_front();
        }

        self.last.push_back(line.to_owned());
    }
}
