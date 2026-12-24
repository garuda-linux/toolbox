//! A tag or a state on a selected row sits on the selection fill, so its words
//! take the selection's text colour, with the glass too.

use egui::{Theme, Ui};
use egui_kittest::Harness;

use super::super::{Tone, status_dot_on_row, tag_on_row};
use crate::testing::{harness, painted_text};
use crate::theme;
use crate::tokens::{self, contrast};

const TAG: &str = "AUR";
const STATE: &str = "Installs with Apply";

fn shown(theme: Theme, glass: bool) -> Harness<'static> {
    let mut harness = harness(300.0, 120.0)
        .with_theme(theme)
        .build_ui(|ui: &mut Ui| {
            _ = status_dot_on_row(ui, STATE, Tone::Accent, true);
            _ = tag_on_row(ui, TAG, true);
        });

    theme::set_translucent(&harness.ctx, glass);
    harness.run();
    harness
}

#[test]
fn a_tag_and_a_state_on_a_selected_row_are_drawn_in_the_selection_text() {
    for (theme, glass) in [
        (Theme::Dark, false),
        (Theme::Light, false),
        (Theme::Dark, true),
        (Theme::Light, true),
    ] {
        let harness = shown(theme, glass);
        let tokens = tokens::current(&harness.ctx);
        for words in [TAG, STATE] {
            let painted = painted_text(&harness, words).expect("the words are painted");
            let ink = painted
                .override_text_color
                .unwrap_or(painted.fallback_color);

            let ratio = contrast(ink, tokens.selection);
            assert!(
                ratio >= 4.5,
                "{theme:?}, glass {glass}: {words} {ratio:.2}:1 on the selection"
            );
            assert_eq!(ink, tokens.selection_text, "{theme:?}, glass {glass}");
        }
    }
}
