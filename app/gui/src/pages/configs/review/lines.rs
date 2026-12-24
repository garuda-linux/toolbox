//! The review's diff rows, measured once per comparison: how wide the
//! widest line is and how many digits the numbers take. The view then
//! lays out only the rows in sight, and its sideways extent is known
//! before a long line scrolls into view.

#[cfg(test)]
mod tests;

use toolbox_core::features::configs::diff::{Kind, Row};
use toolbox_gui_kit::row_cache::RowCache;

/// egui lays a tab out as this many spaces.
const TAB_COLUMNS: usize = 4;

#[derive(Debug, PartialEq, Eq)]
pub struct Rows {
    pub lines: Vec<Row>,
    /// The most columns a line's text takes, a tab as [`TAB_COLUMNS`].
    pub columns: u16,
    pub digits: u16,
}

impl Rows {
    pub fn of(lines: &[Row]) -> Self {
        let lines = lines.to_vec();

        let widest = lines
            .iter()
            .filter(|row| !matches!(row.kind, Kind::Hunk(_)))
            .map(|row| columns(row.text()))
            .max()
            .unwrap_or_default();

        let highest = lines
            .iter()
            .flat_map(|row| [row.old, row.new])
            .flatten()
            .max()
            .unwrap_or(1);

        Self {
            lines,
            columns: u16::try_from(widest).unwrap_or(u16::MAX),
            digits: u16::try_from(highest.checked_ilog10().unwrap_or(0) + 1).unwrap_or(u16::MAX),
        }
    }
}

/// The rows, measured again only for a new comparison, so a frame
/// compares a number and not the whole diff.
pub type Measured = RowCache<u64, Rows>;

fn columns(text: &str) -> usize {
    text.chars()
        .map(|character| if character == '\t' { TAB_COLUMNS } else { 1 })
        .sum()
}
