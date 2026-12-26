use std::path::{Path, PathBuf};

use toolbox_catalog::ToggleCatalog;
use toolbox_gui_kit::testing::{filled_rect, filled_rects, painted_text, textured_rects};
use toolbox_gui_kit::tokens::{self, LETTER_HUES};
use toolbox_gui_kit::widgets::hue_of;
use toolbox_plan::PackageName;

use super::super::TogglePage;
use super::super::entry::tile_package;
use super::{Plain, page, shipped};
use crate::artwork::Artwork;
use crate::catalogs::CatalogId;
use crate::pages::rows::PICTURE_SIZE;
use crate::pictures::{PictureFinder, Pictures};
use crate::testing::until;

struct Everything(PathBuf);

impl PictureFinder for Everything {
    fn find(&mut self, _theme: &str, _package: &PackageName) -> Option<PathBuf> {
        Some(self.0.clone())
    }
}

#[test]
fn the_tile_hue_follows_the_package_an_entry_checks_else_its_id() {
    let catalog = ToggleCatalog::parse(
        concat!(
            "[[section]]\nid = \"audio\"\ntitle = \"Audio\"\nicon = \"x\"\n",
            "[[section.entry]]\nid = \"strawberry-player\"\ntitle = \"Strawberry Player\"\n",
            "description = \"D\"\ncheck = { package = \"strawberry\" }\n",
            "[[section.entry]]\nid = \"bluetooth\"\ntitle = \"Bluetooth\"\n",
            "description = \"D\"\ncheck = { service = \"bluetooth.service\" }\n",
        ),
        "test.toml",
    )
    .expect("a valid catalog");

    let packages: Vec<&str> = catalog.entries().map(tile_package).collect();

    assert_eq!(packages, ["strawberry", "bluetooth"]);
}

#[test]
fn an_entry_without_a_picture_shows_its_initial_on_its_package_hue() {
    let harness = page(CatalogId::Setup, "strawberry");
    let tile = tokens::current(&harness.ctx).tiles.of(hue_of("strawberry"));

    let at = filled_rect(&harness, tile.fill).expect("no letter tile in the package's hue");
    assert!(
        (at.width() - PICTURE_SIZE).abs() < 0.5,
        "the tile is {at:?}"
    );
    assert!(
        (at.height() - PICTURE_SIZE).abs() < 0.5,
        "the tile is {at:?}"
    );
    assert!(
        painted_text(&harness, "S").is_some(),
        "no initial on the tile"
    );
}

#[test]
fn rows_with_and_without_a_picture_start_their_picture_at_one_edge() {
    let harness = page(CatalogId::Gaming, "");
    let fills = tokens::current(&harness.ctx).tiles;
    let mut slots: Vec<egui::Rect> = (0..LETTER_HUES)
        .flat_map(|hue| filled_rects(&harness, fills.of(hue).fill))
        .chain(textured_rects(&harness))
        .filter(|rect| (rect.width() - PICTURE_SIZE).abs() < 0.5)
        .collect();

    slots.sort_by(|one, other| one.left().total_cmp(&other.left()));
    let (Some(first), Some(last)) = (slots.first(), slots.last()) else {
        panic!("the page shows no pictures or letter tiles");
    };

    assert!(slots.len() > 1, "only one row shows a picture");
    assert!(
        (last.left() - first.left()).abs() < 0.5,
        "pictures start at {} and {}",
        first.left(),
        last.left()
    );
}

/// The catalog ships no picture of the assistant's apps, so theirs come
/// from where App Catalog takes them.
#[test]
fn an_entry_without_a_picture_of_its_own_shows_its_packages() {
    let file =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data/catalog/icons/gaming/steam.png");

    let pictures = Pictures::spawn(egui::Context::default(), Everything(file));
    pictures.set_theme("test");

    let mut fixture = shipped();
    fixture.services.artwork = Artwork::new(Some(pictures));

    let mut page = TogglePage::new(CatalogId::Setup, "page-setup", "page-setup-subtitle");
    "strawberry".clone_into(&mut page.search);
    let mut harness = fixture.harness(Plain(page));

    // The lookup and the decoding run on threads of their own.
    until("the letter tile stays", || {
        harness.step();
        painted_text(&harness, "S").is_none()
    });

    assert!(
        textured_rects(&harness)
            .iter()
            .any(|rect| (rect.width() - PICTURE_SIZE).abs() < 0.5)
    );
}
