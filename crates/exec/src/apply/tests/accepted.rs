//! A part whose program answers with an exit code that is no failure:
//! pkill finds no `wpa_supplicant` on an iwd system.

use std::collections::VecDeque;

use toolbox_plan::protocol::{Event, Failure, Mode, Outcome};
use toolbox_plan::{KernelModule, RootAction, StepId};

use super::{FakeRunner, finished, request, run};

fn load(runner: &mut FakeRunner) -> (bool, Vec<Event>) {
    let mut events = Vec::new();
    let ok = run(
        &request(
            Mode::Run,
            vec![RootAction::LoadModule {
                module: KernelModule::new("r8169").unwrap(),
            }],
        ),
        runner,
        &mut events,
    );

    (ok, events)
}

fn exited(code: i32) -> Outcome {
    Outcome::Failed {
        cause: Failure::ExitCode { code },
        cleanup_failed: Vec::new(),
    }
}

fn said(events: &[Event]) -> String {
    events
        .iter()
        .filter_map(|event| match event {
            Event::Output { step: _, data } => Some(data.as_str()),
            Event::Accepted
            | Event::Rejected { reason: _ }
            | Event::Started { step: _ }
            | Event::Waiting { step: _ }
            | Event::Finished {
                step: _,
                outcome: _,
            }
            | Event::Done => None,
        })
        .collect()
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
        said(&events).contains("no wpa_supplicant ran"),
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
    assert_eq!(said(&events), "");
}
