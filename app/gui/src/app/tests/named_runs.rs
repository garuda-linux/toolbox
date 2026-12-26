//! The Console names a run of a page, not the queue beside it.

use std::sync::Arc;

use egui::Key;
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable as _;
use toolbox_core::features::PlanEnd;
use toolbox_core::features::console::StepKind;
use toolbox_plan::protocol::{Event, Outcome};
use toolbox_plan::{Area, StepId, UnitName, UnitOperation, UnitScope};
use toolbox_system::Notifier;
use toolbox_system::pkexec::Refusal;
use toolbox_system::testing::notify::Recorder;

use super::closing::ask_to_close;
use super::settle::{edit_kdeglobals, removing_cowsay};
use super::{finished, launch, send};
use crate::app::{App, SessionPorts, Setup};
use crate::apply::{ApplyHandle, Listed, PlanId, Problem, Report};
use crate::command::{AppCommand, ServiceCommand};
use crate::page_service::{Owner, Run};
use crate::queue::Queue;
use crate::waking::{Wake, Waking};

pub(super) const STEP: StepId = StepId::new(1);

pub(super) fn one_step(command: &str, area: Area) -> Report {
    Report::PlanStarted {
        plan: PlanId::new(1),
        steps: vec![Listed {
            id: STEP,
            commands: vec![command.to_owned()],
            kind: StepKind::Plain,
            label: "",
            area,
        }],
    }
}

/// The app with a removal queued and an editor on `kdeglobals` started.
fn editing() -> (Harness<'static, App>, Waking<Report>) {
    editing_after(|_| {})
}

