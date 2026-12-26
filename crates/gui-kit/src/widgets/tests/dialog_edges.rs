//! A dialog keeps one margin on every side, its Close button included, and
//! the footer's hint sits level with the buttons.

use egui::accesskit::Role;
use egui::{Id, Rect};
use egui_kittest::kittest::Queryable as _;

use super::super::{ButtonKind, DialogWidth, Modal, confirm_buttons_why};
use crate::testing::{filled_rect, harness};
use crate::tokens;

const HINT: &str = "Enter a user name.";

fn form() -> egui_kittest::Harness<'static> {
    let mut harness = harness(1000.0, 600.0).build_ui(|ui| {
        Modal::new(Id::unique("form"), "Add a user")
            .title_bar("Close")
            .width(DialogWidth::Medium)
            .show(ui.ctx(), |ui| {
                ui.label("User name");
                confirm_buttons_why(
                    ui,
                    "Cancel",
                    "Add user now",
                    ButtonKind::Primary,
                    Some(HINT),
                )
            });
    });

    harness.run();
    harness
}

#[test]
fn a_dialog_has_the_same_margin_on_every_side() {
    let harness = form();
    let fill = tokens::current(&harness.ctx).raised;
    let dialog = filled_rect(&harness, fill).expect("the dialog paints its frame");
    let close = harness.get_by_role_and_label(Role::Button, "Close").rect();
    let add = harness
        .get_by_role_and_label(Role::Button, "Add user now")
        .rect();

    let cancel = harness.get_by_role_and_label(Role::Button, "Cancel").rect();
    let label = harness.get_by_label("User name").rect();

    let left = label.left() - dialog.left();
    let sides = [
        ("top", close.top() - dialog.top()),
        ("right of Close", dialog.right() - close.right()),
        ("right of Cancel", dialog.right() - cancel.right()),
        ("bottom", dialog.bottom() - add.bottom()),
    ];

    for (side, margin) in sides {
        assert!(
            (margin - left).abs() < 1.0,
            "{side}: {margin} against {left} at the left"
        );
    }
}

/// Where the title, Close and the text under them went in a window
/// `width` wide.
fn titled(title: &'static str, width: f32) -> [Rect; 3] {
    let mut harness = harness(width, 600.0).build_ui(move |ui| {
        Modal::new(Id::unique("titled"), title)
            .title_bar("Close")
            .show(ui.ctx(), |ui| ui.label("Detail"));
    });

    harness.run();

    [
        harness.get_by_role_and_label(Role::Heading, title).rect(),
        harness.get_by_role_and_label(Role::Button, "Close").rect(),
        harness.get_by_label("Detail").rect(),
    ]
}

#[test]
fn a_long_title_wraps_before_close() {
    let [short, beside, _] = titled("Beenden?", 1000.0);

    for width in [1000.0, 640.0, 360.0] {
        let [title, close, detail] = titled(
            "Beenden, obwohl gerade Änderungen übernommen werden?",
            width,
        );

        assert!(
            title.right() <= close.left(),
            "{title:?} runs under {close:?}"
        );
        assert!(
            title.height() > short.height() * 1.5,
            "{title:?} is one line"
        );
        assert!(title.bottom() < detail.top(), "{title:?} covers {detail:?}");
        assert!(
            (close.top() - title.top() - (beside.top() - short.top())).abs() < 1.0,
            "{close:?} left the first line of {title:?}"
        );
    }
}

#[test]
fn the_hint_sits_level_with_the_buttons() {
    let harness = form();
    let hint = harness.get_by_label(HINT).rect();
    let add = harness
        .get_by_role_and_label(Role::Button, "Add user now")
        .rect();

    assert!(
        (hint.center().y - add.center().y).abs() < 1.0,
        "the hint {hint:?} against the button {add:?}"
    );
}
