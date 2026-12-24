use toolbox_plan::protocol::{Event, Mode, Outcome};
use toolbox_plan::{BuildRun, InstallReason, PackageName, RootAction, StepId, TargetList};

use super::{FakeRunner, finished, request, run};

/// The command line's first Ctrl+C: the running step ends on its own, the
/// next one is reported cancelled without a start, so the plan does not
/// look finished and the step shows as not run.
#[test]
fn a_finish_lets_the_running_step_end_and_cancels_the_next_unrun() {
    let mut runner = FakeRunner {
        finish_after: Some(1),
        ..FakeRunner::default()
    };

    let mut events = Vec::new();

    let ok = run(
        &request(
            Mode::Run,
            vec![RootAction::RefreshKeyring, RootAction::CleanPackageCache],
        ),
        &mut runner,
        &mut events,
    );

    assert!(!ok);
    assert_eq!(runner.ran, ["pacman-key --refresh-keys"]);
    assert_eq!(
        finished(&events),
        [
            (StepId::new(1), Outcome::Succeeded),
            (StepId::new(2), Outcome::Cancelled),
        ]
    );
    assert!(!events.contains(&Event::Started {
        step: StepId::new(2)
    }));
    assert_eq!(events.last(), Some(&Event::Done));
}

/// A finish asked for before anything ran, such as during the password
/// dialog, runs nothing.
#[test]
fn a_finish_before_the_first_step_runs_nothing() {
    let mut runner = FakeRunner {
        finish_after: Some(0),
        ..FakeRunner::default()
    };

    let mut events = Vec::new();

    let ok = run(
        &request(Mode::Run, vec![RootAction::RefreshKeyring]),
        &mut runner,
        &mut events,
    );

    assert!(!ok);
    assert_eq!(runner.ran, Vec::<String>::new());
    assert_eq!(finished(&events), [(StepId::new(1), Outcome::Cancelled)]);
}

fn packages(name: &str) -> TargetList<PackageName> {
    TargetList::one(PackageName::new(name).unwrap())
}

/// Between the two neither package is installed.
#[test]
fn a_finish_during_the_removal_of_a_swap_still_installs_the_other_package() {
    let mut runner = FakeRunner {
        finish_after: Some(1),
        ..FakeRunner::default()
    };

    let mut events = Vec::new();

    let ok = run(
        &request(
            Mode::Run,
            vec![
                RootAction::RemovePackages {
                    packages: packages("jack2"),
                },
                RootAction::InstallPackages {
                    packages: packages("pipewire-jack"),
                },
                RootAction::CleanPackageCache,
            ],
        ),
        &mut runner,
        &mut events,
    );

    assert!(!ok);
    assert_eq!(
        runner.ran,
        [
            "query: pacman -Rs --print --print-format '%n' -- jack2",
            "always: pacman -Rns --noconfirm -- jack2",
            "always: pacman -S --needed --noconfirm -- pipewire-jack",
        ],
        "a cancel stops neither program"
    );
    assert_eq!(
        finished(&events),
        [
            (StepId::new(1), Outcome::Succeeded),
            (StepId::new(2), Outcome::Succeeded),
            (StepId::new(3), Outcome::Cancelled),
        ]
    );
}

#[test]
fn a_finish_before_a_swap_keeps_the_old_package() {
    let mut runner = FakeRunner {
        finish_after: Some(1),
        ..FakeRunner::default()
    };

    run(
        &request(
            Mode::Run,
            vec![
                RootAction::RefreshKeyring,
                RootAction::RemovePackages {
                    packages: packages("jack2"),
                },
                RootAction::InstallPackages {
                    packages: packages("pipewire-jack"),
                },
            ],
        ),
        &mut runner,
        &mut Vec::new(),
    );

    assert_eq!(runner.ran, ["pacman-key --refresh-keys"]);
}

#[test]
fn a_removal_without_an_install_behind_it_can_be_stopped() {
    let mut runner = FakeRunner::default();

    run(
        &request(
            Mode::Run,
            vec![
                RootAction::RemovePackages {
                    packages: packages("jack2"),
                },
                RootAction::CleanPackageCache,
            ],
        ),
        &mut runner,
        &mut Vec::new(),
    );

    assert!(
        !runner.ran.iter().any(|line| line.starts_with("always")),
        "{:?}",
        runner.ran
    );
}

/// The install then fails, as nothing was built here.
#[test]
fn a_finish_after_making_room_for_a_build_still_starts_its_install() {
    let mut runner = FakeRunner {
        finish_after: Some(1),
        ..FakeRunner::default()
    };

    let mut events = Vec::new();
    run(
        &request(
            Mode::Run,
            vec![
                RootAction::MakeRoom {
                    packages: packages("paru"),
                },
                RootAction::InstallBuilt {
                    run: BuildRun::new("1a2b").unwrap(),
                    packages: packages("paru-bin"),
                    reason: InstallReason::Explicit,
                },
            ],
        ),
        &mut runner,
        &mut events,
    );

    assert_eq!(runner.ran, ["always: pacman -Rn --noconfirm -- paru"]);
    assert!(events.contains(&Event::Started {
        step: StepId::new(2)
    }));
}
