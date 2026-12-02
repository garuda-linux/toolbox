use egui::{Color32, Theme};

use super::super::{Tokens, contrast};
use crate::palette::Palette;

fn both() -> [(Theme, Tokens); 2] {
    [Theme::Dark, Theme::Light]
        .map(|theme| (theme, Tokens::derive(&Palette::fallback(theme), theme)))
}

fn statuses(tokens: &Tokens) -> [(&'static str, Color32, Color32); 4] {
    [
        ("error", tokens.error, tokens.banner_wash(tokens.error)),
        (
            "warning",
            tokens.warning,
            tokens.banner_wash(tokens.warning),
        ),
        (
            "success",
            tokens.success,
            tokens.banner_wash(tokens.success),
        ),
        ("accent", tokens.accent, tokens.accent_soft),
    ]
}

#[test]
fn a_status_glyph_keeps_its_colour_at_three_to_one_on_its_soft_tile() {
    for (theme, tokens) in both() {
        for (name, colour, _) in statuses(&tokens) {
            let tile = tokens.status_tile(colour);
            let ratio = contrast(tile.ink, tile.fill);

            assert_eq!(tile.ink, colour, "{theme:?} {name}");
            assert!(ratio >= 3.0, "{theme:?} {name}: {ratio:.2}:1");
        }
    }
}

#[test]
fn a_status_tile_is_a_wash_that_stands_out_on_its_banner() {
    for (theme, tokens) in both() {
        for (name, colour, banner) in statuses(&tokens) {
            let tile = tokens.status_tile(colour);
            let on_card = contrast(tile.fill, tokens.card);
            let on_banner = contrast(tile.fill, banner);

            assert!(on_card < contrast(colour, tokens.card), "{theme:?} {name}");
            assert!(
                on_card >= 1.15,
                "{theme:?} {name}: {on_card:.2}:1 on the card"
            );
            assert!(
                on_banner >= 1.08,
                "{theme:?} {name}: {on_banner:.2}:1 on the banner"
            );
        }
    }
}
