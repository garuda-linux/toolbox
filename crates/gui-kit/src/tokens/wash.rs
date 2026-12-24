//! Washes of a colour over the card, for banners and the sides of a
//! change.

use egui::Color32;

use super::readability::Ends;
use super::{Tile, Tokens, fitted, mix};

const BANNER_WASH: f32 = 0.12;

impl Tokens {
    pub fn banner_wash(&self, colour: Color32) -> Color32 {
        mix(self.card, colour, BANNER_WASH)
    }

    /// The wash under both sides of a change between two texts, in no
    /// status colour, with the secondary text of the side not chosen.
    pub fn change_wash(&self) -> Tile {
        let fill = mix(self.card, self.text, BANNER_WASH);

        Tile {
            fill,
            ink: fitted(self.secondary, &[fill], Ends::of(self)),
        }
    }
}
