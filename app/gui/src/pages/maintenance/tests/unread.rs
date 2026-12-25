//! The tabs after the look for the programs failed.

use std::path::Path;

use egui::accesskit::Role;
use egui_kittest::kittest::Queryable as _;

use super::{Page, open_tab, page, programs, sent, with};
use crate::catalogs::Catalogs;
use crate::command::{Command, MaintenanceCommand};
use crate::maintenance::Maintenance;
use crate::testing::{PageFixture, lowest_read_again};

const FAILED: &str = "The list of installed programs could not be read.";

fn failed(tab: &str) -> Page {
    let mut harness = page(PageFixture {
        programs_failed: true,
        ..PageFixture::default()
    });

    open_tab(&mut harness, tab);
    harness
}

#[test]
fn a_failed_look_for_the_programs_ends_the_skeleton_and_offers_read_again() {
    for tab in ["Common", "Repairs"] {
        let mut harness = failed(tab);

        assert!(harness.query_by_label_contains(FAILED).is_some(), "{tab}");
        assert!(
            harness.query_by_role(Role::ProgressIndicator).is_none(),
            "{tab}"
        );

        lowest_read_again(&harness).scroll_to_me();
        harness.run();
        lowest_read_again(&harness).click();
        harness.run();
        assert_eq!(
            sent(&harness),
            [Command::from(MaintenanceCommand::Refresh)],
            "{tab}"
        );
    }
}

/// A catalog that did not load is no system without defaults.
#[test]
fn a_reset_catalog_that_did_not_load_says_why() {
    let mut harness = page(PageFixture {
        catalogs: Catalogs::load(Path::new("/no-catalogs")),
        ..with(programs(), Maintenance::default())
    });

    open_tab(&mut harness, "Reset Settings");

    assert!(
        harness
            .query_by_label("The default settings could not be read")
            .is_some()
    );
    assert!(
        harness
            .query_by_label_contains("/no-catalogs/skel.toml")
            .is_some()
    );
    assert!(
        harness
            .query_by_label("No default settings found")
            .is_none()
    );
    harness.snapshot("maintenance/reset_unread_dark");
}

#[test]
fn a_read_of_the_defaults_that_died_names_the_log() {
    let mut harness = page(with(
        programs(),
        Maintenance::default().with_defaults_unread(),
    ));

    open_tab(&mut harness, "Reset Settings");

    assert!(
        harness
            .query_by_label("The log of Garuda Toolbox has the reason.")
            .is_some()
    );
}
