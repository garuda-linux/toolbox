mod locked;

use core::time::Duration;

use toolbox_core::features::console::StepKind;
use toolbox_core::testing::features::packages::mirror::PACMAN_404_STDOUT;
use toolbox_plan::protocol::{Event, Failure, Outcome};
use toolbox_plan::{
    Area, PackageName, Plan, PlannedAction, RootAction, ShellPath, StepId, TargetList, UserAction,
    UserName,
};
use toolbox_services::apply::{HelperFault, Listed, PlanId, Problem, Report};
use toolbox_system::pkexec::Refusal;

use super::{Events, error, needs_typing, planned};
use crate::testing::ticking;

const PLAN: PlanId = PlanId::new(1);

fn listed(number: u32, command: &str) -> Listed {
    Listed {
        id: StepId::new(number),
        commands: vec![command.to_owned()],
        kind: StepKind::Plain,
        label: "",
        area: Area::Packages,
    }
}

fn lines(reports: &[Report]) -> String {
    let mut events = Events::new(ticking(Duration::from_millis(4_200)));
    reports.iter().map(|report| events.report(report)).collect()
}

fn two_steps() -> Report {
    Report::PlanStarted {
        plan: PLAN,
        steps: vec![
            listed(1, "pacman-key --refresh-keys"),
            listed(2, "systemctl restart -- sshd.service"),
        ],
    }
}

fn step(id: u32, event: impl FnOnce(StepId) -> Event) -> Report {
    Report::Step(event(StepId::new(id)))
}

