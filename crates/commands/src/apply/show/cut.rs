//! A step's output cut into the lines a terminal would leave, for a pipe,
//! a file or a run without colour. With standard output off the terminal
//! the last lines are kept too, so standard error shows why a step failed.

use std::collections::VecDeque;

use toolbox_pty::Screen;

/// The lines a failed step copies under its error.
const KEPT: usize = 5;

#[derive(Default)]
pub(super) struct Cut {
    screen: Screen,
    kept: Option<VecDeque<String>>,
}

impl Cut {
    pub(super) fn keeping(mut self, keep: bool) -> Self {
        self.kept = keep.then(VecDeque::new);
        self
    }

    pub(super) fn feed(&mut self, data: &str) -> Vec<String> {
        let lines = self.screen.feed(data);
        self.keep(&lines);
        lines
    }

    pub(super) fn pause(&mut self) -> Vec<String> {
        let shown = self.screen.pause();
        self.keep(&shown);
        shown
    }

    pub(super) fn end(&mut self) -> Vec<String> {
        let rest = self.screen.end();
        self.keep(&rest);
        rest
    }

    pub(super) fn kept(&self) -> impl Iterator<Item = &str> {
        self.kept.iter().flatten().map(String::as_str)
    }

    pub(super) fn forget(&mut self) {
        if let Some(kept) = &mut self.kept {
            kept.clear();
        }
    }

    fn keep(&mut self, lines: &[String]) {
        let Some(kept) = &mut self.kept else {
            return;
        };

        for line in lines.iter().filter(|line| !line.trim().is_empty()) {
            if kept.len() == KEPT {
                kept.pop_front();
            }

            kept.push_back(line.trim_end_matches('\n').to_owned());
        }
    }
}
