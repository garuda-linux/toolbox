//! A step's output behind its gutter. A program draws from column 0 after
//! `\r`, `\n` and every cursor move to column 1, so the gutter is written
//! again before the text that follows them. A move to a later column
//! counts the gutter in. On a terminal a line wider than the program's
//! pty goes on behind a gutter of its own, as the terminal would wrap it
//! past the first. One the program redraws ends in a cut mark.

#[cfg(test)]
mod tests;

mod escape;

use unicode_width::{UnicodeWidthChar as _, UnicodeWidthStr as _};

use self::escape::{Parser, Token};

/// The bytes held of a line that has not ended. A longer one is cut.
const MAX_HELD: usize = 16 << 10;

#[derive(Debug)]
pub struct Gutter {
    prefix: String,
    /// The columns of the prefix.
    width: usize,
    /// The mark at the end of a cut line.
    ellipsis: &'static str,
    /// The pty's columns, `None` for whole lines.
    limit: Option<usize>,
    parser: Parser,
    /// The cursor stands in column 0, in front of the gutter.
    start: bool,
    /// The cursor's line holds nothing yet, not even the gutter.
    empty: bool,
    rows: Rows,
    /// The program's column, behind the gutter.
    column: usize,
    fit: Fit,
    /// A `\r` behind a wrapped line, which either ends it with a `\n` or
    /// starts a redraw.
    returned: bool,
}

/// How far the program moved the cursor up from the lowest line it drew.
#[derive(Debug, Default)]
struct Rows {
    up: usize,
    lowest_empty: bool,
}

/// How the cursor's line fits the pty.
#[derive(Debug, Default)]
enum Fit {
    #[default]
    Open,
    /// The text from the columns of the cut mark on, which shows only once
    /// the line ends, wrapped at the pty's edge. Its sequences go on after
    /// a cut, so the colours stay right.
    Held {
        text: String,
        sequences: String,
        /// The columns used of the last wrapped line.
        used: usize,
        wrapped: bool,
    },
    Cut,
}

impl Gutter {
    pub fn new(prefix: String, width: usize, ellipsis: &'static str) -> Self {
        Self {
            prefix,
            width,
            ellipsis,
            limit: None,
            parser: Parser::default(),
            start: true,
            empty: true,
            rows: Rows::default(),
            column: 0,
            fit: Fit::Open,
            returned: false,
        }
    }

    /// The terminal's `columns`, `None` where a line is never cut. The
    /// program's pty is as wide less the gutter.
    pub fn fit(&mut self, columns: Option<usize>) {
        self.limit = columns.map(|columns| columns.saturating_sub(self.width));
    }

    pub fn feed(&mut self, data: &str) -> String {
        let mut text = String::with_capacity(data.len());
        for next in data.chars() {
            let token = self.parser.push(next);
            if self.returned && !matches!(token, None | Some(Token::Char('\n'))) {
                self.redraw(&mut text);
            }

            match token {
                Some(Token::Char(character)) => self.char(character, &mut text),
                Some(Token::Csi { raw, params, last }) => self.csi(&raw, &params, last, &mut text),
                Some(Token::Other(raw)) => self.pass(&raw, &mut text),
                None => {}
            }
        }

        text
    }

    /// The line break a line of our own needs first, when the output left
    /// its line open.
    pub fn close(&mut self) -> String {
        let mut text = String::new();
        self.end(&mut text);
        if !self.empty {
            text.push('\n');
        }

        self.start = true;
        self.empty = true;
        self.returned = false;
        self.rows = Rows::default();
        self.column = 0;
        text
    }

    fn char(&mut self, character: char, text: &mut String) {
        match character {
            '\r' if self.wraps() => self.returned = true,
            '\r' => self.redraw(text),
            '\n' => {
                self.end(text);
                if core::mem::take(&mut self.returned) {
                    text.push('\r');
                }

                if self.empty {
                    text.push_str(&self.prefix);
                }

                text.push('\n');
                self.down(1);
                self.home();
            }
            '\u{8}' => {
                self.settle(text);
                text.push(character);
                self.column = self.column.saturating_sub(1);
            }
            _ if character.is_control() => self.pass(character.encode_utf8(&mut [0; 4]), text),
            _ => self.print(character, text),
        }
    }

    fn print(&mut self, character: char, text: &mut String) {
        self.gutter(text);
        let column = self.column;
        let width = character.width().unwrap_or(0);
        self.column += width;

        let Some(limit) = self.limit else {
            text.push(character);
            return;
        };

        if matches!(self.fit, Fit::Open) && column + width + self.ellipsis.width() > limit {
            self.fit = Fit::Held {
                text: String::new(),
                sequences: String::new(),
                used: column,
                wrapped: false,
            };
        }

        match &mut self.fit {
            Fit::Cut => {}
            Fit::Open => text.push(character),
            Fit::Held {
                text: held,
                sequences: _,
                used,
                wrapped,
            } => {
                if *used + width > limit {
                    held.push('\n');
                    held.push_str(&self.prefix);
                    *used = 0;
                    *wrapped = true;
                }

                held.push(character);
                *used += width;

                if held.len() > MAX_HELD {
                    self.settle(text);
                    self.fit = Fit::Cut;
                }
            }
        }
    }

