use egui::accesskit::{Role, Toggled};
use egui_kittest::kittest::{NodeT as _, Queryable as _};

use super::super::{CheckRowTexts, check_row, check_row_with_line, keyboard_focus};
use crate::testing::{click_at, focused, harness, lines_in};
use crate::{UiExt as _, tokens};

#[test]
fn a_check_row_is_a_check_box_that_reports_the_click() {
    let mut harness = harness(300.0, 120.0).build_ui_state(
        |ui, on: &mut bool| {
            if check_row(ui, *on, "Kitty").clicked() {
                *on ^= true;
            }
        },
        false,
    );

    harness.run();
    let row = harness.get_by_role_and_label(Role::CheckBox, "Kitty");
    assert_eq!(row.accesskit_node().toggled(), Some(Toggled::False));

    row.click();
    harness.run();

    assert!(*harness.state());
    assert_eq!(
        harness
            .get_by_role_and_label(Role::CheckBox, "Kitty")
            .accesskit_node()
            .toggled(),
        Some(Toggled::True)
    );
}

#[test]
fn tab_goes_on_from_the_check_row_the_pointer_ticked() {
    let mut harness = harness(300.0, 200.0).build_ui_state(
        |ui, on: &mut bool| {
            _ = ui.button("Close");
            if check_row(ui, *on, "Kitty").clicked() {
                *on ^= true;
            }

            _ = ui.button("Remove");
        },
        false,
    );

    harness.run();
    let row = harness
        .get_by_role_and_label(Role::CheckBox, "Kitty")
        .rect();

    click_at(&mut harness, row.center());
    assert!(*harness.state());
    assert!(keyboard_focus(&harness.ctx).is_none(), "a click shows none");

    harness.key_press(egui::Key::Tab);
    harness.run();

    assert_eq!(focused(&harness).as_deref(), Some("Remove"));
}

#[test]
fn a_disabled_check_row_ignores_clicks() {
    let mut harness = harness(300.0, 120.0).build_ui_state(
        |ui, on: &mut bool| {
            if ui
                .enabled_ui(false, |ui| check_row(ui, *on, "Kitty"))
                .inner
                .clicked()
            {
                *on ^= true;
            }
        },
        false,
    );

    harness.run();
    harness
        .get_by_role_and_label(Role::CheckBox, "Kitty")
        .click();
    harness.run();

    assert!(!*harness.state());
}

#[test]
fn the_box_starts_where_the_text_fields_above_it_start() {
    let mut harness = harness(300.0, 120.0).build_ui_state(
        |ui, left: &mut f32| {
            *left = ui.max_rect().left();
            _ = check_row(ui, true, "Administrator");
        },
        0.0,
    );

    harness.run();
    let accent = tokens::current(&harness.ctx).accent;
    let square = crate::testing::filled_rect(&harness, accent).expect("a checked box");

    let left = *harness.state();

    // Darkly's slot starts at the column and its box sits 1 px in.
    assert!(
        (square.left() - 1.0 - left).abs() < 0.5,
        "the box starts at {} but the column at {left}",
        square.left()
    );
}

#[test]
fn a_row_with_a_line_shows_it_under_the_label_and_tells_the_whole_list() {
    let full = "~/.config/kitty/kitty.conf\n~/.config/kitty/theme.conf";
    let mut harness = harness(300.0, 120.0).build_ui(move |ui| {
        _ = check_row_with_line(
            ui,
            false,
            CheckRowTexts {
                label: "Kitty",
                line: "Replaces ~/.config/kitty/kitty.conf, ~/.config/kitty/theme.conf",
                full,
            },
        );
    });

    harness.run();

    let row = harness.get_by_role_and_label(Role::CheckBox, "Kitty");
    assert!(row.rect().height() > 40.0, "no room for the line");
    assert_eq!(row.accesskit_node().description().as_deref(), Some(full));
}

#[test]
fn outside_a_card_the_fill_and_the_target_are_one_rect() {
    let mut harness = harness(300.0, 120.0).build_ui(|ui| {
        ui.add_space(4.0);
        ui.horizontal(|ui| {
            ui.add_space(20.0);
            ui.vertical(|ui| _ = check_row(ui, false, "Kitty"));
        });
    });

    harness.run();
    harness
        .get_by_role_and_label(Role::CheckBox, "Kitty")
        .hover();
    harness.run();

    let target = harness
        .get_by_role_and_label(Role::CheckBox, "Kitty")
        .rect();

    let hover = tokens::current(&harness.ctx).item_hover;
    let fill = crate::testing::filled_rect(&harness, hover).expect("the row is lit");

    assert!(
        (fill.left() - target.left()).abs() < 0.5 && (fill.right() - target.right()).abs() < 0.5,
        "the fill {fill:?}, the target {target:?}"
    );
}

/// The line of an unselected list row, as the fill of the box alone hardly
/// changes with the focus.
#[test]
fn a_check_row_the_keyboard_reached_shows_a_line_under_it() {
    let mut harness = harness(300.0, 120.0).build_ui(|ui| {
        _ = check_row(ui, true, "Kitty");
        _ = check_row(ui, false, "Foot");
    });

    harness.run();
    let line = tokens::current(&harness.ctx).accent_tint;
    for label in ["Kitty", "Foot"] {
        harness.key_press(egui::Key::Tab);
        harness.run();

        let row = harness.get_by_role_and_label(Role::CheckBox, label);
        assert!(row.is_focused());
        assert!(
            lines_in(&harness, line).iter().any(|[start, end]| {
                (start.y - row.rect().bottom()).abs() < 1.0
                    && (end.x - start.x).abs() > row.rect().width() - 1.0
            }),
            "{label} shows no line"
        );
    }
}
