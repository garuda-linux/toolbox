use core::time::Duration;
use std::collections::VecDeque;
use std::time::Instant;

use toolbox_plan::procedure::{Command, Program};
use toolbox_plan::protocol::{Event, Mode, Outcome};
use toolbox_plan::{RootAction, StepId, TargetList, UnitName, UnitOperation};

use super::super::started::watch;
use super::dependencies::said;
use super::{FakeRunner, finished, request, run};
use crate::test_support::assert_failed;

/// `systemctl show` of systemd 262 on an installed Garuda: a socket, a
/// `dbus` service, a `simple` one and a `oneshot` that ended.
const SHOWN: &str = include_str!("../fixtures/installed/show-units.stdout");
const SIMPLE: &str = "Id=qemu-guest-agent.service\nActiveState=active\nType=simple\n";

fn lines(shown: &str) -> Vec<String> {
    let lines = shown.lines().filter(|line| !line.is_empty());
    lines.map(str::to_owned).collect()
}

/// The capture with another state of the `simple` service.
fn with_simple(state: &str) -> Vec<String> {
    let changed = SIMPLE.replace("=active", &format!("={state}"));
    assert!(SHOWN.contains(SIMPLE));
    lines(&SHOWN.replace(SIMPLE, &changed))
}

/// Starts units whose states read as `answers`, one after another.
/// Returns how it ended, how often it looked, what it said and for how
/// long it held up the step.
fn start<const N: usize>(answers: [Vec<String>; N]) -> (Outcome, usize, Vec<Event>, Duration) {
    let action = RootAction::ControlUnits {
        operation: UnitOperation::Start,
        units: TargetList::one(UnitName::new("qemu-guest-agent.service").unwrap()),
    };

    let mut runner = FakeRunner {
        queries: VecDeque::from(answers),
        ..FakeRunner::default()
    };

    let mut events = Vec::new();
    let begun = Instant::now();
    run(&request(Mode::Run, vec![action]), &mut runner, &mut events);

    let took = begun.elapsed();
    let [(step, outcome)] = &finished(&events)[..] else {
        panic!("one step runs: {events:?}");
    };

    assert_eq!(*step, StepId::new(1));
    (outcome.clone(), runner.ran.len() - 1, events, took)
}

#[test]
fn a_service_that_fails_a_moment_after_its_start_fails_the_step() {
    let (outcome, looks, events, _) = start([
        lines(SHOWN),
        with_simple("activating"),
        with_simple("failed"),
    ]);

    assert_failed(outcome);
    assert_eq!(looks, 3);
    assert!(said(
        &events,
        "failed right after the start: qemu-guest-agent.service"
    ));
}

/// `Type=simple` that ended with 0, beside a `oneshot`, a `dbus` service
/// and a socket.
#[test]
fn units_that_ended_well_or_said_they_are_ready_hold_nothing_up() {
    let (outcome, looks, _, took) = start([with_simple("inactive")]);

    assert_eq!(outcome, Outcome::Succeeded);
    assert_eq!(looks, 1);
    assert!(took < Duration::from_millis(100), "{took:?}");
}

#[test]
fn a_service_that_keeps_running_is_started_after_about_a_second() {
    let (outcome, looks, _, took) = start(core::array::from_fn::<_, 10, _>(|_| lines(SHOWN)));

    assert_eq!(outcome, Outcome::Succeeded);
    assert_eq!(looks, 10);
    assert!(took < Duration::from_secs(3), "{took:?}");
}

#[test]
fn the_hint_names_the_journal_of_the_units_manager_on_a_line_of_its_own() {
    for (flags, journal) in [
        (&[][..], "journalctl -b"),
        (&["--user"], "journalctl -b --user"),
    ] {
        let show = Command::new(Program::Systemctl).args(flags.iter().copied());
        let mut runner = FakeRunner {
            queries: VecDeque::from([with_simple("failed")]),
            ..FakeRunner::default()
        };

        let mut events = Vec::new();
        assert_failed(watch(StepId::new(1), &show, &mut runner, &mut events));

        let hint = format!("\r\nThe log says why: {journal} -u qemu-guest-agent.service");
        assert!(said(&events, &hint), "{events:?}");
    }
}
