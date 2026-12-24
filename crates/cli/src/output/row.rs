use std::borrow::Cow;

use anstyle::{AnsiColor, Color};

use super::{DIM, Glyphs};

/// A row's state, shown as a coloured sign before it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mark {
    /// Running, installed, enabled.
    On,
    /// Stopped, not installed, disabled.
    Off,
    /// Not read.
    Unknown,
    /// Failed or broken.
    Problem,
    /// No state of its own.
    Blank,
}

impl Mark {
    pub(super) const fn sign(self, glyphs: Glyphs) -> Option<(&'static str, anstyle::Style)> {
        let green = anstyle::Style::new().fg_color(Some(Color::Ansi(AnsiColor::Green)));
        let yellow = anstyle::Style::new().fg_color(Some(Color::Ansi(AnsiColor::Yellow)));
        let red = anstyle::Style::new().fg_color(Some(Color::Ansi(AnsiColor::Red)));
        let ascii = matches!(glyphs, Glyphs::Ascii);

        match self {
            Self::On => Some((if ascii { "*" } else { "●" }, green)),
            Self::Off => Some((if ascii { "o" } else { "○" }, DIM)),
            Self::Unknown => Some(("?", yellow)),
            Self::Problem => Some((if ascii { "x" } else { "✗" }, red)),
            Self::Blank => None,
        }
    }
}

/// One line of a list: its state and its cells, the first one its name.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Row<'a> {
    pub mark: Mark,
    pub cells: Vec<Cow<'a, str>>,
}

impl<'a> Row<'a> {
    /// Cells hold text from outside too (a packager's description), so
    /// nothing in them may steer the terminal. A borrowed cell stays
    /// borrowed unless it holds a hidden character.
    pub fn new<C>(mark: Mark, cells: impl IntoIterator<Item = C>) -> Self
    where
        C: Into<Cow<'a, str>>,
    {
        Self {
            mark,
            cells: cells.into_iter().map(|cell| shown(cell.into())).collect(),
        }
    }

    pub fn plain<C>(cells: impl IntoIterator<Item = C>) -> Self
    where
        C: Into<Cow<'a, str>>,
    {
        Self::new(Mark::Blank, cells)
    }
}

fn shown(cell: Cow<'_, str>) -> Cow<'_, str> {
    if cell.chars().any(toolbox_text::is_hidden) {
        Cow::Owned(toolbox_text::plain(&cell).into_string())
    } else {
        cell
    }
}
