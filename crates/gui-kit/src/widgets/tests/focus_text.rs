//! The label of a control that keyboard focus fills reaches 4.5:1 on the
//! fill, as the text of a focused push button does.

use egui::accesskit::Role;
use egui::{Color32, Theme, Ui};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable as _;

use super::super::buttons::{ButtonKind, PillButton};
use super::super::{counted_disclosure, text_button};
use crate::testing::{fill_under, harness, painted_text, tab_into, tinted_rects};
use crate::tokens::{self, Tokens, contrast};

const LABEL: &str = "Apply";
const RATIO: f32 = 4.5;

/// The label's colour, the fill under it and the tokens, with `kind`
/// reached by Tab.
fn focused(kind: ButtonKind, theme: Theme) -> (Color32, Color32, Tokens) {
    let mut harness: Harness<'static> = harness(300.0, 120.0)
        .build_ui(move |ui: &mut Ui| _ = PillButton::new(LABEL, kind).show(ui));

    harness.ctx.set_theme(theme);
    harness.run();
    assert!(tab_into(&mut harness, Role::Button), "{kind:?} takes Tab");
    harness.run();

    let centre = harness.get_by_label(LABEL).rect().center();

    // The label is laid out without a colour, so it is painted in the
    // fallback colour the shape carries.
    let ink = painted_text(&harness, LABEL)
        .expect("the label is painted")
        .fallback_color;

    let fill = fill_under(&harness, centre).expect("the button is filled");
    (ink, fill, Tokens::clone(&tokens::current(&harness.ctx)))
}

#[test]
fn a_focused_button_label_reads_at_4_5_on_the_focus_fill() {
    for theme in [Theme::Dark, Theme::Light] {
        for kind in [
            ButtonKind::Primary,
            ButtonKind::Soft,
            ButtonKind::Danger,
            ButtonKind::Ghost,
        ] {
            let (ink, fill, tokens) = focused(kind, theme);

            assert_eq!(fill, tokens.focus_fill, "{theme:?}: {kind:?} fill");
            let ratio = contrast(ink, fill);
            assert!(
                ratio >= RATIO,
                "{theme:?}: {kind:?} label {ink:?} {ratio:.2}:1 on {fill:?}, token {:?}",
                tokens.on_focus
            );
        }
    }
}

/// The words `texts` of the first button `add` draws, reached by Tab, with
/// what was painted last under each.
fn on_focus(theme: Theme, texts: &[&str], add: fn(&mut Ui)) -> Vec<(Color32, Color32)> {
    let mut harness: Harness<'static> = harness(300.0, 120.0).with_theme(theme).build_ui(add);
    harness.run();
    assert!(tab_into(&mut harness, Role::Button));
    harness.run();

    texts
        .iter()
        .map(|text| {
            let painted = painted_text(&harness, text).expect("painted");
            let middle = painted.pos + painted.galley.rect.center().to_vec2();
            let ink = painted
                .override_text_color
                .unwrap_or(painted.fallback_color);

            (ink, fill_under(&harness, middle).expect("filled"))
        })
        .collect()
}

#[test]
fn a_focused_fold_and_text_button_read_at_4_5_on_their_fill() {
    for theme in [Theme::Dark, Theme::Light] {
        let fold = on_focus(theme, &["DKMS Modules", "2"], |ui| {
            _ = counted_disclosure(ui, "DKMS Modules", "2", false);
        });

        let link = on_focus(theme, &["linux"], |ui| {
            _ = text_button(ui, "linux", "Open linux");
        });

        for (ink, fill) in fold.into_iter().chain(link) {
            let ratio = contrast(ink, fill);

            assert!(
                ratio >= RATIO,
                "{theme:?}: {ink:?} {ratio:.2}:1 on {fill:?}"
            );
        }
    }
}

/// The chevron is drawn before the words, in the same colour.
#[test]
fn a_focused_fold_draws_its_chevron_in_the_colour_of_its_words() {
    let mut harness: Harness<'static> =
        harness(300.0, 120.0).build_ui(|ui| _ = counted_disclosure(ui, "DKMS Modules", "2", false));

    harness.run();
    assert!(tab_into(&mut harness, Role::Button));
    harness.run();

    let ink = tokens::current(&harness.ctx).on_focus;
    assert_eq!(tinted_rects(&harness, ink).len(), 1);
}
