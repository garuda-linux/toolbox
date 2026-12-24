//! The unfolded names of what requires a package, in a box of their own.

use std::sync::Arc;

use egui::Key;
use egui::accesskit::Role;
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable as _;
use toolbox_core::features::packages::list::Catalog;
use toolbox_gui_kit::testing::{focused, press_until};
use toolbox_state::packages::{InstallReason, Origin, PackageIndex};
use toolbox_state::parts::UnreadRepositories;

use super::super::super::tests::{entry, fixture_with, name};
use super::super::super::{PackagesPage, Side};
use super::{gimp_page, gimp_with};
use crate::testing::PageState;

const COUNT: usize = 300;

/// gimp's details with `COUNT` packages that require it, all shown.
fn unfolded() -> Harness<'static, PageState<PackagesPage>> {
    let users: Vec<String> = (0..COUNT).map(|place| format!("user{place:03}")).collect();
    let details = gimp_with(|info| {
        info.required_by = users.iter().map(|user| toolbox_text::plain(user)).collect();
    });

    let extra = || Origin::Repository("extra".to_owned());
    let entries = core::iter::once("gimp")
        .chain(users.iter().map(String::as_str))
        .map(|package| entry(package, Some(InstallReason::Explicit), extra()))
        .collect();

    let catalog = Catalog::new(PackageIndex {
        unread: UnreadRepositories::default(),
        entries,
        local: Vec::new(),
    });

    let mut harness = fixture_with(Arc::new(catalog), Some(details)).harness(gimp_page());
    harness.run();
    let more = harness.get_by_role_and_label(Role::Button, "Show 288 more");
    more.scroll_to_me();
    harness.run();
    harness
        .get_by_role_and_label(Role::Button, "Show 288 more")
        .click();
    harness.run();
    harness
}

fn drawn(harness: &Harness<'_, PageState<PackagesPage>>) -> usize {
    harness
        .query_all_by_role(Role::Button)
        .filter(|node| toolbox_gui_kit::testing::spoken_words(node).starts_with("user"))
        .count()
}

#[test]
fn only_the_names_in_sight_are_laid_out() {
    let harness = unfolded();

    let drawn = drawn(&harness);
    assert!((5..40).contains(&drawn), "{drawn} names are laid out");
}

#[test]
fn the_names_take_one_tab_stop_and_the_keys_reach_each_of_them() {
    let mut harness = unfolded();
    harness
        .get_by_role_and_label(Role::Button, "user000")
        .focus();
    harness.run();

    harness.key_press(Key::Tab);
    harness.run();
    let next = focused(&harness).unwrap_or_default();
    assert!(!next.starts_with("user"), "Tab went on to {next}");

    harness
        .get_by_role_and_label(Role::Button, "user000")
        .focus();
    harness.run();
    assert!(press_until(
        &mut harness,
        Key::ArrowDown,
        Role::Button,
        "user002"
    ));

    harness.key_press(Key::End);
    harness.run();
    assert_eq!(focused(&harness).as_deref(), Some("user299"));

    harness.key_press(Key::Enter);
    harness.run();
    assert_eq!(
        harness.state().page.open,
        Some((name("user299"), Side::Repositories))
    );
}
