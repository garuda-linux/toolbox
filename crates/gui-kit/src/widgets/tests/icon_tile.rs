//! Icons draw plain, as KDE draws them: no tile behind a row, a link or
//! a status, and the sizes of Kirigami's icons.

use super::super::icon_tile::ICON_EDGE;
use super::super::{NavLook, NavWidth, Tone, nav_row};
use crate::icons::{self, colour};
use crate::testing::{harness, textured_rects, tinted_rects};
use crate::tokens::{self, Sizes};

#[test]
fn icon_sizes_follow_kirigami() {
    assert_eq!(ICON_EDGE, 22.0);
}

#[test]
fn the_statuses_take_dialog_icons_and_neutral_takes_information() {
    assert_eq!(Tone::Accent.glyph().name(), "dialog-information");
    assert_eq!(Tone::Neutral.glyph().name(), "dialog-information");
    assert_eq!(Tone::Warning.glyph().name(), "dialog-warning");
    assert_eq!(Tone::Success.glyph().name(), "dialog-positive");
    assert_eq!(Tone::Error.glyph().name(), "dialog-error");
    assert!(!Tone::Error.glyph().is_glyph());
}

#[test]
fn a_sidebar_entry_is_item_high_and_its_icon_is_22_points() {
    let look = NavLook {
        width: NavWidth::Expanded,
        height: Sizes::DEFAULT.nav_row_height,
    };

    let mut harness = harness(300.0, 200.0).build_ui(move |ui| {
        let entry = nav_row(ui, icons::GO_HOME, "Home", true, look);

        assert!((entry.rect.height() - 36.0).abs() < 0.5, "{entry:?}");
    });

    harness.run();
    let icon = textured_rects(&harness).first().copied();
    assert!(
        icon.is_some_and(|rect| (rect.width() - 22.0).abs() < 0.5),
        "{icon:?}"
    );
}

#[test]
fn a_one_colour_icon_takes_the_text_colour_on_the_open_entry_only() {
    let look = NavLook {
        width: NavWidth::Collapsed,
        height: Sizes::DEFAULT.nav_row_height,
    };

    for (icon, open, inked) in [
        (colour::PACKAGE_X_GENERIC, true, 1),
        (colour::PACKAGE_X_GENERIC, false, 0),
        (colour::PLASMADISCOVER, true, 0),
    ] {
        let mut harness = harness(100.0, 100.0).build_ui(move |ui| {
            nav_row(ui, icon, "Packages", open, look);
        });

        harness.run();

        let ink = tokens::current(&harness.ctx).selection_text;

        assert_eq!(tinted_rects(&harness, ink).len(), inked, "{icon:?} {open}");
    }
}
