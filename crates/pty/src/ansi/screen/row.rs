//! One line of the screen as cells, so cursor moves count columns as the
//! terminal does: a wide character takes two, a combining one none.

use unicode_width::UnicodeWidthChar as _;

/// The second cell of a wide character.
const TAIL: &str = "";
const BLANK: &str = " ";

#[derive(Debug, Default)]
pub(super) struct Row {
    cells: Vec<String>,
    /// What a pause showed of the row, without a line break after it.
    shown: Option<String>,
}

impl Row {
    pub fn text(&self) -> String {
        self.cells.concat()
    }

    pub const fn width(&self) -> usize {
        self.cells.len()
    }

    pub const fn is_empty(&self) -> bool {
        self.cells.is_empty()
    }

    pub const fn was_shown(&self) -> bool {
        self.shown.is_some()
    }

    /// What a pause shows of the row: the rest after what the last pause
    /// showed, or a line break and the text the program drew anew.
    pub fn show(&mut self) -> Vec<String> {
        let text = self.text();
        let before = self.shown.replace(text.clone());
        continued(before.as_deref(), text, "\n")
    }

    /// The row as final lines: the rest after what a pause showed, or an
    /// end to the shown part and the row as it was drawn last.
    pub fn lines(self) -> Vec<String> {
        continued(self.shown.as_deref(), self.text(), "")
    }

    /// Writes `character` at `column` and returns the columns it took.
    pub fn put(&mut self, column: usize, character: char) -> usize {
        let width = character.width().unwrap_or(0);
        if width == 0 {
            if let Some(cell) = column
                .checked_sub(1)
                .and_then(|left| self.cells.get_mut(left))
            {
                cell.push(character);
            }

            return 0;
        }

        if self.cells.len() < column + width {
            self.cells.resize(column + width, BLANK.to_owned());
        }

        for taken in column..column + width {
            self.split(taken);
        }

        if let Some(cell) = self.cells.get_mut(column) {
            cell.clear();
            cell.push(character);
        }

        if let Some(tail) = self.cells.get_mut(column + 1).filter(|_| width == 2) {
            TAIL.clone_into(tail);
        }

        width
    }

    /// ESC [ K with `mode`: 0 the cells from `column` on, 1 those up to
    /// it, 2 all.
    pub fn erase(&mut self, column: usize, mode: u16) {
        match mode {
            1 => {
                self.split(column);
                let end = (column + 1).min(self.cells.len());
                if let Some(cells) = self.cells.get_mut(..end) {
                    cells.fill(BLANK.to_owned());
                }
            }
            2 => self.cells.clear(),
            _ => {
                self.split(column);
                self.cells.truncate(column);
            }
        }
    }

    /// Blanks the other half of a wide character at `column`, which the
    /// next write or erase cuts.
    fn split(&mut self, column: usize) {
        let tail = self.cells.get(column).is_some_and(|cell| cell == TAIL);
        if let Some(head) = column.checked_sub(1).filter(|_| tail)
            && let Some(cell) = self.cells.get_mut(head)
        {
            BLANK.clone_into(cell);
        }

        let head = self.cells.get(column).is_some_and(|cell| cell != TAIL);
        if let Some(cell) = self
            .cells
            .get_mut(column + 1)
            .filter(|cell| head && *cell == TAIL)
        {
            BLANK.clone_into(cell);
        }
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
