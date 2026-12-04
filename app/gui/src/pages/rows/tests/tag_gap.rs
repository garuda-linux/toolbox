//! A tag beside a card row's title: above the next line, its words
//! inside it, the line below where it is without a tag.

use egui::accesskit::Role;
use egui::{Label, Rect, Ui};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable as _;
use toolbox_gui_kit::fonts::{BODY, SMALL, Weight};
use toolbox_gui_kit::testing::{capitals_top, harness, painted_text};
use toolbox_gui_kit::tokens;
use toolbox_gui_kit::widgets::{Place, Tone, Wrap, card, card_row, rich, tag, title_line};

use super::text_rect;

/// Off by at most this, two edges count as one.
const SAME: f32 = 1.0;

/// Titles without ascenders, so their first ink is the capitals' top.
const TAGGED: &str = "Zram";
const PLAIN: &str = "Swap";
/// A tag with a descender, which must stay inside the pill.
const TAG: &str = "Dependency";
const TAGGED_LINE: &str = "The line under the tagged title";
const PLAIN_LINE: &str = "The line under the plain title";

#[derive(Clone, Copy)]
struct Rows {
    tagged: Rect,
    plain: Rect,
}

fn row(ui: &mut Ui, (name, below, tagged): (&str, &str, bool)) {
    let tokens = tokens::current(ui.ctx());
    title_line(ui, Wrap::OneLine, |ui| {
        ui.label(rich(ui, name, Weight::SemiBold, BODY, tokens.text));
        if tagged {
            tag(ui, TAG, Tone::Accent);
        }
    });

    let line = rich(ui, below, Weight::Regular, SMALL, tokens.secondary);
    ui.add(Label::new(line));
}

fn drawn() -> (Harness<'static, Rows>, Rows) {
    let mut harness = harness(800.0, 300.0).build_ui_state(
        |ui, rows: &mut Rows| {
            card(ui, |ui| {
                rows.tagged = card_row(ui, Place::First, |ui| row(ui, (TAGGED, TAGGED_LINE, true)))
                    .response
                    .rect;
                rows.plain = card_row(ui, Place::Rest, |ui| row(ui, (PLAIN, PLAIN_LINE, false)))
                    .response
                    .rect;
            });
        },
        Rows {
            tagged: Rect::NOTHING,
            plain: Rect::NOTHING,
        },
    );

    harness.run();
    let rows = *harness.state();
    (harness, rows)
}

/// The tag's own box, which its accessible node carries. Its fill is a
/// tint of the tone, so it is not looked up by colour.
fn pill(harness: &Harness<'_, Rows>) -> Rect {
    harness.get_by_role_and_label(Role::Label, TAG).rect()
}

#[test]
fn a_tag_ends_above_the_next_line() {
    let (harness, _) = drawn();

    // The next line's box starts above its capitals, so the tag is measured
    // against the capitals, which is where the eye reads the line.
    let next = capitals_top(&harness, TAGGED_LINE).expect("the next line is painted");
    let pill = pill(&harness);

    assert!(
        pill.bottom() < next,
        "the tag ends at {}, the next line's capitals start at {next}",
        pill.bottom(),
    );
}

#[test]
fn a_tags_words_stay_inside_it() {
    let (harness, _) = drawn();
    let pill = pill(&harness);
    let shape = painted_text(&harness, TAG).expect("the tag's words are painted");
    let ink = shape.galley.mesh_bounds.translate(shape.pos.to_vec2());

    // A glyph's quad holds a pixel of soft edge around its ink.
    assert!(
        pill.expand(SAME).contains_rect(ink),
        "the words' ink {ink:?} leaves the tag {pill:?}"
    );
}

#[test]
fn a_tag_does_not_move_the_line_below() {
    let (harness, rows) = drawn();
    let tagged = text_rect(&harness, TAGGED_LINE).top() - rows.tagged.top();
    let plain = text_rect(&harness, PLAIN_LINE).top() - rows.plain.top();

    assert!(
        (tagged - plain).abs() < 0.5,
        "the line starts {tagged} into the tagged row, {plain} into the plain one"
    );
}
