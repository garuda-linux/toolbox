//! The merge dialog in the narrow windows of a tiling desktop.

use egui::accesskit::Role;
use egui::vec2;
use egui_kittest::kittest::Queryable as _;

use super::Shown;
use super::merges::{click, opened, pair};
use super::merges_many::three;

const HEIGHT: f32 = 700.0;
/// The window's margin beside a dialog and the dialog's own padding.
const EDGE: f32 = 32.0;

pub(super) fn in_german(mut harness: Shown, width: f32) -> Shown {
    crate::i18n::set_language(&harness.ctx, &"de-DE".parse().unwrap());
    harness.set_size(vec2(width, HEIGHT));
    harness.run();
    harness
}

pub(super) fn assert_inside(harness: &Shown, button: &str) {
    let window = harness.ctx.content_rect();
    let button = harness.get_by_role_and_label(Role::Button, button).rect();
    assert!(
        window.shrink(EDGE - 1.0).contains_rect(button),
        "{button:?} in a window of {window:?}"
    );
}

#[test]
fn a_narrow_window_lists_the_files_in_a_dropdown() {
    let mut harness = three();
    assert!(harness.query_by_role(Role::ComboBox).is_none());

    harness.set_size(vec2(480.0, HEIGHT));
    harness.run();
    assert!(harness.query_by_role(Role::Tab).is_none());

    click(&mut harness, Role::ComboBox, "Files");
    click(&mut harness, Role::ListBoxOption, "/etc/locale.gen");

    assert!(harness.query_by_label("Saved File").is_some());
}

/// The window decides between the list and the dropdown, not the smaller
/// dialog of a copy without a comparison.
#[test]
fn a_copy_without_a_comparison_keeps_the_list() {
    let harness = opened(vec![pair(None)]);

    assert!(harness.query_by_role(Role::Tab).is_some());
    assert!(harness.query_by_role(Role::ComboBox).is_none());
}

#[test]
fn the_answers_stay_inside_a_narrow_dialog() {
    let mut harness = in_german(three(), 640.0);
    assert_inside(&harness, "Zusammenführung vormerken");
    assert_inside(&harness, "Abbrechen");

    harness.set_size(vec2(480.0, HEIGHT));
    harness.run();
    assert_inside(&harness, "Zusammenführung vormerken");
    assert_inside(&harness, "Abbrechen");
    harness.snapshot("home/merges_narrow_dark");
}
