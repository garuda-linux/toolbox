//! A part whose program ends with 0 when it did not do its work: the
//! audio reset of `garuda-update remote` finds no user, says so and skips
//! the reset.

use std::collections::VecDeque;

use toolbox_plan::protocol::{Event, Failure, Mode, Outcome};
use toolbox_plan::{Questions, RemoteAction, RootAction, StepId};

use super::{FakeRunner, finished, request, run};

/// The script's line as the coordinator's VM run reported it. No capture of
/// the whole output exists yet.
const NO_USER: &str = "Could not detect sudo user.\r\n";

fn reset_audio(printed: Vec<String>) -> (bool, Vec<Event>, FakeRunner) {
    let mut runner = FakeRunner {
        outcomes: VecDeque::from([Outcome::Succeeded]),
        printed: VecDeque::from([printed]),
        ..FakeRunner::default()
    };

    let action = RootAction::GarudaUpdateRemote {
        action: RemoteAction::ResetAudio,
        questions: Questions::Answered,
    };

    let mut events = Vec::new();
    let ok = run(&request(Mode::Run, vec![action]), &mut runner, &mut events);

    (ok, events, runner)
}

#[test]
fn the_scripts_own_words_fail_the_step_that_ended_with_0() {
    let (head, tail) = NO_USER.split_at(12);
    let (ok, events, _) = reset_audio(vec![
        ":: Resetting audio\r\n".to_owned(),
        head.to_owned(),
        tail.to_owned(),
    ]);

    assert!(!ok);
    assert_eq!(
        finished(&events),
        [(
            StepId::new(1),
            Outcome::Failed {
                cause: Failure::Unknown,
                cleanup_failed: Vec::new(),
            }
        )]
    );
}

#[test]
fn a_reset_that_found_its_user_ends_well() {
    let (ok, events, runner) = reset_audio(vec![":: Resetting audio\r\n".to_owned()]);

    assert!(ok);
    assert_eq!(finished(&events), [(StepId::new(1), Outcome::Succeeded)]);
    assert_eq!(
        runner.ran,
        [
            "GARUDA_UPDATE_TOOLBOX=1 PACMAN_NOCONFIRM=1 PKEXEC_UID=<caller> garuda-update remote reset-audio"
        ]
    );
}
