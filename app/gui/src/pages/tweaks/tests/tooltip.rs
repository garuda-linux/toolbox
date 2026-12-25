use egui::accesskit::Role;
use egui::vec2;
use egui_kittest::kittest::Queryable as _;

use super::super::TweaksPage;
use super::shipped;

const WIFI: &str = "The program that connects to Wi-Fi. iwd often connects faster than wpa_supplicant and switches better between access points.";

/// How often the page says the Wi-Fi description while the pointer rests
/// on it: once in the row and once in each tooltip.
fn shown_under_the_pointer(width: f32) -> usize {
    let mut harness = shipped().harness(TweaksPage::default());
    harness.set_size(vec2(width, 900.0));
    harness.run();
    harness.get_by_role_and_label(Role::Label, WIFI).hover();
    harness.run_steps(60);

    harness
        .query_all_by_role_and_label(Role::Label, WIFI)
        .count()
}

#[test]
fn a_cut_description_shows_whole_in_one_tooltip() {
    assert_eq!(shown_under_the_pointer(400.0), 2);
}

#[test]
fn a_description_that_fits_has_no_tooltip() {
    assert_eq!(shown_under_the_pointer(1000.0), 1);
}
