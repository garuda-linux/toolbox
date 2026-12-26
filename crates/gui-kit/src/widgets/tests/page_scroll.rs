use egui::accesskit::Role;
use egui::{Key, Modifiers, Ui};
use egui_kittest::kittest::Queryable as _;

use super::page_layout;
use crate::testing::{focused, harness};
use crate::widgets::{ButtonKind, Modal};

const HEADER: f32 = 40.0;

/// A long page whose layout salt is the state, so a test can switch it
/// as a new page or tab would.
fn long_page() -> egui_kittest::Harness<'static, u8> {
    let mut harness = harness(400.0, 300.0).build_ui_state(
        |root, place: &mut u8| {
            let salt = *place;
            page_layout(
                root,
                salt,
                &mut (),
                |(), ui: &mut Ui| {
                    ui.label("Title");
                    true
                },
                |(), ui: &mut Ui| {
                    for row in 0_u8..60 {
                        ui.label(format!("Row {row}"));
                    }
                },
            );
        },
        0,
    );

    harness.run();
    harness
}

fn scroll_down(harness: &mut egui_kittest::Harness<'static, u8>) {
    harness.event(egui::Event::PointerMoved(egui::pos2(200.0, 200.0)));
    harness.event(egui::Event::MouseWheel {
        unit: egui::MouseWheelUnit::Point,
        delta: egui::vec2(0.0, -600.0),
        modifiers: Modifiers::NONE,
        phase: egui::TouchPhase::Move,
        source: egui::MouseWheelSource::Unknown,
    });
    harness.run();
}

fn first_row_top<State>(harness: &egui_kittest::Harness<'static, State>) -> f32 {
    harness.get_by_label("Row 0").rect().top()
}

#[test]
fn another_page_or_tab_starts_at_the_top() {
    let mut harness = long_page();
    let top = first_row_top(&harness);
    scroll_down(&mut harness);
    assert!(
        first_row_top(&harness) < top - 100.0,
        "the wheel did not scroll"
    );

    *harness.state_mut() = 1;
    harness.run();
    assert!(
        (first_row_top(&harness) - top).abs() < 0.5,
        "the new place kept the scroll"
    );

    scroll_down(&mut harness);
    *harness.state_mut() = 0;
    harness.run();
    assert!(
        (first_row_top(&harness) - top).abs() < 0.5,
        "going back kept the scroll"
    );
}

#[test]
fn the_same_place_keeps_its_scroll() {
    let mut harness = long_page();
    scroll_down(&mut harness);
    let scrolled = first_row_top(&harness);

    harness.run();
    harness.run();
    assert!((first_row_top(&harness) - scrolled).abs() < 0.5);
}

#[test]
fn a_covered_bottom_leaves_room_to_scroll_every_row_above_the_cover() {
    const COVER: f32 = 150.0;
    let mut harness = harness(400.0, 300.0).build_ui(|root| {
        super::super::cover_page_bottom(root.ctx(), COVER);
        page_layout(
            root,
            "covered",
            &mut (),
            |(), ui: &mut Ui| {
                ui.label("Title");
                true
            },
            |(), ui: &mut Ui| {
                for row in 0_u8..30 {
                    ui.label(format!("Row {row}"));
                }
            },
        );
    });

    harness.run();

    for _ in 0_u8..4 {
        harness.event(egui::Event::PointerMoved(egui::pos2(200.0, 100.0)));
        harness.event(egui::Event::MouseWheel {
            unit: egui::MouseWheelUnit::Point,
            delta: egui::vec2(0.0, -2000.0),
            modifiers: Modifiers::NONE,
            phase: egui::TouchPhase::Move,
            source: egui::MouseWheelSource::Unknown,
        });
        harness.run_steps(12);
    }

    let last = harness.get_by_label("Row 29").rect();
    assert!(
        last.bottom() <= 300.0 - COVER,
        "the last row ends at {} under a cover from {}",
        last.bottom(),
        300.0 - COVER
    );
}
/// The toolbar's sort ends where a full-width control in the body ends,
/// whether the body scrolls, and so keeps the strip, or fits.
#[test]
fn the_toolbar_ends_where_the_body_does() {
    for extra in [0_u8, 60] {
        let mut harness = harness(400.0, 300.0).build_ui_state(
            |root, count: &mut u8| {
                let rows = *count;
                page_layout(
                    root,
                    0_u8,
                    &mut (),
                    |(), ui: &mut Ui| {
                        crate::widgets::page_header(
                            ui,
                            "Services",
                            "Units of the system.",
                            0.0,
                            |_| {},
                        );
                        crate::widgets::page_toolbar(
                            ui,
                            &mut (),
                            |(), ui| {
                                _ = crate::widgets::PillButton::new("Search", ButtonKind::Soft)
                                    .show(ui);
                            },
                            |(), ui| {
                                _ = crate::widgets::PillButton::new("Sort", ButtonKind::Soft)
                                    .show(ui);
                            },
                        );
                        true
                    },
                    |(), ui: &mut Ui| {
                        let width = ui.available_width();
                        _ = ui.add_sized([width, 30.0], egui::Button::new("Body edge"));
                        for row in 0..rows {
                            ui.label(format!("Row {row}"));
                        }
                    },
                );
            },
            extra,
        );

        harness.run();
        harness.run();
        let sort = harness.get_by_role_and_label(Role::Button, "Sort").rect();
        let body = harness
            .get_by_role_and_label(Role::Button, "Body edge")
            .rect();

        assert!(
            (sort.right() - body.right()).abs() < 0.5,
            "{extra} rows: the sort ends at {} and the body at {}",
            sort.right(),
            body.right()
        );
    }
}

