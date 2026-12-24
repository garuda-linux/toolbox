use core::fmt::Write as _;
use std::borrow::Cow;

use unicode_width::{UnicodeWidthChar as _, UnicodeWidthStr as _};

use super::GAP;

/// A cut column keeps at least this many columns, enough to tell its
/// cells apart.
const NARROWEST: usize = 10;

pub(super) fn widths<'a>(rows: impl Iterator<Item = &'a Vec<Cow<'a, str>>>) -> Vec<usize> {
    rows.fold(Vec::new(), |mut widths, row| {
        for (column, cell) in row.iter().enumerate() {
            let width = cell.width();
            match widths.get_mut(column) {
                Some(known) => *known = width.max(*known),
                None => widths.push(width),
            }
        }

        widths
    })
}

/// `cells` padded to `widths` and cut to them with `ellipsis`, each
/// painted by `look`, without the empty cells at the end.
pub(super) fn line(
    cells: &[Cow<'_, str>],
    widths: &[usize],
    ellipsis: &str,
    look: impl Fn(&str, usize) -> String,
) -> String {
    let used = cells
        .iter()
        .rposition(|cell| !cell.is_empty())
        .map_or(0, |last| last + 1);

    let mut line = String::new();

    for (column, (cell, width)) in cells.iter().zip(widths).take(used).enumerate() {
        let cell = cut(cell, *width, ellipsis);
        line.push_str(&look(&cell, column));

        if column + 1 < used {
            let room = width.saturating_sub(cell.width()) + GAP;
            write!(line, "{:room$}", "").ok();
        }
    }

    line
}

/// Narrows the columns after the name, the widest first and each down to
/// [`NARROWEST`] at most, until a row fits in `room` or none is left to
/// narrow. The last of equally wide ones goes first, since descriptions
/// and paths come last.
pub(super) fn fit(widths: &mut [usize], room: usize) {
    let used = widths.iter().sum::<usize>() + GAP * widths.len().saturating_sub(1);
    let mut over = used.saturating_sub(room);

    while over > 0 {
        let Some(widest) = widths
            .iter_mut()
            .skip(1)
            .filter(|width| **width > NARROWEST)
            .max_by_key(|width| **width)
        else {
            return;
        };

        let taken = over.min(*widest - NARROWEST);
        *widest -= taken;
        over -= taken;
    }
}

pub(super) fn cut<'a>(cell: &'a str, width: usize, ellipsis: &str) -> Cow<'a, str> {
    if cell.width() <= width {
        return Cow::Borrowed(cell);
    }

    let mut used = 0;
    let mut text = String::new();
    for char in cell.chars() {
        let wide = char.width().unwrap_or(0);
        if used + wide + ellipsis.width() > width {
            break;
        }

        used += wide;
        text.push(char);
    }

    text.push_str(ellipsis);
    Cow::Owned(text)
}
