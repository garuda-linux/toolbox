//! The Repairs tab: the question before a repair that wipes, and the repairs
//! a missing program greys out.

use std::path::Path;

use egui::accesskit::Role;
use egui_kittest::kittest::Queryable as _;
use toolbox_core::features::maintenance::page::Repair;
use toolbox_gui_kit::testing::focused;
use toolbox_plan::RemoteAction;

use super::{disabled, open_tab, page, programs, sent, with};
use crate::command::{Command, MaintenanceCommand};
use crate::maintenance::Maintenance;
use crate::programs::Programs;

#[test]
fn a_repair_that_wipes_asks_first_and_runs_on_its_danger_button() {
    let mut harness = page(with(programs(), Maintenance::default()));
    open_tab(&mut harness, "Repairs");

    harness.get_by_label("Run…, Full reset").click();
    harness.run();

    assert_eq!(sent(&harness), [], "nothing runs before the answer");
    assert!(
        harness
            .query_by_role_and_label(Role::Dialog, "Full Reset?")
            .is_some()
    );

    harness.snapshot("maintenance/repair_question_dark");

    harness
        .get_by_role_and_label(Role::Button, "Full Reset")
        .click();
    harness.run();

    assert_eq!(
        sent(&harness),
        [Command::from(MaintenanceCommand::RunRepair(
            Repair::Remote(RemoteAction::FullFix)
        ))]
    );
    assert!(harness.query_by_role(Role::Dialog).is_none());
}

#[test]
fn cancel_leaves_a_wiping_repair_unrun() {
    let mut harness = page(with(programs(), Maintenance::default()));
    open_tab(&mut harness, "Repairs");

    harness.get_by_label("Run…, Reset Snapper").scroll_to_me();
    harness.run();
    harness.get_by_label("Run…, Reset Snapper").click();
    harness.run();
    assert!(
        harness
            .query_by_role_and_label(Role::Dialog, "Reset Snapper?")
            .is_some()
    );

    harness.get_by_label("Cancel").click();
    harness.run();

    assert_eq!(sent(&harness), []);
    assert!(harness.query_by_role(Role::Dialog).is_none());
}

#[test]
fn without_garuda_update_its_repairs_show_but_rest() {
    let programs = Programs::found(|path| path == Path::new("/usr/bin/garuda-health"));
    let mut harness = page(with(programs, Maintenance::default()));
    open_tab(&mut harness, "Repairs");

    assert!(harness.query_by_label("Reset audio").is_some());
    let waiting: Vec<bool> = ["Run", "Run…"]
        .into_iter()
        .flat_map(|run| disabled(&harness, run))
        .collect();

    assert_eq!(waiting, [false, false, true, true, true, true, true, true]);
}

#[test]
fn a_greyed_repair_names_the_package_it_needs() {
    let programs = Programs::found(|path| path == Path::new("/usr/bin/garuda-health"));
    let mut harness = page(with(programs, Maintenance::default()));
    open_tab(&mut harness, "Repairs");

    assert_eq!(harness.query_all_by_label("Needs garuda-update").count(), 6);
    assert!(harness.query_by_label("Needs garuda-health").is_none());
}

#[test]
fn a_greyed_repair_greys_its_whole_row() {
    let programs = Programs::found(|path| path == Path::new("/usr/bin/garuda-health"));
    let mut harness = page(with(programs, Maintenance::default()));
    open_tab(&mut harness, "Repairs");

    assert_eq!(disabled(&harness, "System health check"), [false]);
    assert_eq!(disabled(&harness, "Reset audio"), [true]);
    assert!(
        disabled(&harness, "Needs garuda-update")
            .iter()
            .all(|rests| *rests)
    );
}

#[test]
fn the_banner_that_goes_with_the_install_leaves_the_focus_on_the_repair() {
    const RUN: &str = "Run, System health check";
    let missing = Programs::found(|path| path == Path::new("/usr/bin/garuda-health"));
    let mut harness = page(with(missing, Maintenance::default()));
    open_tab(&mut harness, "Repairs");
    assert!(harness.query_by_label("Install garuda-update").is_some());

    harness.get_by_label(RUN).focus();
    harness.run();
    assert_eq!(focused(&harness).as_deref(), Some(RUN));

    harness.state_mut().fixture.programs = Some(programs());
    harness.run();

    assert!(harness.query_by_label("Install garuda-update").is_none());
    assert_eq!(focused(&harness).as_deref(), Some(RUN));
}
