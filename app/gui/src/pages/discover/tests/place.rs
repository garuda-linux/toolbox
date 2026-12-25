//! Where the list and the details are scrolled to when what they show
//! changes.

use egui::accesskit::Role;
use egui::{Key, vec2};
use egui_kittest::kittest::Queryable as _;
use toolbox_catalog::SectionId;
use toolbox_gui_kit::testing::{click_at, wheel_at};
use toolbox_plan::EntryId;

use super::super::Reveal;
use super::details::Harnessed;
use super::sticky::{listed, scrolled};

/// Whether the list stands at its top, where its first heading shows.
fn at_top(harness: &Harnessed) -> bool {
    let start = listed()
        .get_by_role_and_label(Role::Heading, "Internet")
        .rect()
        .top();

    harness
        .query_all_by_role_and_label(Role::Heading, "Internet")
        .all(|heading| (heading.rect().top() - start).abs() < 0.5)
}

fn pick_internet(harness: &mut Harnessed) {
    harness.state_mut().page.category = Some(SectionId::new("internet").unwrap());
}

#[test]
fn another_category_or_search_starts_at_the_top_of_the_list() {
    let mut harness = scrolled();
    assert!(!at_top(&harness));
    pick_internet(&mut harness);
    harness.run();
    assert!(at_top(&harness), "another category");

    let mut searched = scrolled();
    "a".clone_into(&mut searched.state_mut().page.search);
    searched.run();
    assert!(at_top(&searched), "another search");
}

#[test]
fn an_app_to_reveal_shows_in_a_new_category() {
    let mut harness = scrolled();
    pick_internet(&mut harness);
    harness.state_mut().page.revealing = Some(Reveal::App(EntryId::new("arti").unwrap()));
    harness.run();

    let window = harness.ctx.content_rect();
    let row = harness
        .query_all_by_role(Role::ListItem)
        .find(egui_kittest::Node::is_focused)
        .expect("the revealed app has the focus")
        .rect();

    assert!(window.contains_rect(row), "{row:?}");
    assert!(!at_top(&harness));
}

/// Where the rows in the window start. The Tab stop is drawn above it too,
/// and moves with the focus.
fn tops(harness: &Harnessed) -> Vec<f32> {
    harness
        .query_all_by_role(Role::ListItem)
        .map(|row| row.rect().top())
        .filter(|top| *top > 0.0)
        .collect()
}

#[test]
fn a_narrow_list_keeps_its_place_while_the_details_replace_it() {
    let mut harness = listed();
    harness.set_size(vec2(480.0, 480.0));
    harness.run();
    wheel_at(&mut harness, egui::pos2(240.0, 300.0), -300.0);

    let before = tops(&harness);
    let row = harness
        .query_all_by_role(Role::ListItem)
        .map(|row| row.rect())
        // A row under the heading that sticks to the top moves clear of it
        // when it gets the focus back.
        .find(|row| row.top() > 245.0 && row.bottom() < 440.0)
        .expect("a row in the middle of the page");

    click_at(&mut harness, row.left_center() + vec2(60.0, 0.0));
    assert!(harness.state().page.open.is_some());
    harness.key_press(Key::Escape);
    harness.run();

    assert_eq!(tops(&harness), before);
}
