use std::sync::Arc;

use egui::accesskit::Role;
use egui_kittest::kittest::Queryable as _;
use toolbox_aur::AurSource as _;
use toolbox_core::features::packages::aur::AurCatalog;
use toolbox_core::features::packages::list::Filter;

use super::super::PackagesPage;
use super::{fixture, listed};
use crate::packages::{Packages, SampleAur};
use crate::read::Read;

#[test]
fn a_frame_with_the_same_status_builds_no_package_view() {
    let mut harness = fixture(None).harness(PackagesPage::default());
    harness.run();
    let built = harness.state().page.view.builds();

    harness.step();
    harness.step();
    assert_eq!(harness.state().page.view.builds(), built);

    "gi".clone_into(&mut harness.state_mut().page.search);
    harness.run();
    assert_eq!(harness.state().page.view.builds(), built + 1);

    harness.state_mut().fixture.status_revision += 1;
    harness.run();
    assert_eq!(harness.state().page.view.builds(), built + 2);
}

#[test]
fn a_frame_without_the_index_and_with_the_aur_builds_no_package_view() {
    let mut fixture = fixture(None);
    fixture.settings.packages.show_aur = true;
    let aur = AurCatalog::new(SampleAur.index().unwrap());
    fixture.services.packages =
        Packages::showing(Read::Failed, None).with_aur(Read::Known(Arc::new(aur)));

    let mut harness = fixture.harness(PackagesPage::default());
    harness.run();
    let built = harness.state().page.view.builds();

    harness.step();
    harness.step();
    assert_eq!(harness.state().page.view.builds(), built);
}

/// Inkscape is offered and not installed, and the page opens on Installed.
#[test]
fn a_search_the_chip_hides_offers_every_match() {
    let mut harness = fixture(None).harness(PackagesPage::default());
    "inkscape".clone_into(&mut harness.state_mut().page.search);
    harness.run();

    assert!(
        harness
            .query_by_label("No package under Installed matches “inkscape”")
            .is_some()
    );

    harness
        .get_by_role_and_label(Role::Button, "Show the Match")
        .click();
    harness.run();

    assert_eq!(harness.state().page.filter, Filter::All);
    assert!(listed(&harness, "inkscape"));
}

#[test]
fn a_search_without_a_match_anywhere_offers_to_clear_it() {
    let mut harness = fixture(None).harness(PackagesPage::default());
    "nosuchpackage".clone_into(&mut harness.state_mut().page.search);
    harness.run();

    // The search field's own clear button says the same and comes first.
    harness
        .query_all_by_role_and_label(Role::Button, "Clear Search")
        .last()
        .expect("the empty state's button")
        .click();
    harness.run();

    assert_eq!(harness.state().page.search, "");
}
