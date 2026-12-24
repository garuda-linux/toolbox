//! The empty state while the chips hide the locales a search finds.

use std::collections::BTreeSet;

use egui::accesskit::Role;
use egui_kittest::kittest::Queryable as _;
use toolbox_core::features::locales::Filter;
use toolbox_state::locales::EnabledLocales;

use super::{Shown, page, system};

fn filtered(filter: Filter) -> Shown {
    let mut snapshot = system();
    if filter.enabled_only {
        snapshot.insert(EnabledLocales(BTreeSet::new()));
    }

    let mut harness = page(snapshot);
    harness.state_mut().page.filter = filter;
    harness.run();
    harness
}

fn show_all(harness: &mut Shown, button: &str) {
    harness.get_by_role_and_label(Role::Button, button).click();
    harness.run();

    assert!(
        harness
            .query_by_role_and_label(Role::Button, "Enable de_DE")
            .is_some()
    );
    let filter = &harness.state().page.filter;
    assert!(!filter.utf8_only && !filter.enabled_only, "{filter:?}");
}

#[test]
fn a_match_of_another_character_set_is_offered_past_utf8_only() {
    let mut harness = filtered(Filter {
        search: "8859".to_owned(),
        ..Filter::default()
    });

    assert!(
        harness
            .query_by_label("No locale under UTF-8 Only matches “8859”")
            .is_some()
    );
    show_all(&mut harness, "Show the Match");
    assert_eq!(harness.state().page.filter.search, "8859");
}

#[test]
fn both_picked_chips_are_named() {
    let mut harness = filtered(Filter {
        search: "de_DE".to_owned(),
        utf8_only: true,
        enabled_only: true,
    });

    assert!(
        harness
            .query_by_label("No locale under UTF-8 Only and Enabled Only matches “de_DE”")
            .is_some()
    );
    show_all(&mut harness, "Show All 2 Matches");
}

#[test]
fn without_a_search_the_chip_that_empties_the_list_offers_every_locale() {
    let mut harness = filtered(Filter {
        search: String::new(),
        utf8_only: false,
        enabled_only: true,
    });

    assert!(
        harness
            .query_by_label("No locale under Enabled Only")
            .is_some()
    );
    show_all(&mut harness, "Show All Locales");
}
