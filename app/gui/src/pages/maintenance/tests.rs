mod common;
mod mirrors;
mod repairs;
mod reset;
mod unread;

use core::time::Duration;
use std::path::Path;

use egui::accesskit::Role;
use egui_kittest::kittest::{NodeT as _, Queryable as _};
use egui_kittest::{Harness, Node};
use toolbox_core::features::maintenance::page::{PageTool, Repair};
use toolbox_core::features::maintenance::{Operation, Tool};
use toolbox_gui_kit::widgets::ButtonKind;
use toolbox_plan::{EntryId, Toggle};
use toolbox_system::skel::shelf::{Copying, Pending, SkelRow};

use super::MaintenancePage;
use crate::command::{Command, MaintenanceCommand};
use crate::maintenance::Maintenance;
use crate::page_service::Services;
use crate::programs::Programs;
use crate::testing::{PLAN_RUNNING, PageFixture, PageState};

type Page = Harness<'static, PageState<MaintenancePage>>;

fn programs() -> Programs {
    Programs::found(|path| {
        path != Path::new("/usr/bin/btrfs-assistant") && path != Path::new("/usr/bin/rate-mirrors")
    })
}

fn kitty() -> SkelRow {
    SkelRow {
        entry: EntryId::new("kitty").unwrap(),
        name: "Kitty".to_owned(),
        targets: vec!["~/.config/kitty/kitty.conf".to_owned()],
    }
}

/// Kitty's file as a look at the home finds it.
fn kitty_file(copying: Copying) -> Vec<Pending> {
    vec![Pending {
        file: ".config/kitty/kitty.conf".into(),
        copying,
    }]
}

fn page(fixture: PageFixture) -> Page {
    let mut harness = fixture.harness(MaintenancePage::default());
    harness.run();
    harness
}

/// A page whose programs are not read yet. Read again spins while they are
/// read, so its frames never settle.
fn pending(fixture: PageFixture) -> Page {
    let mut harness = fixture.harness(MaintenancePage::default());
    harness.run_steps(3);
    harness
}

fn with(programs: Programs, maintenance: Maintenance) -> PageFixture {
    PageFixture {
        programs: Some(programs),
        services: Services {
            maintenance,
            ..Services::default()
        },
        ..PageFixture::default()
    }
}

fn sent(harness: &Page) -> Vec<Command> {
    harness.state().fixture.sent()
}

fn open_tab(harness: &mut Page, tab: &str) {
    harness
        .get_by_role_and_label(Role::RadioButton, tab)
        .click();

    // Read again spins while the programs of a fixture are not read.
    harness.run_steps(3);
}

/// The nodes called `text`, alone or before the name of their row.
fn called<'tree>(harness: &'tree Page, text: &'tree str) -> impl Iterator<Item = Node<'tree>> {
    harness
        .query_all_by_label_contains(text)
        .filter(move |node| {
            let node = node.accesskit_node();
            node.label().or_else(|| node.value()).is_some_and(|name| {
                name.strip_prefix(text)
                    .is_some_and(|row| row.is_empty() || row.starts_with(", "))
            })
        })
}

fn disabled(harness: &Page, label: &str) -> Vec<bool> {
    called(harness, label)
        .map(|node| node.accesskit_node().is_disabled())
        .collect()
}

#[test]
fn an_operation_runs_now_or_waits_in_the_queue() {
    let mut harness = page(with(programs(), Maintenance::default()));

    harness
        .get_by_label("More actions for Remove orphans")
        .click();
    harness.run();
    harness.get_by_label("Queue Removal").click();
    harness.run();
    harness.get_by_label("Run Now, Update system").click();
    harness.run();

    assert_eq!(
        sent(&harness),
        [
            Command::from(MaintenanceCommand::Queue {
                operation: Operation::RemoveOrphans,
                on: Toggle::On,
            }),
            Command::from(MaintenanceCommand::RunOperation(Operation::UpgradeSystem)),
        ]
    );
}

#[test]
fn a_missing_tool_offers_its_install_and_the_ranking_says_it_runs() {
    let ranking = Maintenance::showing(None, true, Vec::new(), None);
    let mut harness = page(with(programs(), ranking));

    assert_eq!(disabled(&harness, "Install and Open…"), [false]);
    assert!(
        harness
            .query_by_label_contains("Testing the mirrors")
            .is_some()
    );

    // The clock runs while a loaded build machine renders, so the seconds vary.
    assert!(
        harness
            .query_all_by_role(Role::ProgressIndicator)
            .filter_map(|node| node.accesskit_node().label())
            .any(|label| label.starts_with("Ranking mirrors, 0:"))
    );

    harness
        .get_by_label_contains("Install and Open…, ")
        .scroll_to_me();
    harness.run();
    harness.get_by_label_contains("Install and Open…, ").click();
    harness.run();

    assert_eq!(
        sent(&harness),
        [Command::from(MaintenanceCommand::OpenTool(
            PageTool::Program(Tool::BtrfsAssistant)
        ))]
    );
}