    fn csi(&mut self, raw: &str, params: &str, last: char, text: &mut String) {
        match last {
            'm' => {
                self.gutter(text);
                self.pass(raw, text);
            }
            'A' | 'B' | 'E' | 'F' => {
                self.settle(text);
                text.push_str(raw);
                if matches!(last, 'A' | 'F') {
                    self.up(count(params));
                } else {
                    self.down(count(params));
                }

                if matches!(last, 'E' | 'F') {
                    self.home();
                }
            }
            'G' => {
                self.settle(text);
                let column = count(params);
                let moved = format!("\u{1b}[{}G", column + self.width);
                self.move_to(column, raw, &moved, text);
            }
            'H' | 'f' => {
                self.settle(text);
                let (row, column) = params.split_once(';').unwrap_or((params, ""));
                let column = count(column);
                let gutter = format!("\u{1b}[{row}H{}", self.prefix);
                let moved = format!("{gutter}\u{1b}[{row};{}{last}", column + self.width);
                self.start = false;
                self.empty = false;
                self.move_to(column, raw, &moved, text);
            }
            'C' | 'D' => {
                self.settle(text);
                text.push_str(raw);
                self.column = if last == 'C' {
                    self.column + count(params)
                } else {
                    self.column.saturating_sub(count(params))
                };
            }
            _ => self.pass(raw, text),
        }
    }

    /// A move to the program's `column`: `raw` to column 1, else `moved`.
    fn move_to(&mut self, column: usize, raw: &str, moved: &str, text: &mut String) {
        if column <= 1 {
            text.push_str(raw);
            self.home();
            return;
        }

        self.gutter(text);
        text.push_str(moved);
        self.column = column - 1;
    }

    /// The gutter in front of the first text of a line.
    fn gutter(&mut self, text: &mut String) {
        if self.start {
            text.push_str(&self.prefix);
            self.start = false;
            self.empty = false;
        }
    }

    /// A sequence or control character that takes no column.
    fn pass(&mut self, raw: &str, text: &mut String) {
        match &mut self.fit {
            Fit::Held {
                text: held,
                sequences,
                used: _,
                wrapped: _,
            } => {
                held.push_str(raw);
                sequences.push_str(raw);
            }
            Fit::Open | Fit::Cut => text.push_str(raw),
        }
    }

    /// The program draws on in the line: what fits of it shows.
    fn settle(&mut self, text: &mut String) {
        if let Fit::Held {
            text: held,
            sequences,
            used: _,
            wrapped,
        } = core::mem::take(&mut self.fit)
        {
            if wrapped {
                text.push_str(self.ellipsis);
                text.push_str(&sequences);
            } else {
                text.push_str(&held);
            }
        }
    }

    /// The line ends. The lowest one shows whole. One above it stands
    /// between lines the program counts, so it takes no more rows.
    fn end(&mut self, text: &mut String) {
        if let Fit::Held {
            text: held,
            sequences: _,
            used: _,
            wrapped: _,
        } = &self.fit
            && self.rows.up == 0
        {
            text.push_str(held);
            self.fit = Fit::Open;
        }

        self.settle(text);
    }

    const fn wraps(&self) -> bool {
        matches!(
            self.fit,
            Fit::Held {
                text: _,
                sequences: _,
                used: _,
                wrapped: true,
            }
        )
    }

    fn redraw(&mut self, text: &mut String) {
        self.returned = false;
        self.settle(text);
        text.push('\r');
        self.home();
    }

    const fn home(&mut self) {
        self.start = true;
        self.column = 0;
    }

    const fn up(&mut self, rows: usize) {
        if self.rows.up == 0 {
            self.rows.lowest_empty = self.empty;
        }

        self.rows.up += rows;
        self.empty = false;
    }

    /// Down `rows`: back on the lowest line drawn, or past it onto one
    /// that holds nothing yet.
    const fn down(&mut self, rows: usize) {
        if self.rows.up > rows {
            self.rows.up -= rows;
            self.empty = false;
        } else if self.rows.up == rows && rows > 0 {
            self.rows.up = 0;
            self.empty = self.rows.lowest_empty;
        } else {
            self.rows.up = 0;
            self.empty = true;
        }
    }
}

/// A sequence's count or column, 1 when it is left out or 0. A terminal's
/// size is a `u16`, and a larger number would overflow a column.
fn count(params: &str) -> usize {
    params
        .parse::<usize>()
        .map_or(1, |count| count.clamp(1, usize::from(u16::MAX)))
}
