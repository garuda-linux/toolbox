//! A step's output cut into lines as a terminal leaves them, for a pipe, a
//! file, a run without colour and JSON: no escape sequences, and of a
//! progress bar's redraws only the last. `update > file` would otherwise
//! keep every redraw of every bar. The last lines say why a step failed.

use std::collections::VecDeque;

use toolbox_pty::Screen;

/// What a failed step shows of its output without `--verbose`.
const KEPT: usize = 5;

#[derive(Debug, Default)]
pub struct Lines {
    screen: Screen,
    /// The last lines with text.
    last: VecDeque<String>,
}

impl Lines {
    /// The lines `data` makes final. The rest waits for the cursor to
    /// leave it, the step's end or a pause.
    pub fn push(&mut self, data: &str) -> Vec<String> {
        let done = self.screen.feed(data);
        self.keep_all(&done);
        done
    }

    /// What a pause shows, as [`Screen::pause`]: whole lines with their
    /// line break, the line a question waits on without one.
    pub fn pause(&mut self) -> Vec<String> {
        let shown = self.screen.pause();
        self.keep_all(&shown);
        shown
    }

    /// Every line left at the step's end.
    pub fn rest(&mut self) -> Vec<String> {
        let rest = self.screen.end();
        self.keep_all(&rest);
        rest
    }

    pub fn last(&self) -> impl Iterator<Item = &str> {
        self.last.iter().map(String::as_str)
    }

    pub fn clear(&mut self) {
        self.screen = Screen::default();
        self.last.clear();
    }

    fn keep_all(&mut self, lines: &[String]) {
        for line in lines {
            self.keep(line);
        }
    }

    fn keep(&mut self, line: &str) {
        if line.trim().is_empty() {
            return;
        }

        if self.last.len() == KEPT {
            self.last.pop_front();
        }

        self.last.push_back(line.trim_end_matches('\n').to_owned());
    }
}