#[test]
fn a_running_plan_rests_every_button_that_starts_one() {
    let harness = page(PageFixture {
        busy: true,
        ..with(programs(), Maintenance::default())
    });

    assert!(harness.query_by_label(PLAN_RUNNING).is_some());
    let run_now = disabled(&harness, "Run Now");
    let open = disabled(&harness, "Open");
    assert!(
        !run_now.is_empty() && !open.is_empty(),
        "no buttons to check"
    );
    assert!(run_now.iter().all(|rests| *rests));

    // Merging opens the app's own dialog, which starts no program.
    let merge = disabled(&harness, "Open, Merge configuration updates");
    assert_eq!(merge, [false]);
    assert_eq!(open.iter().filter(|rests| !**rests).count(), merge.len());
}

#[test]
fn repairs_lists_the_repairs_it_can_run() {
    let mut harness = page(with(programs(), Maintenance::default()));
    open_tab(&mut harness, "Repairs");

    assert!(harness.query_by_label("Reset audio").is_some());
    assert!(harness.query_by_label("Install garuda-update").is_none());

    harness.get_by_label("Run, System health check").click();
    harness.run();

    assert_eq!(
        sent(&harness),
        [Command::from(MaintenanceCommand::RunRepair(
            Repair::HealthCheck
        ))]
    );
}

#[test]
fn without_garuda_update_repairs_offers_it() {
    let programs = Programs::found(|path| path == Path::new("/usr/bin/garuda-health"));
    let mut harness = page(with(programs, Maintenance::default()));
    open_tab(&mut harness, "Repairs");

    assert!(harness.query_by_label("System health check").is_some());

    harness.get_by_label("Install garuda-update").click();
    harness.run();

    assert_eq!(
        sent(&harness),
        [Command::from(MaintenanceCommand::InstallMissing)]
    );
}

#[test]
fn without_garuda_health_alone_one_banner_offers_it() {
    let programs = Programs::found(|path| path != Path::new("/usr/bin/garuda-health"));
    let mut harness = page(with(programs, Maintenance::default()));
    open_tab(&mut harness, "Repairs");

    assert!(harness.query_by_label("Install garuda-health").is_some());
}

#[test]
fn one_banner_names_and_installs_every_missing_package() {
    let mut harness = page(with(Programs::found(|_| false), Maintenance::default()));
    open_tab(&mut harness, "Repairs");

    assert!(
        harness
            .query_by_label_contains("need garuda-health, garuda-update")
            .is_some()
    );

    harness
        .get_by_label("Install garuda-health, garuda-update")
        .click();
    harness.run();

    assert_eq!(
        sent(&harness),
        [Command::from(MaintenanceCommand::InstallMissing)]
    );
}

#[test]
fn a_system_without_defaults_says_so() {
    let mut harness = page(with(programs(), Maintenance::default()));
    open_tab(&mut harness, "Reset Settings");

    assert!(
        harness
            .query_by_label("No default settings found")
            .is_some()
    );
}

fn kinds(harness: &Page, label: &str) -> Vec<ButtonKind> {
    called(harness, label)
        .map(|node| crate::testing::kind_at(harness, node.rect().center()))
        .collect()
}

#[test]
fn only_the_system_update_leads_the_common_tab() {
    let harness = page(with(programs(), Maintenance::default()));
    let runs = kinds(&harness, "Run Now");

    assert_eq!(runs.first(), Some(&ButtonKind::Primary));
    assert!(
        runs.iter().skip(1).all(|kind| *kind == ButtonKind::Soft),
        "{runs:?}"
    );
}

#[test]
fn the_tool_buttons_share_one_width_and_left_edge() {
    let ranking = Maintenance::showing(None, true, Vec::new(), None);
    let harness = page(with(programs(), ranking));

    let buttons: Vec<egui::Rect> = ["Install and Open…", "Open"]
        .into_iter()
        .flat_map(|label| called(&harness, label).map(|node| node.rect()))
        .collect();

    let first = buttons.first().expect("a tool button").width();

    assert!(buttons.len() > 1, "more than one tool button");
    for button in &buttons {
        assert!(
            (button.width() - first).abs() < 0.5,
            "a tool button is {} wide, the first {first}",
            button.width()
        );
    }

    let left = buttons.iter().map(egui::Rect::left).collect::<Vec<_>>();
    assert!(
        left.iter().all(|edge| (edge - left[0]).abs() < 0.5),
        "left edges {left:?}"
    );
}

/// The dots stand still with less motion, the ranking's clock goes on.
#[test]
fn the_ranking_clock_asks_for_its_next_second_with_less_motion() {
    let ranking = Maintenance::showing(None, true, Vec::new(), None);
    let mut harness = with(programs(), ranking).harness(MaintenancePage::default());
    toolbox_gui_kit::theme::set_reduced_motion(&harness.ctx, true);
    harness.run_steps(2);

    let delay = harness
        .output()
        .viewport_output
        .get(&egui::ViewportId::ROOT)
        .map_or(Duration::MAX, |viewport| viewport.repaint_delay);

    assert!(delay <= Duration::from_secs(1), "{delay:?}");
}