/// As [`editing`], with `before` run as the app shows.
fn editing_after(
    before: impl FnOnce(&mut Harness<'static, App>),
) -> (Harness<'static, App>, Waking<Report>) {
    let (reports, apply) = ApplyHandle::feeding(Wake::none());
    let mut harness = launch(Setup {
        queue: Queue::in_memory(removing_cowsay()),
        apply: Some(apply),
        ..Setup::default()
    });

    before(&mut harness);
    let ctx = harness.ctx.clone();
    harness
        .state_mut()
        .run_owned(&ctx, Run::in_console(edit_kdeglobals(), Owner::Configs));
    reports.send(one_step("micro", Area::ConfigFiles));
    reports.send(Report::Step(Event::Started { step: STEP }));
    harness.run_steps(40);
    (harness, reports)
}

pub(super) fn cancel(harness: &mut Harness<'_, App>, reports: &Waking<Report>) {
    reports.send(Report::Step(Event::Finished {
        step: STEP,
        outcome: Outcome::Cancelled,
    }));
    reports.send(finished(false));
    harness.run_steps(10);
}

#[test]
fn an_edit_is_named_beside_the_queue() {
    let (harness, _reports) = editing();

    assert!(harness.query_by_label("Editing kdeglobals").is_some());
    assert!(harness.query_by_label("1 change queued").is_some());
    assert!(harness.query_by_label("Applying changes…").is_none());
}

#[test]
fn a_cancelled_edit_ends_as_cancelled() {
    let (mut harness, reports) = editing();

    cancel(&mut harness, &reports);

    assert!(
        harness
            .query_by_label("Canceled the edit of kdeglobals")
            .is_some()
    );
}

/// An editor applies nothing, so no half done update is at stake.
#[test]
fn closing_while_an_editor_runs_asks_about_the_edit() {
    let (mut harness, _reports) = editing();

    ask_to_close(&mut harness);

    assert!(asks(&harness, "Quit Without Applying Your Edit?"));
    assert!(
        harness
            .query_by_label_contains("Your edits to kdeglobals are")
            .is_some()
    );
    assert!(!asks(&harness, "Quit While Changes Are Being Applied?"));
}

fn asks(harness: &Harness<'_, App>, question: &str) -> bool {
    harness.query_all_by_label(question).next().is_some()
}

/// The app whose Services page restarted `cups.service`.
fn restarting(notifier: Option<Arc<dyn Notifier>>) -> (Harness<'static, App>, Waking<Report>) {
    let restart = ServiceCommand::Control {
        scope: UnitScope::System,
        unit: cups(),
        operation: UnitOperation::Restart,
    };

    service_run(restart, "systemctl restart -- cups.service", notifier)
}

fn cups() -> UnitName {
    UnitName::new("cups.service").unwrap()
}

/// The app whose Services page started `command`, which runs `line`.
fn service_run(
    command: ServiceCommand,
    line: &str,
    notifier: Option<Arc<dyn Notifier>>,
) -> (Harness<'static, App>, Waking<Report>) {
    let (reports, apply) = ApplyHandle::feeding(Wake::none());
    let mut harness = launch(Setup {
        apply: Some(apply),
        session: SessionPorts {
            notifier,
            ..SessionPorts::default()
        },
        ..Setup::default()
    });

    send(&mut harness, AppCommand::Service(command));
    reports.send(one_step(line, Area::Services));
    harness.run_steps(40);
    (harness, reports)
}

fn finish(harness: &mut Harness<'_, App>, reports: &Waking<Report>) {
    reports.send(finished(true));
    harness.run_steps(10);
}

#[test]
fn a_service_run_is_named_and_not_called_applied() {
    let (mut harness, reports) = restarting(None);

    assert!(harness.query_by_label("Restarting cups.service").is_some());

    finish(&mut harness, &reports);

    assert!(harness.query_by_label("Restarted cups.service").is_some());
}

/// A stop at the password dialog ends the run before its step starts.
#[test]
fn a_service_run_stopped_before_its_step_is_no_failure() {
    let (mut harness, reports) = restarting(None);

    cancel(&mut harness, &reports);

    assert!(
        harness
            .query_by_label("Canceled, nothing was done to cups.service")
            .is_some()
    );
}

/// Stop cannot close the password dialog, so the user closes it after it. A
/// dialog closed without a stop is still told as refused.
#[test]
fn a_closed_password_dialog_is_no_failure_only_after_a_stop() {
    let canceled = "Canceled, nothing was done to cups.service";
    let failed = "Could not restart cups.service";

    for (stopped, told, untold) in [(true, canceled, failed), (false, failed, canceled)] {
        let (mut harness, reports) = restarting(None);
        if stopped {
            reports.send(Report::CancelWaits);
        }

        reports.send(Report::Problem(Problem::Refused(Refusal::Denied)));
        reports.send(finished(false));
        harness.run_steps(10);

        assert!(harness.query_by_label(told).is_some(), "{told}");
        assert!(harness.query_by_label(untold).is_none(), "{untold}");
        let console = &harness.state().console;
        assert_eq!(console.problem().is_none(), stopped, "{told}");
    }
}

/// Outside the Console the run is told by the same words.
#[test]
fn a_service_run_nobody_watched_is_told_by_its_name() {
    let (notifier, shown) = Recorder::pair();
    let (mut harness, reports) = restarting(Some(notifier));
    harness.state_mut().state.console_open = false;
    harness.input_mut().focused = false;
    harness.run_steps(40);

    finish(&mut harness, &reports);

    assert!(harness.query_by_label("Restarted cups.service").is_some());
    assert!(
        harness
            .query_by_label("Your changes were applied.")
            .is_none()
    );

    let notification = shown.try_recv().unwrap();
    assert_eq!(notification.summary, "Restarted cups.service");
    assert_eq!(notification.body, "");
}

fn terminal_focused(harness: &Harness<'_, App>) -> bool {
    harness.get_by_label("Console output").is_focused()
}

#[test]
fn the_editor_gets_the_keys_without_a_click() {
    let (harness, _reports) = editing();

    assert!(terminal_focused(&harness));
}

#[test]
fn the_key_held_on_edit_types_nothing_into_the_editor() {
    let (mut harness, _reports) = editing_after(|harness| {
        harness.key_down(Key::Enter);
        harness.step();
    });

    assert!(terminal_focused(&harness));

    harness.key_down(Key::Enter);
    harness.step();
    assert!(!harness.ctx.input(|input| input.key_pressed(Key::Enter)));

    harness.key_up(Key::Enter);
    harness.key_down(Key::Enter);
    harness.step();
    assert!(harness.ctx.input(|input| input.key_pressed(Key::Enter)));
}

#[test]
fn a_service_run_leaves_the_focus_where_it_is() {
    let (harness, _reports) = restarting(None);

    assert!(!terminal_focused(&harness));
}

/// A journal is only read, so no change is at stake.
#[test]
fn closing_while_a_log_is_read_asks_nothing() {
    let logs = ServiceCommand::Logs {
        scope: UnitScope::System,
        unit: cups(),
    };

    let (mut harness, _reports) = service_run(logs, "journalctl -u cups.service", None);
    let reads = "Reading the log of cups.service";
    assert!(harness.query_by_label(reads).is_some());

    ask_to_close(&mut harness);

    assert!(!asks(&harness, "Quit While Changes Are Being Applied?"));
}

/// The page calls no stop the user asked for an error, in the editor's step
/// or before it.
#[test]
fn a_stopped_editor_is_no_error_on_the_page() {
    let started = Event::Started { step: STEP };
    let ended = |outcome| Event::Finished {
        step: STEP,
        outcome,
    };

    let runs = [
        (
            vec![started.clone(), ended(Outcome::Cancelled)],
            PlanEnd::Stopped,
        ),
        (vec![ended(Outcome::Cancelled)], PlanEnd::Stopped),
        (vec![started, ended(super::failed())], PlanEnd::Failed),
    ];

    for (events, end) in runs {
        let (reports, apply) = ApplyHandle::feeding(Wake::none());
        let mut harness = launch(Setup {
            apply: Some(apply),
            ..Setup::default()
        });

        reports.send(one_step("micro", Area::ConfigFiles));
        for event in &events {
            reports.send(Report::Step(event.clone()));
        }

        reports.send(finished(false));
        harness.run_steps(10);

        let last = harness.state().plans.last;
        assert_eq!(last.map(|last| last.end), Some(end), "{events:?}");
    }
}