#[test]
fn the_plan_is_one_line_with_every_step() {
    let plan = Plan::new([
        PlannedAction::Root(RootAction::RefreshKeyring),
        PlannedAction::User(UserAction::GarudaHealth),
    ]);

    let line = planned(&plan);

    assert!(
        line.starts_with(r#"{"schema":1,"event":"plan","steps":[{"step":1,"command":["pacman-key"#),
        "{line}"
    );
    assert!(line.contains(r#"},{"step":2,"command":["#), "{line}");
    assert!(line.ends_with("]}]}\n"), "{line}");
    assert_eq!(line.lines().count(), 1, "{line}");
}

#[test]
fn each_part_of_a_step_is_its_own_string() {
    let plan = Plan::new([PlannedAction::Root(RootAction::SetShell {
        user: UserName::new("ada").unwrap(),
        shell: ShellPath::new("/usr/bin/fish").unwrap(),
    })]);

    assert_eq!(
        planned(&plan),
        concat!(
            r#"{"schema":1,"event":"plan","steps":[{"step":1,"command":["#,
            r#""check that ada is an ordinary account (id 1000 to 60000)","#,
            r#""check that /usr/bin/fish is listed in /etc/shells","#,
            r#""chsh -s /usr/bin/fish -- ada"]}]}"#,
            "\n"
        )
    );
}

#[test]
fn an_empty_plan_has_no_steps() {
    assert_eq!(
        planned(&Plan::new([])),
        "{\"schema\":1,\"event\":\"plan\",\"steps\":[]}\n"
    );
}

#[test]
fn a_run_is_started_output_finished_and_done() {
    let text = lines(&[
        two_steps(),
        step(2, |step| Event::Started { step }),
        step(2, |step| Event::Output {
            step,
            data: "one\ntw".to_owned(),
        }),
        step(2, |step| Event::Output {
            step,
            data: "o\r\nthree".to_owned(),
        }),
        step(2, |step| Event::Finished {
            step,
            outcome: Outcome::Succeeded,
        }),
        finished(true),
    ]);

    assert_eq!(
        text,
        concat!(
            r#"{"schema":1,"event":"started","step":2,"of":2,"command":["systemctl restart -- sshd.service"]}"#,
            "\n",
            r#"{"schema":1,"event":"output","step":2,"line":"one"}"#,
            "\n",
            r#"{"schema":1,"event":"output","step":2,"line":"two"}"#,
            "\n",
            r#"{"schema":1,"event":"output","step":2,"line":"three"}"#,
            "\n",
            r#"{"schema":1,"event":"finished","step":2,"outcome":"done","seconds":4.2}"#,
            "\n",
            r#"{"schema":1,"event":"done","ok":true}"#,
            "\n",
        )
    );
}

#[test]
fn every_outcome_has_its_word() {
    for (outcome, word) in [
        (
            Outcome::Failed {
                cause: Failure::ExitCode { code: 1_i32 },
                cleanup_failed: Vec::new(),
            },
            "failed",
        ),
        (Outcome::Cancelled, "cancelled"),
        (Outcome::Skipped, "skipped"),
    ] {
        let text = lines(&[
            two_steps(),
            step(1, |step| Event::Started { step }),
            step(1, |step| Event::Finished { step, outcome }),
        ]);

        let wanted = format!(
            r#"{{"schema":1,"event":"finished","step":1,"outcome":"{word}","seconds":4.2}}"#
        );

        assert!(text.contains(&wanted), "{text}");
    }
}

#[test]
fn a_step_that_never_started_took_no_time() {
    let text = lines(&[
        two_steps(),
        step(1, |step| Event::Finished {
            step,
            outcome: Outcome::Skipped,
        }),
    ]);

    assert_eq!(
        text,
        "{\"schema\":1,\"event\":\"finished\",\"step\":1,\"outcome\":\"skipped\",\"seconds\":0.0}\n"
    );
}

#[test]
fn a_helper_failure_carries_the_program_text_without_verbose() {
    let text = lines(&[
        Report::Problem(Problem::HelperFailed(HelperFault::Start(
            "pkexec: not found\n".to_owned(),
        ))),
        finished(false),
    ]);

    assert_eq!(
        text,
        concat!(
            r#"{"schema":1,"event":"error","message":"the helper did not start","detail":"pkexec: not found\n"}"#,
            "\n",
            r#"{"schema":1,"event":"error","message":"the change did not finish"}"#,
            "\n",
            r#"{"schema":1,"event":"done","ok":false}"#,
            "\n",
        )
    );
}

/// The helper died mid-step, so no `finished` line comes. The line the
/// step printed last is still an `output` line.
#[test]
fn the_last_line_of_a_step_the_helper_left_shows() {
    let text = lines(&[
        two_steps(),
        step(1, |step| Event::Started { step }),
        step(1, |step| Event::Output {
            step,
            data: "==> Updating keys".to_owned(),
        }),
        Report::Problem(Problem::HelperFailed(HelperFault::Ended(String::new()))),
        finished(false),
    ]);

    assert!(
        text.contains(concat!(
            r#"{"schema":1,"event":"output","step":1,"line":"==> Updating keys"}"#,
            "\n",
            r#"{"schema":1,"event":"error","message":"#,
        )),
        "{text}"
    );
}

#[test]
fn a_refusal_names_what_helps() {
    let text = lines(&[Report::Problem(Problem::Refused(Refusal::Dismissed))]);

    assert_eq!(
        text,
        concat!(
            r#"{"schema":1,"event":"error","message":"not carried out: the password dialog was closed","#,
            r#""hint":"run it again and enter your password"}"#,
            "\n",
        )
    );
}

#[test]
fn a_rejected_request_and_a_busy_service_are_errors() {
    let text = lines(&[
        step(0, |_| Event::Rejected {
            reason: "unknown action".to_owned(),
        }),
        Report::Busy { plan: PLAN },
    ]);

    assert_eq!(
        text,
        concat!(
            r#"{"schema":1,"event":"error","message":"the helper refused the change","detail":"unknown action"}"#,
            "\n",
            r#"{"schema":1,"event":"error","message":"another change is still running"}"#,
            "\n",
        )
    );
}

#[test]
fn an_error_line_splits_off_its_hint() {
    assert_eq!(
        error("no unit sshd\ndid you mean `sshd.service`?", None),
        concat!(
            r#"{"schema":1,"event":"error","message":"no unit sshd","hint":"did you mean `sshd.service`?"}"#,
            "\n"
        )
    );
}

#[test]
fn paru_needs_typing_and_a_root_step_does_not() {
    assert!(needs_typing(&PlannedAction::User(UserAction::UpgradeAur)));
    assert!(needs_typing(&PlannedAction::User(UserAction::InstallAur {
        packages: TargetList::one(PackageName::new("yay-bin").unwrap()),
    })));
    assert!(!needs_typing(&PlannedAction::User(
        UserAction::GarudaHealth
    )));
    assert!(!needs_typing(&PlannedAction::Root(
        RootAction::RefreshKeyring
    )));
}

const fn finished(succeeded: bool) -> Report {
    Report::PlanFinished { succeeded }
}

/// Text mode ends a failed run with `error: the change did not finish`,
/// a stopped one with `Cancelled` and no error.
#[test]
fn a_run_that_did_not_finish_says_so_before_done() {
    assert_eq!(
        lines(&[two_steps(), finished(false)]),
        concat!(
            r#"{"schema":1,"event":"error","message":"the change did not finish"}"#,
            "\n",
            r#"{"schema":1,"event":"done","ok":false}"#,
            "\n",
        )
    );

    let mut events = Events::new(ticking(Duration::ZERO));
    events.stop();
    assert_eq!(
        events.report(&finished(false)),
        "{\"schema\":1,\"event\":\"done\",\"ok\":false}\n"
    );
}

#[test]
fn an_output_line_holds_no_escape_and_no_redraw() {
    let text = lines(&[
        two_steps(),
        step(1, |step| Event::Started { step }),
        step(1, |step| Event::Output {
            step,
            data: PACMAN_404_STDOUT.to_owned(),
        }),
        step(1, |step| Event::Finished {
            step,
            outcome: Outcome::Succeeded,
        }),
    ]);

    let output: Vec<serde_json::Value> = text
        .lines()
        .skip(1)
        .map(|line| serde_json::from_str(line).unwrap())
        .collect();

    let said: Vec<&str> = output
        .iter()
        .filter_map(|line| line["line"].as_str())
        .collect();

    for line in &said {
        assert!(!line.contains(['\u{1b}', '\r']), "{line:?}");
    }

    assert_eq!(said.first(), Some(&"resolving dependencies..."));
    assert!(
        said.contains(&"error: failed to commit transaction (failed to retrieve some files)"),
        "{said:#?}"
    );
}

#[test]
fn a_helper_that_waits_for_another_is_a_warning() {
    assert_eq!(
        lines(&[Report::Step(Event::OthersRun)]),
        concat!(
            r#"{"schema":1,"event":"warning","message":"waiting for other changes, in the window or another terminal"}"#,
            "\n"
        )
    );
}
