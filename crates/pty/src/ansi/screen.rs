//! Program output as the lines a terminal leaves, for a pipe or a file.
//! Progress bars redraw a line after `\r` or go back up to it with cursor
//! codes, so a line is final only once the cursor is far enough below it.

mod row;
#[cfg(test)]
mod tests;

use core::{fmt, mem};
use std::collections::VecDeque;

use vte::{Params, Parser, Perform};

use self::row::Row;
use crate::DEFAULT_SIZE;

/// How far up a program may still move the cursor to redraw a line.
/// pacman goes up one line per parallel download, 5 by default.
const HELD: usize = 12;

/// Bytes of a string sequence (OSC, DCS, SOS, PM, APC) without its end,
/// after which the output counts as text again. A program that never ends
/// one would hide all it prints later.
const STRING_CAP: usize = 4096;

#[derive(Default)]
pub struct Screen {
    parser: Parser,
    grid: Grid,
    /// Bytes since the parser last acted on one.
    silent: usize,
}

#[derive(Debug, Default)]
struct Grid {
    /// The lines the cursor may still go back to, the oldest first.
    rows: VecDeque<Row>,
    row: usize,
    /// How far the cursor is above `rows`, in lines already given out.
    /// What it writes there is lost.
    above: usize,
    /// How many lines were given out, the most the cursor goes above.
    given: usize,
    column: usize,
    /// The program moved the cursor up, so it may redraw the lines held.
    redraws: bool,
    /// The lines made final since the last feed.
    done: Vec<String>,
    acted: bool,
}

impl fmt::Debug for Screen {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.grid.fmt(f)
    }
}

impl Screen {
    /// The lines `data` makes final, without their line breaks. A line a
    /// pause showed in part comes as the rest of it, or as `""` to end it
    /// and then the whole line when the program drew it anew.
    pub fn feed(&mut self, data: &str) -> Vec<String> {
        for byte in data.bytes() {
            self.grid.acted = false;
            self.parser.advance(&mut self.grid, &[byte]);
            self.silent = if self.grid.acted { 0 } else { self.silent + 1 };
            if self.silent > STRING_CAP {
                self.parser = Parser::new();
                self.silent = 0;
            }
        }

        mem::take(&mut self.grid.done)
    }

    /// What a pause shows. When the cursor waits after the text of its
    /// line, as at a question: every line held so far with its line break
    /// and the cursor's line as far as it goes. On an empty last line: the
    /// lines above, unless the program went back up to lines before, as
    /// pacman does to its bars. A line the cursor went back to the start
    /// of may still be drawn again, so then nothing shows.
    pub fn pause(&mut self) -> Vec<String> {
        let grid = &mut self.grid;
        let Some(cursor) = grid.rows.get(grid.row) else {
            return Vec::new();
        };

        let waits = !cursor.is_empty() && grid.column == cursor.width();
        let below = cursor.is_empty() && !grid.redraws;
        if grid.above > 0 || grid.row + 1 < grid.rows.len() || !(waits || below) {
            return Vec::new();
        }

        let mut shown: Vec<String> = (0..grid.row)
            .filter_map(|_| grid.pop())
            .map(|row| format!("{}\n", row.text()))
            .collect();

        grid.row = 0;
        if let Some(waiting) = grid.rows.front_mut().filter(|waiting| !waiting.is_empty()) {
            shown.extend(waiting.show());
        }

        shown.retain(|piece| !piece.is_empty());
        shown
    }

    /// Every line left once the program ended, the cursor's own when it
    /// holds text.
    pub fn end(&mut self) -> Vec<String> {
        let grid = &mut self.grid;
        let last = grid.rows.len().saturating_sub(1);
        let mut done: Vec<String> = (0..last).flat_map(|_| grid.pop_lines()).collect();

        let ended = grid
            .rows
            .front()
            .is_some_and(|row| !row.is_empty() || row.was_shown());

        if ended {
            done.extend(grid.pop_lines());
        }

        *self = Self::default();
        done
    }
}

impl Perform for Grid {
    fn print(&mut self, character: char) {
        self.acted = true;
        if self.above > 0 {
            return;
        }

        self.touch();
        let column = self.column;
        if let Some(row) = self.rows.get_mut(self.row) {
            self.column += row.put(column, character);
        }
    }

    fn execute(&mut self, byte: u8) {
        self.acted = true;
        match byte {
            b'\r' => self.column = 0,
            b'\n' => self.down(1, false),
            0x08 => self.column = self.column.saturating_sub(1),
            b'\t' => self.right(8 - self.column % 8),
            _ => {}
        }
    }

    fn unhook(&mut self) {
        self.acted = true;
    }

    fn osc_dispatch(&mut self, _params: &[&[u8]], _bell_terminated: bool) {
        self.acted = true;
    }

    fn esc_dispatch(&mut self, _intermediates: &[u8], _ignore: bool, _byte: u8) {
        self.acted = true;
    }

    fn csi_dispatch(&mut self, params: &Params, intermediates: &[u8], ignore: bool, action: char) {
        self.acted = true;
        if ignore || !intermediates.is_empty() {
            return;
        }

        let first = params.iter().next().and_then(<[u16]>::first).copied();
        let count = usize::from(first.unwrap_or(1).max(1));
        match action {
            'A' => self.up(count),
            'F' => {
                self.up(count);
                self.column = 0;
            }
            'B' => {
                let column = self.column;
                self.down(count, true);
                self.column = column;
            }
            'E' => self.down(count, true),
            'C' => self.right(count),
            'D' => self.column = self.column.saturating_sub(count),
            'G' => self.column = (count - 1).min(last_column()),
            'K' if self.above == 0 => {
                let column = self.column;
                if let Some(row) = self.rows.get_mut(self.row) {
                    row.erase(column, first.unwrap_or(0));
                }
            }
            _ => {}
        }
    }
}

impl Grid {
    fn right(&mut self, count: usize) {
        self.column = (self.column + count).min(last_column());
    }

    fn up(&mut self, count: usize) {
        self.redraws = true;
        let held = count.min(self.row);
        self.row -= held;
        self.above = self.above.saturating_add(count - held).min(self.given);
    }

    /// A line feed, or with `clamped` a move that stops at the last line
    /// drawn.
    fn down(&mut self, count: usize, clamped: bool) {
        let back = count.min(self.above);
        self.above -= back;
        let target = self.row + count - back;
        self.row = if clamped {
            target.min(self.rows.len().saturating_sub(1)).max(self.row)
        } else {
            target
        };

        self.column = 0;
        self.touch();
        while self.row > HELD || (self.row > 0 && self.rows.front().is_some_and(Row::was_shown)) {
            let lines = self.pop_lines();
            self.done.extend(lines);
            self.row -= 1;
        }
    }

    /// Makes sure the cursor's row exists.
    fn touch(&mut self) {
        while self.rows.len() <= self.row {
            self.rows.push_back(Row::default());
        }
    }

    /// The oldest row as final lines.
    fn pop_lines(&mut self) -> Vec<String> {
        self.pop().map(Row::lines).unwrap_or_default()
    }

    fn pop(&mut self) -> Option<Row> {
        let row = self.rows.pop_front();
        self.given += usize::from(row.is_some());
        row
    }
}

/// The pty's last column. Steps get the default size from the helper.
fn last_column() -> usize {
    usize::from(DEFAULT_SIZE.columns) - 1
}
