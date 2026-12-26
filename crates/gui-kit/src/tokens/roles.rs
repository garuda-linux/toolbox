//! The desktop roles that only some surfaces take: the information colour,
//! which information banners take, and the Complementary set, which the
//! passive notes take.

use egui::Color32;

use super::readability::Ends;
use super::{Surfaces, TEXT_CONTRAST, fitted, readable};
use crate::palette::Palette;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Roles {
    /// The scheme's link colour, blue in most as Breeze's information mark is.
    /// The accent where the desktop names none.
    pub information: Color32,
    /// The Complementary set's background, the window where the desktop names none.
    pub complementary: Color32,
    /// The Complementary set's text, the text where the desktop names none.
    pub complementary_text: Color32,
}

pub(super) fn derive(
    palette: &Palette,
    surfaces: &Surfaces,
    accent: Color32,
    ink: Color32,
    ends: Ends,
) -> Roles {
    let note = palette.complementary.unwrap_or(surfaces.window);
    Roles {
        information: fitted(palette.link.unwrap_or(accent), &surfaces.under_text(), ends),
        complementary: note,
        complementary_text: readable(
            palette.complementary_text.unwrap_or(ink),
            note,
            TEXT_CONTRAST,
            ends,
        ),
    }
}
