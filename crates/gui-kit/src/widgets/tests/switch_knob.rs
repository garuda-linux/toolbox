use egui::{Color32, Theme};

use super::super::switch;
use crate::palette::Palette;
use crate::testing::{circle_fills, harness};
use crate::tokens::Tokens;

fn knob(theme: Theme, on: bool) -> Color32 {
    let mut harness = harness(200.0, 80.0).build_ui(move |ui| {
        switch(ui, on, "Wi-Fi");
    });

    harness.ctx.set_theme(theme);
    harness.run();

    *circle_fills(&harness)
        .last()
        .expect("the switch has a knob")
}

/// Breeze's knob is the field colour, on and off, in both themes.
#[test]
fn the_knob_is_the_field_colour_on_and_off() {
    for theme in [Theme::Dark, Theme::Light] {
        let tokens = Tokens::derive(&Palette::fallback(theme), theme);

        assert_eq!(knob(theme, true), tokens.field, "{theme:?}: on");
        assert_eq!(knob(theme, false), tokens.field, "{theme:?}: off");
    }
}
