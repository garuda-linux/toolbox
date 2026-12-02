//! The chips that filter a page by section, the first of which shows
//! every section.

use egui::{AsIdSalt, Ui};

use super::{Chip, counted_chips};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Filter<T> {
    All,
    Only(T),
}

/// A page keeps its pick as an `Option`, `None` for every section.
impl<T> From<Option<T>> for Filter<T> {
    fn from(picked: Option<T>) -> Self {
        picked.map_or(Self::All, Self::Only)
    }
}

impl<T> From<Filter<T>> for Option<T> {
    fn from(filter: Filter<T>) -> Self {
        match filter {
            Filter::All => None,
            Filter::Only(picked) => Some(picked),
        }
    }
}

/// The chips in a row. The chip of [`Filter::All`] shows every section. A
/// second click on the picked chip shows every section again. `Some` with
/// the new pick when a chip was clicked this frame.
pub fn filter_chips<T>(
    ui: &mut Ui,
    salt: impl AsIdSalt,
    chips: &[Chip<'_, Filter<T>>],
    current: Filter<T>,
) -> Option<Filter<T>>
where
    T: PartialEq + Copy,
{
    let clicked = counted_chips(ui, salt, chips, current).value?;
    match clicked {
        Filter::Only(_) if clicked == current => Some(Filter::All),
        Filter::Only(_) | Filter::All => Some(clicked),
    }
}
