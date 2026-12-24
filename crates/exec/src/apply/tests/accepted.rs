//! A part whose program answers with an exit code that is no failure:
//! pkill finds no `wpa_supplicant` on an iwd system.

use std::collections::VecDeque;

use toolbox_plan::protocol::{Event, Failure, Mode, Outcome};
use toolbox_plan::{DriverKind, KernelModule, RootAction, StepId};

use super::{FakeRunner, finished, request, run};
use crate::test_support::printed;

/// Python 3.14 in a terminal, crashed with exit code 1, as `script`
/// recorded it.
const TRACEBACK: &str = include_str!("../fixtures/bare-metal/python-traceback");

fn apply(action: RootAction, runner: &mut FakeRunner) -> (bool, Vec<Event>) {
    let mut events = Vec::new();
    let ok = run(&request(Mode::Run, vec![action]), runner, &mut events);

    (ok, events)
}

fn load(runner: &mut FakeRunner) -> (bool, Vec<Event>) {
    apply(
        RootAction::LoadModule {
            module: KernelModule::new("r8169").unwrap(),
            driver: DriverKind::Wireless,
        },
        runner,
    )
}

pub(super) fn exited(code: i32) -> Outcome {
    Outcome::Failed {
        cause: Failure::ExitCode { code },
        cleanup_failed: Vec::new(),
    }
}

#[test]
fn the_accepted_exit_code_ends_the_part_well_and_says_what_it_means() {
    let mut runner = FakeRunner {
        outcomes: VecDeque::from([
            Outcome::Succeeded,
            Outcome::Succeeded,
            Outcome::Succeeded,
            exited(1),
        ]),
        ..FakeRunner::default()
    };

    let (ok, events) = load(&mut runner);

    assert!(ok);
    assert_eq!(
        runner.ran,
        [
            "systemctl stop -- NetworkManager.service",
            "modprobe -- cfg80211",
            "modprobe -- r8169",
            "pkill -x -- wpa_supplicant",
            "always: systemctl start -- NetworkManager.service"
        ]
    );
    assert_eq!(finished(&events), [(StepId::new(1), Outcome::Succeeded)]);
    assert!(
        printed(&events).contains("no wpa_supplicant ran"),
        "{events:?}"
    );
}

#[test]
fn another_exit_code_of_the_same_part_still_fails_the_step() {
    let mut runner = FakeRunner {
        outcomes: VecDeque::from([
            Outcome::Succeeded,
            Outcome::Succeeded,
            Outcome::Succeeded,
            exited(3),
        ]),
        ..FakeRunner::default()
    };

    let (ok, events) = load(&mut runner);

    assert!(!ok);
    assert_eq!(finished(&events), [(StepId::new(1), exited(3))]);
    assert_eq!(printed(&events), "");
}

fn health(printed: Vec<String>) -> (bool, Vec<Event>) {
    let mut runner = FakeRunner {
        outcomes: VecDeque::from([exited(1)]),
        printed: VecDeque::from([printed]),
        ..FakeRunner::default()
    };

    apply(RootAction::GarudaHealthFix, &mut runner)
}

#[test]
fn garuda_healths_findings_end_the_step_well() {
    let (ok, events) = health(vec!["[ERROR] a finding\r\n".to_owned()]);

    assert!(ok);
    assert_eq!(finished(&events), [(StepId::new(1), Outcome::Succeeded)]);
    assert!(printed(&events).contains("found something"), "{events:?}");
}

/// The terminal hands the crash over in two chunks, cut inside the
/// marker, and a report line comes first.
#[test]
fn a_python_crash_with_the_same_exit_code_still_fails_the_step() {
    let (head, tail) = TRACEBACK.split_at(10);
    let (ok, events) = health(vec![
        "[ERROR] a finding\r\n".to_owned(),
        head.to_owned(),
        tail.to_owned(),
    ]);

    assert!(!ok);
    assert_eq!(finished(&events), [(StepId::new(1), exited(1))]);
    assert!(!printed(&events).contains("found something"), "{events:?}");
}
