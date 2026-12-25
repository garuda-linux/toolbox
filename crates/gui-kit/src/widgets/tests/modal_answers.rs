use egui::accesskit::Role;
use egui::{Id, Key, Rect};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable as _;

use super::super::{ButtonKind, Modal, confirm_buttons_why};
use crate::testing::{filled_rect, harness, painted_text, press_until};
use crate::tokens;

const WHY: &str = "This name is already taken on this computer, so it needs another one.";

/// Three rows, taller than the buttons.
const LONGER: &str = "This name is already taken on this computer, so it needs another one that no other user or group has.";

struct Asked {
    lines: u16,
    why: Option<&'static str>,
    cancel: &'static str,
}

/// The form in a window of 500 by 400.
fn form(asked: Asked) -> Harness<'static, Asked> {
    let mut harness = harness(500.0, 400.0).build_ui_state(
        |ui, asked: &mut Asked| {
            Modal::new(Id::unique("form"), "Add User")
                .title_bar("Close")
                .show_answered(
                    ui.ctx(),
                    |ui| {
                        for line in 0..asked.lines {
                            ui.label(format!("Line {line}"));
                        }
                    },
                    |ui| {
                        confirm_buttons_why(ui, asked.cancel, "Add", ButtonKind::Primary, asked.why)
                    },
                );
        },
        asked,
    );

    harness.run();
    harness
}

/// The form without a reason.
fn ready(lines: u16) -> Harness<'static, Asked> {
    form(Asked {
        lines,
        why: None,
        cancel: "Cancel",
    })
}

fn zoomed(lines: u16, zoom: f32) -> Harness<'static, Asked> {
    let mut harness = ready(lines);

    harness.ctx.all_styles_mut(|style| {
        for font in style.text_styles.values_mut() {
            font.size *= zoom;
        }
    });

    harness.run();
    harness
}

fn dialog(harness: &Harness<'_, Asked>) -> Rect {
    let fill = tokens::current(&harness.ctx).raised;
    filled_rect(harness, fill).expect("the dialog paints its frame")
}

/// How far the answers end above the dialog's edge.
fn foot(harness: &Harness<'_, Asked>) -> f32 {
    let answer = harness.get_by_role_and_label(Role::Button, "Add").rect();
    dialog(harness).bottom() - answer.bottom()
}

#[test]
fn a_long_body_leaves_the_answers_the_foot_they_have_under_a_short_one() {
    for zoom in [1.0, 1.5, 2.0] {
        let short = foot(&zoomed(1, zoom));
        let mut long = zoomed(200, zoom);
        let window = long.ctx.content_rect();
        assert!((foot(&long) - short).abs() < 0.5, "font times {zoom}");
        assert!(long.query_by_label("Line 199").is_some());

        long.state_mut().why = Some(WHY);
        long.run();
        let rows = painted_text(&long, WHY).map(|text| text.galley.rows.len());
        assert!(rows > Some(1), "the reason wraps: {rows:?}");
        let why = long.get_by_label(WHY).rect();
        assert!(window.contains_rect(why), "font times {zoom}: {why:?}");
    }
}

/// The room is only known once the reason was laid out.
#[test]
fn a_long_form_that_opens_with_a_wrapped_reason_sits_in_the_middle() {
    let opened = form(Asked {
        lines: 200,
        why: Some(WHY),
        cancel: "Cancel",
    });

    assert!(off_centre(&opened) < 1.0);
}

/// 11 lines leave room for the reason, 12 do not.
#[test]
fn the_dialog_stays_in_the_middle_as_the_reason_comes_and_goes() {
    for lines in [1, 11, 12, 13, 200] {
        let mut harness = ready(lines);

        for why in [Some(LONGER), None] {
            harness.state_mut().why = why;
            harness.step();
            let off = off_centre(&harness);
            assert!(off < 1.0, "{lines} lines, {why:?}: {off} px off");
        }
    }
}

fn off_centre(harness: &Harness<'_, Asked>) -> f32 {
    (dialog(harness).center() - harness.ctx.content_rect().center()).length()
}

/// Beside `Add` it is wider than the dialog.
#[test]
fn answers_wider_than_the_dialog_wrap_in_place() {
    const WIDER: &str = "Keep Everything on This Computer the Way It Is Right Now";

    let mut harness = ready(1);
    let width = dialog(&harness).width();

    harness.state_mut().cancel = WIDER;
    harness.step();
    let wrapped = dialog(&harness);
    assert!((wrapped.width() - width).abs() < 0.5, "{wrapped:?}");
    assert!(off_centre(&harness) < 1.0);

    let [add, cancel] = ["Add", WIDER].map(|name| {
        let answer = harness.get_by_role_and_label(Role::Button, name);
        answer.rect()
    });

    assert!(cancel.top() >= add.bottom(), "{add:?}, {cancel:?}");
    assert!(wrapped.contains_rect(add) && wrapped.contains_rect(cancel));

    harness.run();
    assert_eq!(dialog(&harness), wrapped);

    assert!(press_until(&mut harness, Key::Tab, Role::Button, "Add"));
    harness.key_press(Key::Tab);
    harness.run();
    assert!(
        harness
            .get_by_role_and_label(Role::Button, WIDER)
            .is_focused()
    );
}
