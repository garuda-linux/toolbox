//! The group heading that stays at the list's top edge while its apps
//! scroll under it.

use std::path::Path;

use egui::accesskit::Role;
use egui::{Key, Modifiers, Rect};
use egui_kittest::kittest::{By, Queryable as _};
use toolbox_gui_kit::testing::{click_at, tab_into, wheel_at};

use super::super::DiscoverPage;
use super::details::{Harnessed, open_id};
use super::offering;
use crate::catalogs::Catalogs;

/// Enough apps of one category to scroll its list.
const INTERNET: [&str; 14] = [
    "6tunnel",
    "aerc",
    "akregator",
    "alligator",
    "alot",
    "amfora",
    "amule",
    "angelfish",
    "ipscan",
    "anydesk-bin",
    "apache",
    "aria2",
    "arpwatch",
    "arti",
];

pub(super) fn listed() -> Harnessed {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data/catalog");
    let mut harness = offering(Catalogs::load(&dir), &INTERNET).harness(DiscoverPage::default());
    harness.run();
    harness
}

pub(super) fn scrolled() -> Harnessed {
    let mut harness = listed();
    let list = harness.ctx.content_rect().center();
    wheel_at(&mut harness, list, -300.0);
    harness
}

/// The heading at the top edge. The list's own one has scrolled out above.
fn stuck(harness: &Harnessed) -> Rect {
    let headings: Vec<Rect> = harness
        .query_all_by_role_and_label(Role::Heading, "Internet")
        .map(|heading| heading.rect())
        .collect();

    assert_eq!(headings.len(), 2, "{headings:?}");
    headings
        .into_iter()
        .max_by(|one, other| one.top().total_cmp(&other.top()))
        .unwrap()
}

#[test]
fn a_click_on_the_stuck_heading_opens_no_app_under_it() {
    let mut harness = scrolled();
    let at = stuck(&harness).center();
    let covered = harness
        .query_all_by_role(Role::ListItem)
        .any(|row| row.rect().contains(at));

    assert!(covered, "a row lies under the heading");

    click_at(&mut harness, at);
    assert_eq!(open_id(&harness), None);
}

#[test]
fn a_click_on_the_stuck_heading_presses_no_install_button_under_it() {
    let mut harness = scrolled();
    let line = stuck(&harness).center().y;
    let button = harness
        .query_all(By::new().role(Role::Button).label_contains("Install "))
        .map(|button| button.rect().center())
        .find(|at| at.y > line)
        .expect("an Install button below the heading");

    wheel_at(&mut harness, button, line - button.y);
    click_at(&mut harness, egui::pos2(button.x, line));
    assert_eq!(open_id(&harness), None);
    assert_eq!(harness.state().fixture.sent(), []);
}

#[test]
fn the_stuck_heading_stands_where_the_lists_own_one_does() {
    let resting = listed()
        .get_by_role_and_label(Role::Heading, "Internet")
        .rect();

    let stuck = stuck(&scrolled());

    assert!(
        (stuck.left() - resting.left()).abs() < 0.5,
        "stuck at {stuck:?}, resting at {resting:?}"
    );
}

/// The list with the focus on its last app.
fn at_the_last_app() -> Harnessed {
    let mut harness = listed();
    assert!(tab_into(&mut harness, Role::ListItem));
    harness.key_press(Key::End);
    harness.run();
    harness
}

/// Whether the heading at the top edge covers the top of what has the focus.
fn focus_covered(harness: &Harnessed) -> bool {
    let focus = harness
        .query_all(By::new())
        .find(egui_kittest::Node::is_focused)
        .expect("a widget has the focus")
        .rect();

    harness
        .query_all_by_role_and_label(Role::Heading, "Internet")
        .any(|heading| {
            heading.rect().bottom() > focus.top() && focus.bottom() > heading.rect().top()
        })
}

#[test]
fn an_app_reached_with_up_stands_below_the_stuck_heading() {
    let mut harness = at_the_last_app();
    for _ in 1..INTERNET.len() {
        harness.key_press(Key::ArrowUp);
        harness.run();

        assert!(!focus_covered(&harness));
    }
}

#[test]
fn a_button_reached_with_shift_tab_stands_below_the_stuck_heading() {
    let mut harness = at_the_last_app();

    // Each row has its menu and its Install button.
    for _ in 0..2 * INTERNET.len() {
        harness.key_press_modifiers(Modifiers::SHIFT, Key::Tab);
        harness.run();

        assert!(!focus_covered(&harness));
    }
}
