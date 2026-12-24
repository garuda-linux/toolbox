use std::sync::Arc;

use egui::accesskit::Role;
use egui_kittest::kittest::{NodeT as _, Queryable as _};
use toolbox_core::features::maintenance::page::PageTool;
use toolbox_core::features::maintenance::{self, Operation, Task, Tool};
use toolbox_gui_kit::Loadable;
use toolbox_plan::{PackageName, Toggle};
use toolbox_system::{Facts, ProbeError};

use super::{Path, Programs, disabled, open_tab, page, pending, programs, sent, with};
use crate::command::{Command, HomeCommand, MaintenanceCommand};
use crate::maintenance::{Maintenance, MaintenanceProblem};
use crate::pages::PageView as _;
use crate::pages::maintenance::{MaintenancePage, Tab};
use crate::testing::PageFixture;

#[test]
fn removing_orphans_asks_first_and_runs_on_its_danger_button() {
    let mut harness = page(with(programs(), Maintenance::default()));

    harness.get_by_label("Run Now, Remove orphans").click();
    harness.run();

    assert_eq!(sent(&harness), [], "nothing runs before the answer");
    assert!(
        harness
            .query_by_role_and_label(Role::Dialog, "Run Remove Orphans?")
            .is_some()
    );

    harness
        .get_by_role_and_label(Role::Button, "Remove Orphans")
        .click();
    harness.run();

    assert_eq!(
        sent(&harness),
        [Command::from(MaintenanceCommand::RunOperation(
            Operation::RemoveOrphans
        ))]
    );
}

/// Queueing stays possible, as a removal queued beside it can leave
/// orphans behind.
#[test]
fn a_clean_up_with_nothing_to_do_rests_and_says_why() {
    let mut harness = page(PageFixture {
        facts: Some(Loadable::Loaded(Arc::new(found(0, false)))),
        ..with(programs(), Maintenance::default())
    });

    assert_eq!(
        disabled(&harness, "Run Now"),
        [false, true, false, false, true]
    );
    assert!(
        harness
            .query_by_label_contains("No package is an orphan.")
            .is_some()
    );
    assert!(
        harness
            .query_by_label_contains("pacman's database is not locked.")
            .is_some()
    );

    harness
        .get_by_label("More actions for Remove orphans")
        .click();
    harness.run();
    harness.get_by_label("Queue Removal").click();
    harness.run();

    assert_eq!(sent(&harness).len(), 1);
}

#[test]
fn a_clean_up_with_something_to_do_runs() {
    let harness = page(PageFixture {
        facts: Some(Loadable::Loaded(Arc::new(found(2, true)))),
        ..with(programs(), Maintenance::default())
    });

    assert_eq!(disabled(&harness, "Run Now"), [false; 5]);
    assert!(
        harness
            .query_by_label_contains("No package is an orphan.")
            .is_none()
    );
}

/// Facts of which only the clean-ups' were read.
fn found(orphans: usize, database_locked: bool) -> Facts {
    let orphan = PackageName::new("gegl").unwrap();

    Facts {
        packages: Err(ProbeError::Unavailable),
        kernel: Err(ProbeError::Unavailable),
        booted: Err(ProbeError::Unavailable),
        disk: Err(ProbeError::Unavailable),
        package_cache: Err(ProbeError::Unavailable),
        orphans: Ok(vec![orphan; orphans]),
        database_locked: Ok(database_locked),
        failed_units: Err(ProbeError::Unavailable),
    }
}

fn with_queued_cleanup() -> PageFixture {
    let mut fixture = with(programs(), Maintenance::default());
    let snapshot = Arc::clone(&fixture.snapshot);
    maintenance::queue(
        Task::CleanPackageCache,
        Toggle::On,
        &mut fixture.changes,
        &snapshot,
    );

    fixture
}

#[test]
fn a_queued_operation_marks_its_row() {
    let harness = page(with_queued_cleanup());

    assert_eq!(
        harness.query_all_by_label("Runs with Apply").count(),
        1,
        "only the queued row carries the mark"
    );
}

