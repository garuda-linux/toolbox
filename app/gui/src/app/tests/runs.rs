use egui_kittest::Harness;
use egui_kittest::kittest::Queryable as _;
use toolbox_core::ChangeSet;
use toolbox_core::features::bootrepair::page::Progress;
use toolbox_plan::{Plan, RootAction, UnitName, UnitScope};

use super::{finished, launch, send, started};
use crate::app::{App, Setup};
use crate::apply::{ApplyHandle, PlanId, Report};
use crate::command::{AppCommand, Command, ServiceCommand, UiCommand};
use crate::page::PageId;
use crate::page_service::Owner;
use crate::queue::{Queue, Restored};
use crate::shell::HoldReason;
use crate::units::UnitsProblem;
use crate::waking::Wake;

fn plan() -> Plan {
    Plan::root(RootAction::RefreshKeyring)
}

/// Two plans within one frame: a click, then Boot Repair's. The service
/// starts the first and refuses the second.
#[test]
fn a_refused_plan_never_takes_the_run_of_the_one_before() {
    let (reports, apply) = ApplyHandle::feeding(Wake::none());
    let mut harness = Harness::builder().build_eframe(move |cc| {
        App::new(
            cc,
            Setup {
                apply: Some(apply),
                ..Setup::default()
            },
        )
    });

    harness.run();

    let app = harness.state_mut();
    let first = app.run_at_once(plan()).unwrap();
    app.services.boot_repair.started();
    assert!(app.run_owned(plan(), Owner::BootRepair));
    let second = first.next();

    reports.send(Report::PlanStarted {
        plan: first,
        steps: Vec::new(),
    });
    reports.send(Report::Busy { plan: second });
    reports.send(finished(true));
    harness.run();

    assert_eq!(
        harness.state().services.boot_repair.progress(),
        Progress::Busy
    );
}

#[test]
fn a_run_that_was_cut_off_opens_the_console_and_is_told_there() {
    let (reports, apply) = ApplyHandle::feeding(Wake::none());
    let mut harness = launch(Setup {
        apply: Some(apply),
        ..Setup::default()
    });

    reports.send(Report::CutOff);
    harness.run();

    assert!(
        harness
            .query_by_label_contains("The last run was cut off")
            .is_some()
    );

    reports.send(started());
    harness.run();

    assert!(
        harness
            .query_by_label_contains("The last run was cut off")
            .is_none()
    );
}

/// The helper refuses a second plan, so Apply says why it waits.
#[test]
fn apply_waits_while_a_plan_runs() {
    let mut harness = Harness::builder().build_eframe(|cc| App::new(cc, Setup::default()));
    harness.run();
    harness.state_mut().console.take(Report::PlanStarted {
        plan: PlanId::new(1),
        steps: Vec::new(),
    });

    assert_eq!(harness.state().apply_held(), Some(HoldReason::Running));

    harness.state_mut().console.take(finished(true));

    assert_ne!(harness.state().apply_held(), Some(HoldReason::Running));
}

#[test]
fn a_journal_while_a_plan_runs_is_the_services_pages_refusal() {
    let mut harness = Harness::builder().build_eframe(|cc| App::new(cc, Setup::default()));
    harness.run();
    harness.state_mut().console.take(Report::PlanStarted {
        plan: PlanId::new(1),
        steps: Vec::new(),
    });

    let logs = ServiceCommand::Logs {
        scope: UnitScope::System,
        unit: UnitName::new("sshd.service").unwrap(),
    };

    send(&mut harness, AppCommand::Service(logs));
    assert_eq!(
        harness.state().services.units.problem(),
        Some(&UnitsProblem::Busy)
    );

    send(&mut harness, AppCommand::DismissRefusal(PageId::Services));
    assert_eq!(harness.state().services.units.problem(), None);
}

/// `queue apply` in a terminal holds the queue's lock for its run, so
/// Apply refuses and says why instead of running the queue twice.
#[test]
fn apply_refuses_while_queue_apply_runs_in_a_terminal() {
    let folder = tempfile::TempDir::new().unwrap();
    let path = folder.path().join("changes.json");
    let runtime = tokio::runtime::Builder::new_current_thread()
        .build()
        .unwrap();

    let queue = Queue::with_file(
        ChangeSet::default(),
        path.clone(),
        runtime.handle(),
        Wake::none(),
        Restored::Whole,
    );

    let mut harness = Harness::builder().build_eframe(move |cc| {
        App::new(
            cc,
            Setup {
                queue,
                ..Setup::default()
            },
        )
    });

    harness.run();

    let held = crate::queue::lock(&path).unwrap();
    let ctx = harness.ctx.clone();
    harness
        .state_mut()
        .run(&ctx, Command::Keyed(UiCommand::Apply));

    assert_eq!(
        harness.state().toasts.texts(),
        ["Apply waits until garuda-toolbox queue apply in the terminal is done."]
    );

    drop(held);
    harness
        .state_mut()
        .run(&ctx, Command::Keyed(UiCommand::Apply));
    assert_eq!(harness.state().toasts.texts().len(), 1);
}