/// Sixty buttons between a header and a button after the page.
fn button_page() -> egui_kittest::Harness<'static> {
    let mut harness = harness(400.0, 300.0).build_ui(|root| {
        page_layout(
            root,
            "buttons",
            &mut (),
            |(), ui: &mut Ui| {
                ui.set_height(HEADER);
                true
            },
            |(), ui: &mut Ui| {
                for row in 0_u8..60 {
                    _ = ui.button(format!("Button {row}"));
                }
            },
        );
    });

    harness.run();
    harness
}

fn assert_focus_in_sight(harness: &egui_kittest::Harness<'static>) {
    let name = focused(harness).expect("a control holds the focus");
    let rect = harness.get_by_role_and_label(Role::Button, &name).rect();
    assert!(
        rect.top() >= HEADER && rect.bottom() <= 300.0,
        "{name} is focused at {rect:?}"
    );
}

#[test]
fn tab_scrolls_the_control_it_reaches_into_view() {
    let mut harness = button_page();
    for _ in 0_u8..60 {
        harness.key_press(Key::Tab);
        harness.run();

        assert_focus_in_sight(&harness);
    }

    assert_eq!(focused(&harness).as_deref(), Some("Button 59"));
    for _ in 0_u8..59 {
        harness.key_press_modifiers(Modifiers::SHIFT, Key::Tab);
        harness.run();

        assert_focus_in_sight(&harness);
    }

    assert_eq!(focused(&harness).as_deref(), Some("Button 0"));
}

#[test]
fn the_wheel_moves_the_page_away_from_the_focused_control() {
    let mut harness = button_page();
    harness.key_press(Key::Tab);
    harness.run();
    let top = harness.get_by_label("Button 1").rect().top();

    crate::testing::wheel_at(&mut harness, egui::pos2(200.0, 200.0), -600.0);
    harness.run();

    assert!(harness.get_by_label("Button 1").rect().top() < top - 100.0);
}

fn press<State>(harness: &mut egui_kittest::Harness<'static, State>, key: Key) -> f32 {
    harness.key_press(key);
    harness.run_steps(60);
    first_row_top(harness)
}

#[test]
fn page_keys_scroll_a_page() {
    let mut harness = long_page();
    let top = first_row_top(&harness);

    let paged = press(&mut harness, Key::PageDown);
    assert!(paged < top - 150.0, "Page Down did not scroll");
    assert!(paged > top - 300.0, "Page Down skipped a line");
    assert!((press(&mut harness, Key::PageUp) - top).abs() < 1.0);

    let end = press(&mut harness, Key::End);
    let last = harness.get_by_label("Row 59").rect();
    assert!(last.bottom() <= 300.0, "End left the last row out of sight");
    assert!((press(&mut harness, Key::PageDown) - end).abs() < 1.0);
    assert!((press(&mut harness, Key::Home) - top).abs() < 1.0);
}

/// Rows between a button and a text field, under a window that lies over
/// the page as the Console does.
fn page_with_controls() -> egui_kittest::Harness<'static, String> {
    let mut harness = harness(400.0, 300.0).build_ui_state(
        |root, typed: &mut String| {
            page_layout(
                root,
                "page",
                typed,
                |_typed, _header: &mut Ui| false,
                |typed, ui: &mut Ui| {
                    let _button = ui.button("Press");
                    let name = ui.label("Name");
                    ui.text_edit_singleline(typed).labelled_by(name.id);
                    for row in 0_u8..60 {
                        ui.label(format!("Row {row}"));
                    }
                },
            );

            egui::Area::new(egui::Id::unique("sheet"))
                .order(egui::Order::Middle)
                .fixed_pos(egui::pos2(200.0, 200.0))
                .show(root.ctx(), |sheet| sheet.button("Above"));
        },
        String::new(),
    );

    harness.run();
    harness
}

#[test]
fn page_down_is_the_pages_unless_a_text_field_or_a_sheet_has_the_focus() {
    for (role, name, scrolls) in [
        (Role::Button, Some("Press"), true),
        (Role::TextInput, None, false),
        (Role::Button, Some("Above"), false),
    ] {
        let mut harness = page_with_controls();
        let top = first_row_top(&harness);

        match name {
            Some(name) => harness.get_by_role_and_label(role, name).focus(),
            None => harness.get_by_role(role).focus(),
        }

        harness.run();
        let moved = press(&mut harness, Key::PageDown) < top - 100.0;
        assert_eq!(moved, scrolls, "with the focus on {name:?}");
    }
}

#[test]
fn the_page_keys_leave_the_page_behind_a_dialog() {
    let mut harness = harness(400.0, 300.0).build_ui(|root| {
        page_layout(
            root,
            "behind",
            &mut (),
            |(), _header: &mut Ui| false,
            |(), ui: &mut Ui| {
                for row in 0_u8..60 {
                    ui.label(format!("Row {row}"));
                }
            },
        );

        Modal::new(egui::Id::unique("dialog"), "Dialog").show_answered(
            root.ctx(),
            |ui| _ = ui.label("Sure?"),
            |ui| _ = ui.button("Yes"),
        );
    });

    harness.run();
    let top = first_row_top(&harness);
    for focus in [true, false] {
        if !focus {
            harness.ctx.memory_mut(|memory| {
                let focused = memory.focused().expect("the dialog holds the focus");
                memory.surrender_focus(focused);
            });
        }

        for key in [Key::PageDown, Key::End] {
            let moved = top - press(&mut harness, key);

            assert!(
                moved.abs() < 0.5,
                "{key:?} moved the page by {moved}, with a focus: {focus}"
            );
        }
    }
}
