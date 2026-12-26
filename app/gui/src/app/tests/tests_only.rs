//! A run that only tests is not called a change of the system.

use egui_kittest::Harness;
use egui_kittest::kittest::Queryable as _;
use toolbox_plan::protocol::Event;
use toolbox_plan::{Area, HostName, PingCount, PingTimeout};

use super::closing::ask_to_close;
use super::finished;
use super::named_runs::{STEP, cancel, one_step};
use crate::app::{App, Setup, StartState};
use crate::apply::{ApplyHandle, Report};
use crate::command::{AppCommand, NetworkCommand};
use crate::page::PageId;
use crate::shell::HoldReason;
use crate::waking::{Wake, Waking};

const APPLYING: &str = "Changes are being applied. You can go on once they are done.";

/// The Network page while the ping it started runs.
pub(super) fn pinging() -> (Harness<'static, App>, Waking<Report>) {
    let (reports, apply) = ApplyHandle::feeding(Wake::none());
    let mut harness = super::launch(Setup {
        apply: Some(apply),
        start: StartState {
            open: Some(PageId::Network),
            ..StartState::default()
        },
        ..Setup::default()
    });

    let ping = NetworkCommand::Ping {
        host: HostName::new("192.0.2.1").unwrap(),
        count: PingCount::new(100).unwrap(),
        timeout: PingTimeout::new(5).unwrap(),
    };

    super::send(&mut harness, AppCommand::Network(ping));

    reports.send(one_step("ping -c 100 -- 192.0.2.1", Area::Network));
    reports.send(Report::Step(Event::Started { step: STEP }));
    harness.run_steps(40);
    (harness, reports)
}

#[test]
fn a_running_test_is_named_in_the_console_and_on_the_page() {
    let (harness, _reports) = pinging();

    assert!(harness.query_by_label("Running…").is_some());
    assert!(harness.query_by_label("Applying changes…").is_none());
    assert!(harness.query_by_label(APPLYING).is_none());
    assert!(
        harness
            .query_by_label("A test is running. You can go on once it is done.")
            .is_some()
    );
    assert_eq!(harness.state().apply_held(), Some(HoldReason::OtherRun));
}

#[test]
fn a_stopped_test_says_so() {
    let (mut harness, reports) = pinging();

    cancel(&mut harness, &reports);

    assert!(harness.query_by_label("Test stopped").is_some());
}

#[test]
fn a_test_ends_as_a_test() {
    for (succeeded, state) in [(true, "Test finished"), (false, "Test ended with an error")] {
        let (mut harness, reports) = pinging();
        reports.send(finished(succeeded));
        harness.run_steps(10);
        assert!(harness.query_by_label(state).is_some(), "{state}");
    }
}

#[test]
fn closing_while_a_test_runs_asks_nothing() {
    let (mut harness, _reports) = pinging();

    ask_to_close(&mut harness);

    let question = "Quit While Changes Are Being Applied?";
    assert!(harness.query_by_label(question).is_none());
}
