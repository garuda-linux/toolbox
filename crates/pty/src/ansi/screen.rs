//! Program output as the lines a terminal leaves, for a pipe or a file.
//! Progress bars redraw a line after `\r` or go back up to it with cursor
//! codes, so a line is final only once the cursor is far enough below it.

#[cfg(test)]
mod tests;

use core::mem;
use std::collections::VecDeque;

use super::{ESCAPE, is_plain_text_char, read_escape};

/// How far up a program may still move the cursor to redraw a line.
/// pacman goes up one line per parallel download, 5 by default.
const HELD: usize = 12;

#[derive(Debug, Default)]
pub struct Screen {
    /// The lines the cursor may still go back to, the oldest first.
    rows: VecDeque<Row>,
    row: usize,
    column: usize,
    /// An escape sequence the last output cut off.
    cut: String,
}

#[derive(Debug, Default)]
struct Row {
    text: Vec<char>,
    /// What a pause showed of the row, without a line break after it.
    shown: Option<String>,
}

impl Screen {
    /// The lines `data` makes final, without their line breaks. A line a
    /// pause showed in part comes as the rest of it, or as `""` to end it
    /// and then the whole line when the program drew it anew.
    pub fn feed(&mut self, data: &str) -> Vec<String> {
        let text = mem::take(&mut self.cut) + data;
        let mut chars = text.chars();
        let mut done = Vec::new();

        while let Some(character) = chars.next() {
            match character {
                ESCAPE => {
                    let sequence = read_escape(&mut chars);
                    if chars.as_str().is_empty() && !complete(sequence) {
                        self.cut = format!("{ESCAPE}{sequence}");
                    } else {
                        self.escape(sequence, &mut done);
                    }
                }
                '\r' => self.column = 0,
                '\n' => self.down(1, &mut done),
                '\u{8}' => self.column = self.column.saturating_sub(1),
                other if is_plain_text_char(other) => self.write(other),
                _ => {}
            }
        }

        done
    }

    /// What a pause shows: when the cursor waits after the text of its
    /// line, as at a question, every line held so far with its line break
    /// and the cursor's line as far as it goes. A line the cursor went back
    /// to the start of may still be drawn again, and so may the lines above
    /// an empty one, as pacman goes back up to its bars, so then nothing
    /// shows.
    pub fn pause(&mut self) -> Vec<String> {
        let waits = self
            .rows
            .get(self.row)
            .is_some_and(|row| !row.text.is_empty() && self.column == row.text.len());

        if !waits || self.row + 1 < self.rows.len() {
            return Vec::new();
        }

        let mut shown: Vec<String> = (0..self.row)
            .filter_map(|_| self.pop())
            .map(|line| line + "\n")
            .collect();

        self.row = 0;

        if let Some(row) = self.rows.front_mut().filter(|row| !row.text.is_empty()) {
            let text: String = row.text.iter().collect();
            let before = row.shown.replace(text.clone());
            shown.extend(continued(before.as_deref(), text, "\n"));
        }

        shown.retain(|piece| !piece.is_empty());
        shown
    }

    /// Every line left once the program ended, the cursor's own when it
    /// holds text.
    pub fn end(&mut self) -> Vec<String> {
        let last = self.rows.len().saturating_sub(1);
        let mut done: Vec<String> = (0..last).flat_map(|_| self.pop_lines()).collect();

        let ended = self
            .rows
            .front()
            .is_some_and(|row| !row.text.is_empty() || row.shown.is_some());

        if ended {
            done.extend(self.pop_lines());
        }

        *self = Self::default();
        done
    }

    fn write(&mut self, character: char) {
        self.touch();
        let column = self.column;
        let Some(row) = self.rows.get_mut(self.row) else {
            return;
        };

        if let Some(cell) = row.text.get_mut(column) {
            *cell = character;
        } else {
            row.text.resize(column, ' ');
            row.text.push(character);
        }

        self.column += 1;
    }

    fn escape(&mut self, sequence: &str, done: &mut Vec<String>) {
        let Some(csi) = sequence.strip_prefix('[') else {
            return;
        };

        let Some(last) = csi.chars().last() else {
            return;
        };

        let parameter = csi.get(..csi.len() - last.len_utf8()).unwrap_or_default();
        let count = parameter.parse::<usize>().unwrap_or(1).max(1);

        match last {
            'A' => self.row = self.row.saturating_sub(count),
            'F' => {
                self.row = self.row.saturating_sub(count);
                self.column = 0;
            }
            'B' | 'E' => {
                let column = self.column;
                self.down(count, done);
                if last == 'B' {
                    self.column = column;
                }
            }
            'C' => self.column += count,
            'D' => self.column = self.column.saturating_sub(count),
            'G' => self.column = count - 1,
            'K' => self.erase(parameter),
            _ => {}
        }
    }

    fn erase(&mut self, parameter: &str) {
        let column = self.column;
        let Some(row) = self.rows.get_mut(self.row) else {
            return;
        };

        match parameter {
            "1" => row
                .text
                .iter_mut()
                .take(column + 1)
                .for_each(|cell| *cell = ' '),
            "2" => row.text.clear(),
            _ => row.text.truncate(column),
        }
    }

    fn down(&mut self, count: usize, done: &mut Vec<String>) {
        self.row += count;
        self.column = 0;
        self.touch();

        while self.row > HELD
            || (self.row > 0 && self.rows.front().is_some_and(|row| row.shown.is_some()))
        {
            done.extend(self.pop_lines());
            self.row -= 1;
        }
    }

    /// Makes sure the cursor's row exists.
    fn touch(&mut self) {
        while self.rows.len() <= self.row {
            self.rows.push_back(Row::default());
        }
    }

    fn pop(&mut self) -> Option<String> {
        self.rows.pop_front().map(|row| row.text.iter().collect())
    }

    /// The oldest row as final lines: the rest after what a pause showed,
    /// or an end to the shown part and the row as it was drawn last.
    fn pop_lines(&mut self) -> Vec<String> {
        let Some(row) = self.rows.pop_front() else {
            return Vec::new();
        };

        continued(row.shown.as_deref(), row.text.iter().collect(), "")
    }
}

/// `text` after what a pause showed of it: the rest, or `ending` to close
/// the shown part and then the whole text the program drew anew.
fn continued(shown: Option<&str>, text: String, ending: &str) -> Vec<String> {
    match shown.map(|shown| text.strip_prefix(shown).map(str::to_owned)) {
        None => vec![text],
        Some(Some(rest)) => vec![rest],
        Some(None) => vec![ending.to_owned(), text],
    }
}

/// Whether an escape sequence after ESC ended, or the output cut it off.
fn complete(sequence: &str) -> bool {
    let Some(kind) = sequence.chars().next() else {
        return false;
    };

    let last = sequence.chars().last().unwrap_or(kind);
    match kind {
        '[' => sequence.len() > 1 && ('@'..='~').contains(&last),
        ']' => last == '\u{7}' || sequence.ends_with("\u{1b}\\"),
        'P' | 'X' | '^' | '_' => sequence.ends_with("\u{1b}\\"),
        ' '..='/' => !(' '..='/').contains(&last),
        _ => true,
    }
}