#[test]
fn queue_sits_in_the_rows_menu_and_rests_while_a_plan_runs() {
    let mut harness = page(PageFixture {
        busy: true,
        ..with(programs(), Maintenance::default())
    });

    assert!(harness.query_by_label("Queue Cleanup").is_none());
    harness
        .get_by_label("More actions for Clean package cache")
        .click();
    harness.run();

    let queue = harness.get_by_label("Queue Cleanup");
    assert!(queue.accesskit_node().is_disabled());
}

/// The merge row opens the app's own dialog. meld, which the fixture has,
/// stays in the row's menu.
#[test]
fn merging_opens_the_apps_own_dialog_and_keeps_meld_in_the_menu() {
    let mut harness = page(with(programs(), Maintenance::default()));
    harness
        .get_by_role_and_label(Role::Button, "Open, Merge configuration updates")
        .click();
    harness.run();

    assert!(
        harness
            .query_by_role_and_label(Role::Dialog, "Configuration Files to Merge")
            .is_some()
    );
    assert_eq!(sent(&harness), [Command::from(HomeCommand::ReadMerges)]);

    harness.key_press(egui::Key::Escape);
    harness.run();
    harness
        .get_by_label("More actions for Merge configuration updates")
        .click();
    harness.run();
    harness.get_by_label("Open in meld").click();
    harness.run();

    assert_eq!(
        sent(&harness).last(),
        Some(&Command::from(MaintenanceCommand::OpenTool(
            PageTool::Program(Tool::MergePacdiff)
        )))
    );
}

/// pacdiff-merge stops at once without meld, so the row's menu that offers
/// it is gone. The app's own dialog still opens.
#[test]
fn the_merge_row_offers_no_meld_while_meld_is_missing() {
    let programs = Programs::found(|path| path != Path::new("/usr/bin/meld"));
    let harness = page(with(programs, Maintenance::default()));

    assert!(
        harness
            .query_by_role_and_label(Role::Button, "Open, Merge configuration updates")
            .is_some()
    );
    assert!(
        harness
            .query_by_label("More actions for Merge configuration updates")
            .is_none()
    );
}

#[test]
fn a_queued_operation_offers_to_take_it_back() {
    let mut harness = page(with_queued_cleanup());
    harness
        .get_by_label("More actions for Clean package cache")
        .click();
    harness.run();
    harness.get_by_label("Remove from Queue").click();
    harness.run();

    assert_eq!(
        sent(&harness),
        [Command::from(MaintenanceCommand::Queue {
            operation: Operation::CleanPackageCache,
            on: Toggle::Off,
        })]
    );
}

#[test]
fn before_the_programs_are_found_placeholder_rows_wait() {
    for (tab, title) in [("Common", "Tools"), ("Repairs", "Repairs")] {
        let mut harness = pending(PageFixture::default());
        open_tab(&mut harness, tab);

        let waiting = harness.get_by_role_and_label(Role::ProgressIndicator, title);
        assert!(waiting.rect().height() > 100.0, "{tab}: rows, not a line");
    }
}

#[test]
fn a_question_closes_when_its_tab_or_page_is_left() {
    let leaves: [fn(&mut MaintenancePage, &egui::Context); 2] = [
        |shown, _| shown.show_tab(Tab::Repairs),
        |shown, ctx| shown.left(ctx),
    ];

    for leave in leaves {
        let mut harness = page(with(programs(), Maintenance::default()));
        harness.get_by_label("Run Now, Remove orphans").click();
        harness.run();
        assert!(harness.query_by_role(Role::Dialog).is_some());

        let ctx = harness.ctx.clone();
        leave(&mut harness.state_mut().page, &ctx);
        harness.run();

        assert!(harness.query_by_role(Role::Dialog).is_none());
        assert_eq!(sent(&harness), []);
    }
}

#[test]
fn a_tool_missing_after_its_install_names_the_program() {
    let problem = MaintenanceProblem::Absent {
        tool: PageTool::Program(Tool::BtrfsAssistant),
        program: "/usr/bin/btrfs-assistant".to_owned(),
    };

    let maintenance = Maintenance::showing(Some(problem), false, Vec::new(), None);
    let harness = page(with(programs(), maintenance));

    assert!(
        harness
            .query_by_label_contains("is not there, so Btrfs Assistant did not start.")
            .is_some()
    );
}
