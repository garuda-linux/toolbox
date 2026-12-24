//! The palette shows an app with the picture App Catalog has for it.

use toolbox_gui::testing::until;
use toolbox_gui_kit::testing::textured_rects;

use super::{Table, pictured, source_catalogs, source_tree, system};
use crate::common::palette;
use crate::palette_sections::row_starting;

#[test]
fn an_app_in_the_palette_shows_its_picture() {
    let file = source_tree().join("icons/gaming/steam.png");
    let table = Table(vec![("kate", file)]);
    let (mut harness, _runtime) = pictured(source_catalogs(), system(), Some(table));
    palette(&mut harness, "kate");

    // The lookup and the decoding run on threads of their own.
    until("the row keeps its letter tile", || {
        harness.step();
        let row = row_starting(&harness, "Kate");
        textured_rects(&harness)
            .iter()
            .any(|picture| row.contains_rect(*picture))
    });
}
