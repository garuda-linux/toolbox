//! Word and line bounds for double and triple click, from alacritty's own
//! searches, so wide characters and wrapped lines come out right.

#[cfg(test)]
mod tests;

use alacritty_terminal::index::Point;

use crate::{CellPoint, Terminal};

impl Terminal {
    /// Marks the cells from the first point to the second, or none.
    pub const fn select(&mut self, points: Option<(CellPoint, CellPoint)>) {
        self.selection = points;
    }

    /// The marked cells, where the mark began first.
    pub const fn selection(&self) -> Option<(CellPoint, CellPoint)> {
        self.selection
    }

    pub(super) fn marked_text(&self) -> Option<String> {
        self.selection
            .map(|(start, end)| self.selection_text(start, end))
    }

    /// Drops the mark unless its cells still hold `text`. A program wrote
    /// into them otherwise, or a full scrollback moved the lines on, and a
    /// copy would take text nobody marked.
    pub(super) fn keep_mark_on(&mut self, text: Option<&str>) {
        if self.marked_text().as_deref() != text {
            self.selection = None;
        }
    }

    /// The word around `point`: the run of characters between spaces and
    /// the separators alacritty uses (brackets, quotes, `:` and others).
    pub fn word_bounds(&self, point: CellPoint) -> (CellPoint, CellPoint) {
        let point = self.engine_point(point);

        (
            self.cell_point(self.term.semantic_search_left(point)),
            self.cell_point(self.term.semantic_search_right(point)),
        )
    }

    pub fn line_bounds(&self, point: CellPoint) -> (CellPoint, CellPoint) {
        let point = self.engine_point(point);

        (
            self.cell_point(self.term.line_search_left(point)),
            self.cell_point(self.term.line_search_right(point)),
        )
    }

    fn cell_point(&self, point: Point) -> CellPoint {
        let line = point.line.0.saturating_add(self.history_offset());

        CellPoint {
            line: usize::try_from(line).unwrap_or_default(),
            column: point.column.0,
        }
    }
}
