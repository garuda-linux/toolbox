//! Two texts side by side with a pick per change, as the merge dialog
//! shows a copy beside the file in use.

use egui::accesskit::{Role, Toggled};
use egui_kittest::kittest::{NodeT as _, Queryable as _};

use super::super::{Side, SidePick, Sides};
use crate::testing::{fill_under, harness, painted_text, painted_text_within};

const LONG: &str = "#Color and many more words that do not fit one line of half a narrow window\n";

type Shown = egui_kittest::Harness<'static, Pick>;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Pick {
    Keep,
    Take,
}

fn change(current: &'static str, pick: Pick) -> Shown {
    let mut harness = harness(480.0, 240.0).build_ui_state(
        move |ui, pick: &mut Pick| {
            Sides::show(ui, |sides| {
                sides.heading(["Current File", "New File"]);
                sides.same("#UseSyslog\n");
                let asked = sides.pick(
                    "change",
                    SidePick {
                        name: "Change 1",
                        sides: [
                            Side {
                                value: Pick::Keep,
                                label: "Keep Current",
                                text: current,
                            },
                            Side {
                                value: Pick::Take,
                                label: "Take New",
                                text: "Color\n",
                            },
                        ],
                        current: *pick,
                    },
                );

                if let Some(asked) = asked {
                    *pick = asked;
                }

                sides.note("72 unchanged lines");
            });
        },
        pick,
    );

    harness.run();
    harness
}

fn side<'a>(harness: &'a Shown, label: &'a str) -> egui_kittest::Node<'a> {
    harness.get_by_role_and_label(Role::RadioButton, label)
}

#[test]
fn a_click_on_a_side_picks_it() {
    let mut harness = change("#Color\n", Pick::Keep);

    side(&harness, "Take New").click();
    harness.run();

    assert_eq!(*harness.state(), Pick::Take);
    assert_eq!(
        side(&harness, "Take New").accesskit_node().toggled(),
        Some(Toggled::True)
    );
}

#[test]
fn the_sides_are_one_radio_group_named_by_the_change() {
    let harness = change("#Color\n", Pick::Keep);
    let group = harness.get_by_role_and_label(Role::RadioGroup, "Change 1");

    for label in ["Keep Current", "Take New"] {
        assert!(
            group
                .query_by_role_and_label(Role::RadioButton, label)
                .is_some(),
            "{label}"
        );
    }
}

#[test]
fn a_side_says_its_lines() {
    let harness = change("#Color\n", Pick::Keep);

    assert_eq!(
        side(&harness, "Take New").accesskit_node().description(),
        Some("Color".to_owned())
    );
}

#[test]
fn an_arrow_key_moves_the_pick_to_the_other_side() {
    let mut harness = change("#Color\n", Pick::Keep);

    harness.key_press(egui::Key::Tab);
    harness.run();
    assert!(side(&harness, "Keep Current").is_focused());

    harness.key_press(egui::Key::ArrowRight);
    harness.run();

    assert_eq!(*harness.state(), Pick::Take);
    assert!(side(&harness, "Take New").is_focused());
}

#[test]
fn a_long_line_wraps_inside_its_column() {
    let short = change("#Color\n", Pick::Keep);
    let long = change(LONG, Pick::Keep);

    let keep = side(&long, "Keep Current").rect();
    let take = side(&long, "Take New").rect();

    assert!(
        keep.height() > side(&short, "Keep Current").rect().height(),
        "the wrapped line makes its side taller"
    );
    assert!(
        (keep.height() - take.height()).abs() < 0.5,
        "both sides are as tall as the taller one"
    );
    assert!(keep.right() <= take.left(), "the columns do not overlap");

    let text = painted_text(&long, LONG.trim_end()).expect("the long line is painted");
    let right = text.pos.x + text.galley.size().x;
    assert!(
        right <= keep.right(),
        "the text ends at {right}, its column at {}",
        keep.right()
    );
}

#[test]
fn unchanged_lines_show_in_both_columns() {
    let harness = change("#Color\n", Pick::Keep);

    for label in ["Keep Current", "Take New"] {
        let column = side(&harness, label).rect().expand2(egui::vec2(0.0, 400.0));

        assert!(
            painted_text_within(&harness, "#UseSyslog", column).is_some(),
            "in the column of {label}"
        );
    }
}

/// The side that is not chosen is dimmed, yet it stays text to read.
#[test]
fn both_sides_read_on_their_fill() {
    for theme in [egui::Theme::Dark, egui::Theme::Light] {
        let mut harness = change("#Color\n", Pick::Keep);
        harness.ctx.set_theme(theme);
        harness.run();

        let tokens = crate::tokens::current(&harness.ctx);
        let colours = ["#Color", "Color"].map(|text| {
            let painted = painted_text(&harness, text).expect("the line is painted");
            let fill = fill_under(&harness, painted.pos + egui::vec2(1.0, 1.0))
                .expect("a change lies on a fill");

            (painted.fallback_color, fill)
        });

        let [(kept, _), (dropped, _)] = colours;
        assert_eq!(kept, tokens.text, "{theme:?}: the chosen side");
        assert_ne!(dropped, tokens.text, "{theme:?}: the other side is dimmed");

        for (ink, fill) in colours {
            let ratio = crate::tokens::contrast(ink, fill);
            assert!(ratio >= 4.5, "{theme:?}: {ink:?} on {fill:?} is {ratio}");
        }
    }
}
