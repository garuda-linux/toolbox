//! A window too narrow for the list and the open page shows one of them.

use egui::accesskit::Role;
use egui::{Key, vec2};
use egui_kittest::kittest::Queryable as _;
use toolbox_gui_kit::testing::sideways_handles;

use super::{Page, heading_shows, page_on};

fn narrow(file: &str) -> Page {
    let mut harness = page_on(file);
    harness.set_size(vec2(420.0, 800.0));
    harness.run();
    harness
}

fn lists(harness: &Page, title: &str) -> bool {
    harness
        .query_all_by_role_and_label(Role::Link, title)
        .next()
        .is_some()
}

fn press(harness: &mut Page, name: &str) {
    harness.get_by_role_and_label(Role::Button, name).click();
    harness.run();
}

#[test]
fn a_narrow_window_gives_the_open_page_its_whole_width() {
    let harness = narrow("discover.md");

    assert!(!lists(&harness, "Troubleshooting"), "the list still shows");
    assert_eq!(sideways_handles(&harness), []);

    let title = harness
        .query_all_by_role(Role::Heading)
        .next()
        .expect("the page has a title")
        .rect();

    let open = harness
        .get_by_role_and_label(Role::Button, "Open App Catalog")
        .rect();

    assert!(title.left() < 40.0, "the title starts at {title:?}");
    assert!(open.right() <= 420.0, "the button ends at {open:?}");
}

#[test]
fn the_contents_button_shows_the_list_and_a_page_closes_it() {
    let mut harness = narrow("kernels.md");

    press(&mut harness, "Contents");
    assert!(lists(&harness, "Troubleshooting"));
    assert!(!heading_shows(&harness, "Kernels"));

    harness
        .get_by_role_and_label(Role::Link, "Languages")
        .click();
    harness.run();
    assert!(heading_shows(&harness, "Languages"));
    assert!(!lists(&harness, "Troubleshooting"));
}

#[test]
fn back_and_escape_return_from_the_list_to_the_open_page() {
    let mut harness = narrow("kernels.md");

    press(&mut harness, "Contents");
    press(&mut harness, "Back to the open page");
    assert!(heading_shows(&harness, "Kernels"));

    press(&mut harness, "Contents");
    harness.key_press(Key::Escape);
    harness.run();
    assert!(heading_shows(&harness, "Kernels"));
}

#[test]
fn a_search_replaces_the_list_with_its_hits() {
    let mut harness = narrow("kernels.md");

    press(&mut harness, "Contents");
    "dkms".clone_into(&mut harness.state_mut().page.search);
    harness.run();

    assert!(!lists(&harness, "Troubleshooting"));
    assert!(
        harness
            .query_all_by_label_contains("Kernels › ")
            .next()
            .is_some()
    );
}

#[test]
fn the_open_button_stands_clear_of_the_path() {
    for width in (330_u16..=700).step_by(10).map(f32::from) {
        let mut harness = page_on("discover.md");
        harness.set_size(vec2(width, 800.0));
        harness.run();

        let path = harness.get_by_label_contains(" › ").rect();
        let open = harness
            .get_by_role_and_label(Role::Button, "Open App Catalog")
            .rect();

        assert!(!path.intersects(open), "{width} px: {path:?} and {open:?}");
    }
}
