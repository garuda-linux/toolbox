//! The chips that filter a page by section, the first of which shows
//! every section.

use egui::{AsIdSalt, Ui};

use super::counted_chips;

/// One chip: what picking it filters by, its label and the count beside
/// the label.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Chip<'a, T> {
    pub id: T,
    pub title: &'a str,
    pub count: Option<&'a str>,
}

/// The chips in a row. The chip whose `id` is `None` shows every section.
/// A second click on the picked chip shows every section again. `Some`
/// with the new pick when a chip was clicked this frame.
pub fn filter_chips<T>(
    ui: &mut Ui,
    salt: impl AsIdSalt,
    chips: &[Chip<'_, Option<T>>],
    current: Option<T>,
) -> Option<Option<T>>
where
    T: PartialEq + Copy,
{
    let options: Vec<_> = chips
        .iter()
        .map(|chip| (chip.id, chip.title, chip.count))
        .collect();

    let clicked = counted_chips(ui, salt, &options, current).value?;
    Some(clicked.filter(|clicked| current != Some(*clicked)))
}
