use std::borrow::Cow;

use anstyle::{AnsiColor, Color};

use super::DIM;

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
    pub(super) const fn sign(self) -> Option<(&'static str, anstyle::Style)> {
        let green = anstyle::Style::new().fg_color(Some(Color::Ansi(AnsiColor::Green)));
        let yellow = anstyle::Style::new().fg_color(Some(Color::Ansi(AnsiColor::Yellow)));
        let red = anstyle::Style::new().fg_color(Some(Color::Ansi(AnsiColor::Red)));

        match self {
            Self::On => Some(("●", green)),
            Self::Off => Some(("○", DIM)),
            Self::Unknown => Some(("?", yellow)),
            Self::Problem => Some(("✗", red)),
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
    /// nothing in them may steer the terminal.
    pub fn new(mark: Mark, cells: Vec<String>) -> Self {
        Self::of(mark, cells.into_iter().map(Cow::Owned))
    }

    /// A row with no state of its own.
    pub fn plain(cells: Vec<String>) -> Self {
        Self::new(Mark::Blank, cells)
    }

    /// A row of borrowed text, as most lists build them. A cell stays
    /// borrowed unless it holds a hidden character.
    pub fn cells(mark: Mark, cells: &[&'a str]) -> Self {
        Self::of(mark, cells.iter().copied().map(Cow::Borrowed))
    }

    fn of(mark: Mark, cells: impl Iterator<Item = Cow<'a, str>>) -> Self {
        Self {
            mark,
            cells: cells.map(shown).collect(),
        }
    }
}

fn shown(cell: Cow<'_, str>) -> Cow<'_, str> {
    if cell.chars().any(toolbox_text::is_hidden) {
        Cow::Owned(toolbox_text::plain(&cell).into_string())
    } else {
        cell
    }
}
