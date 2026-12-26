//! The list beside the details, the details alone on a narrow page, and the
//! keys that move the selection.

use std::sync::Arc;

use egui::accesskit::Role;
use egui::{Key, vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable as _;
use toolbox_core::features::packages::list::{Catalog, Filter};
use toolbox_gui_kit::testing::{focused, tab_into, wheel_at};
use toolbox_gui_kit::widgets::keyboard_focus;
use toolbox_state::packages::{InstallReason, Origin, PackageIndex};
use toolbox_state::parts::UnreadRepositories;

use super::super::{PackagesPage, Side};
use super::{entry, fixture, fixture_with, gimp_details, installed_page, name, open_row};
use crate::testing::PageState;

/// The list of the installed packages, with gimp's details offered on its row.
pub(super) fn list_with_gimp() -> Harness<'static, PageState<PackagesPage>> {
    let mut harness = fixture(Some(gimp_details())).harness(installed_page());
    harness.run();
    harness
}

#[test]
fn a_wide_page_keeps_the_list_beside_the_details_of_the_open_row() {
    let mut harness = list_with_gimp();
    open_row(&mut harness, "gimp");

    let list = harness
        .get_by_role_and_label(Role::ListItem, "leftover")
        .rect();

    let title = harness.get_by_role_and_label(Role::Heading, "gimp").rect();
    assert!(list.right() < title.left(), "{list:?} {title:?}");
    assert!(harness.query_by_label("Back to Packages").is_none());
}

#[test]
fn a_narrow_page_shows_the_details_alone_and_escape_returns_to_the_list() {
    let mut harness = list_with_gimp();
    open_row(&mut harness, "gimp");

    harness.set_size(vec2(480.0, 480.0));
    harness.run();
    assert!(
        harness
            .query_by_role_and_label(Role::ListItem, "leftover")
            .is_none()
    );
    assert!(harness.query_by_label("Back to Packages").is_some());

    harness.key_press(Key::Escape);
    harness.run();
    harness.run();
    assert_eq!(harness.state().page.open, None);
    assert!(
        harness
            .query_by_role_and_label(Role::ListItem, "leftover")
            .is_some()
    );
}

/// The details replace the row that had the focus, so the keyboard goes on
/// from the way back to it.
#[test]
fn enter_in_a_narrow_page_moves_the_focus_to_back_once() {
    let mut harness = list_with_gimp();
    harness.set_size(vec2(480.0, 480.0));
    harness.run();
    assert!(tab_into(&mut harness, Role::ListItem));
    let row = focused(&harness);
    harness.key_press(Key::Enter);
    harness.run();
    assert!(harness.get_by_label("Back to Packages").is_focused());
    assert!(
        keyboard_focus(&harness.ctx).is_some(),
        "nothing marks the focus"
    );

    harness.key_press(Key::Enter);
    harness.run();
    assert_eq!(
        focused(&harness),
        row,
        "the way back leads to the row it came from"
    );
    assert!(
        keyboard_focus(&harness.ctx).is_some(),
        "nothing marks the row"
    );

    harness.key_press(Key::Enter);
    harness.run();
    harness.key_press(Key::Tab);
    harness.run();
    assert!(!harness.get_by_label("Back to Packages").is_focused());
}

#[test]
fn the_arrow_keys_move_the_selection_and_the_details_follow() {
    let mut harness = list_with_gimp();
    open_row(&mut harness, "gimp");

    harness.key_press(Key::ArrowDown);
    harness.run();

    // The list has gegl, gimp, leftover and paru, so Down from gimp
    // lands on leftover, whose details replace gimp's.
    assert_eq!(
        harness.state().page.open,
        Some((name("leftover"), Side::Repositories))
    );
    assert!(
        harness
            .query_by_role_and_label(Role::Heading, "leftover")
            .is_some()
    );
    assert!(
        harness
            .query_by_role_and_label(Role::Heading, "gimp")
            .is_none()
    );
    assert_eq!(
        harness.state().page.selection(Side::Repositories),
        Some("leftover")
    );
    assert!(
        harness
            .get_by_role_and_label(Role::ListItem, "leftover")
            .is_focused()
    );
}

/// The list of 40 installed packages, scrolled away from its top.
fn scrolled() -> Harness<'static, PageState<PackagesPage>> {
    let names: Vec<String> = (10_u8..50).map(|number| format!("lib{number}")).collect();
    let entries = names
        .iter()
        .map(|name| {
            let origin = Origin::Repository("extra".to_owned());
            entry(name, Some(InstallReason::Explicit), origin)
        })
        .collect();

    let catalog = Catalog::new(PackageIndex {
        unread: UnreadRepositories::default(),
        entries,
        local: Vec::new(),
    });

    let mut harness = fixture_with(Arc::new(catalog), None).harness(installed_page());
    harness.run();
    assert!(first_top(&harness).is_some());
    let list = harness.ctx.content_rect().center();
    wheel_at(&mut harness, list, -600.0);
    harness
}

/// Where the first package's row starts, if the list draws it.
fn first_top(harness: &Harness<'static, PageState<PackagesPage>>) -> Option<f32> {
    let window = harness.ctx.content_rect();
    harness
        .query_by_role_and_label(Role::ListItem, "lib10")
        .map(|row| row.rect())
        .filter(|row| window.contains_rect(*row))
        .map(|row| row.top())
}

#[test]
fn another_chip_starts_at_the_top_of_the_list() {
    let mut harness = scrolled();
    assert_eq!(first_top(&harness), None);

    harness.state_mut().page.filter = Filter::All;
    harness.run();
    assert!(first_top(&harness).is_some());
}
