//! The question before a removal names the packages that need the one
//! removed, as pacman refuses while they stay.

use std::sync::Arc;

use egui_kittest::kittest::Queryable as _;
use toolbox_core::domains::Packages as PackagesDomain;
use toolbox_core::features::packages::list::Catalog;
use toolbox_core::testing::Queue as _;
use toolbox_plan::Toggle;
use toolbox_state::packages::{InstallReason, Origin, PackageIndex};
use toolbox_state::parts::UnreadRepositories;

use super::super::PackagesPage;
use super::{entry, fixture, fixture_with, node};

#[test]
fn removing_a_package_others_need_names_them() {
    let mut harness = fixture(None).harness(PackagesPage::default());
    harness.run();
    let gimps = harness.query_all_by_label("gimp").count();

    super::open_row(&mut harness, "gegl");
    harness.get_by_label("Remove… gegl").click();
    harness.run();

    assert!(
        harness
            .query_by_label("1 installed package needs it. Remove that one first:")
            .is_some()
    );
    assert_eq!(harness.query_all_by_label("gimp").count(), gimps + 1);
    assert!(
        harness
            .query_by_role_and_label(egui::accesskit::Role::Dialog, "gegl Is Still Needed")
            .is_some()
    );
    assert!(
        harness.query_by_label("Cancel").is_none(),
        "a removal pacman refuses is offered"
    );
    assert!(
        harness
            .query_by_label("No other package is removed with it.")
            .is_none()
    );
}

/// gimp is queued for removal, so both leave in one `pacman -Rns`.
#[test]
fn a_user_queued_for_removal_is_not_named() {
    let mut fixture = fixture(None);
    fixture
        .changes
        .want::<PackagesDomain>(super::name("gimp"), Toggle::Off, &fixture.snapshot);

    let mut harness = fixture.harness(PackagesPage::default());
    harness.run();

    super::open_row(&mut harness, "gegl");
    harness.get_by_label("Remove… gegl").click();
    harness.run();

    assert!(
        harness
            .query_by_label_contains("installed package needs it")
            .is_none()
    );
}

#[test]
fn removing_a_package_nothing_needs_names_no_user() {
    let mut harness = fixture(None).harness(PackagesPage::default());
    harness.run();

    super::open_row(&mut harness, "gimp");
    harness.get_by_label("Remove… gimp").click();
    harness.run();

    assert!(
        harness
            .query_by_label_contains("installed package needs it")
            .is_none()
    );
}

/// A removal can take hundreds of packages along.
#[test]
fn the_question_lays_out_only_the_packages_in_sight() {
    let along: Vec<String> = (0_u16..300)
        .map(|place| format!("along{place:03}"))
        .collect();

    let extra = || Origin::Repository("extra".to_owned());
    let mut entries = vec![entry("gimp", Some(InstallReason::Explicit), extra())];

    let depends: Vec<&str> = along.iter().map(String::as_str).collect();
    let mut local = vec![node("gimp", InstallReason::Explicit, &depends)];
    for package in &depends {
        entries.push(entry(package, Some(InstallReason::Dependency), extra()));
        local.push(node(package, InstallReason::Dependency, &[]));
    }

    let catalog = Catalog::new(PackageIndex {
        unread: UnreadRepositories::default(),
        entries,
        local,
    });

    let page = PackagesPage {
        search: "gimp".to_owned(),
        ..PackagesPage::default()
    };

    let mut harness = fixture_with(Arc::new(catalog), None).harness(page);
    harness.run();
    super::open_row(&mut harness, "gimp");
    harness.get_by_label("Remove… gimp").click();
    harness.run();

    assert!(harness.query_by_label("along000").is_some());
    let drawn = harness.query_all_by_label_contains("along").count();
    assert!((8..40).contains(&drawn), "{drawn} packages are laid out");
}
