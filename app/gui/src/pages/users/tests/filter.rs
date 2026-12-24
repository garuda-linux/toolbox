//! The empty state while Regular Users Only hides what the search finds.

use egui::accesskit::Role;
use egui_kittest::kittest::Queryable as _;

use super::{page, unlocked};

#[test]
fn a_service_the_filter_hides_is_offered_by_its_search() {
    let mut harness = page(unlocked());
    harness.state_mut().page.shown.user_search = "http".to_owned();
    harness.run();

    assert!(
        harness
            .query_by_label("No account under Regular Users Only matches “http”")
            .is_some()
    );

    harness
        .get_by_role_and_label(Role::Button, "Show the Match")
        .click();
    harness.run();

    assert!(
        harness
            .query_by_role_and_label(Role::ListItem, "http")
            .is_some()
    );
    assert_eq!(harness.state().page.shown.user_search, "http");
}

#[test]
fn a_search_that_finds_no_account_at_all_does_not_blame_the_filter() {
    let mut harness = page(unlocked());
    harness.state_mut().page.shown.user_search = "klingon".to_owned();
    harness.run();

    assert!(
        harness
            .query_by_label("Nothing matches “klingon”")
            .is_some()
    );
    assert!(
        harness
            .query_by_label_contains("Regular Users Only matches")
            .is_none()
    );
}
