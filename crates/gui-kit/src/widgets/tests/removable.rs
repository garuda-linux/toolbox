use egui::accesskit::Role;
use egui_kittest::kittest::Queryable as _;

use super::super::{locked_tag, removable_tag};
use crate::testing::{fill_under, harness};

fn shown() -> egui_kittest::Harness<'static, bool> {
    let mut harness = harness(400.0, 100.0).build_ui_state(
        |ui, removed: &mut bool| {
            if removable_tag(ui, "quiet", "Remove quiet").clicked() {
                *removed = true;
            }
        },
        false,
    );

    harness.run();
    harness
}

#[test]
fn the_remove_cross_sits_inside_its_tag_with_a_finger_sized_target() {
    let harness = shown();
    let tag = harness.get_by_role_and_label(Role::Label, "quiet").rect();
    let cross = harness
        .get_by_role_and_label(Role::Button, "Remove quiet")
        .rect();

    assert!(cross.width() >= 24.0 && cross.height() >= 24.0, "{cross:?}");
    assert_eq!(
        fill_under(&harness, egui::pos2(cross.left() + 4.0, cross.center().y)),
        fill_under(&harness, tag.center()),
        "the cross sits outside the tag's fill"
    );
}

#[test]
fn a_hovered_cross_shows_a_disc_off_the_tag_fill() {
    let mut harness = shown();
    let tag = harness.get_by_role_and_label(Role::Label, "quiet").rect();
    let cross = harness
        .get_by_role_and_label(Role::Button, "Remove quiet")
        .rect();

    harness
        .get_by_role_and_label(Role::Button, "Remove quiet")
        .hover();
    harness.run();

    let fill = fill_under(&harness, tag.center());
    let under_cross = fill_under(&harness, cross.center());
    assert_ne!(under_cross, fill, "the hovered cross has its own fill");
}

#[test]
fn the_cross_removes_the_tag() {
    let mut harness = shown();
    harness
        .get_by_role_and_label(Role::Button, "Remove quiet")
        .click();
    harness.run();

    assert!(*harness.state());
}

#[test]
fn a_parameter_longer_than_its_line_is_cut_there() {
    const WIDTH: f32 = 400.0;
    let long = "cryptdevice=UUID=".repeat(12);
    let named = long.clone();
    let mut harness = harness(WIDTH, 200.0).build_ui(move |ui| {
        ui.horizontal_wrapped(|ui| {
            locked_tag(ui, &long);
            removable_tag(ui, &long, "Remove it");
        });
    });

    harness.run();

    for tag in harness.get_all_by_role_and_label(Role::Label, &named) {
        assert!(tag.rect().right() <= WIDTH, "{:?}", tag.rect());
    }

    let cross = harness.get_by_role_and_label(Role::Button, "Remove it");
    assert!(cross.rect().right() <= WIDTH, "{:?}", cross.rect());
}
