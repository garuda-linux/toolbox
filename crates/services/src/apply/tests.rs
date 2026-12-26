mod beside;
mod budget;
mod built;
mod finish;
mod gates;
mod hold;
mod marked;
mod panic;
mod secrets;
mod session;
mod size;
mod stdin;

use core::time::Duration;
use std::path::Path;
use std::sync::Arc;

use tokio::process::Command as Process;
use tokio::sync::mpsc::unbounded_channel;
use toolbox_core::features::console::StepKind;
use toolbox_plan::protocol::{Event, Failure, Mode, Outcome, encode};
use toolbox_plan::{Area, Plan, PlannedAction, RootAction, StepId, UserAction};
use toolbox_system::pkexec::Refusal;

use super::{
    ApplyCommand, HelperFault, Launcher, Listed, PlanId, Problem, Report, Reporter, serve,
};
use crate::queue::Marked;

const PLAN: PlanId = PlanId::new(1);

struct FakeLauncher {
    script: String,
    mode: Mode,
}

impl Launcher for FakeLauncher {
    fn command(&self) -> Process {
        shell(&self.script)
    }

    fn mode(&self) -> Mode {
        self.mode
    }
}

struct MissingHelper;

impl Launcher for MissingHelper {
    fn command(&self) -> Process {
        Process::new("/nonexistent/garuda-toolbox-helper")
    }

    fn mode(&self) -> Mode {
        Mode::Run
    }
}

fn shell(script: &str) -> Process {
    let mut command = Process::new("sh");
    command.arg("-c").arg(script);
    command
}

fn events_script(events: &[Event]) -> String {
    let lines: String = events.iter().map(|event| encode(event).unwrap()).collect();

    format!("read request; printf '%s' '{lines}'")
}

fn recording_script(record: &Path, lines: usize) -> String {
    let reads = "IFS= read -r line; printf \"%s\\n\" \"$line\" >> \"$0\"; ".repeat(lines);

    format!(
        "sh -c '{reads}' {}; printf '%s' '{}'",
        record.display(),
        encode(&Event::Done).unwrap()
    )
}

fn root_plan() -> Plan {
    Plan::root(RootAction::RefreshKeyring)
}

fn sent(id: PlanId, plan: Plan) -> ApplyCommand {
    ApplyCommand::Run {
        id,
        plan,
        marked: Marked::nothing(),
    }
}

async fn serve_all(launcher: impl Launcher + 'static, commands: Vec<ApplyCommand>) -> Vec<Report> {
    let (sender, mut receiver) = unbounded_channel();
    let (reports, report_queue) = crate::waking::channel(crate::waking::Wake::none());
    let reporter = Reporter::new(reports);

    for command in commands {
        sender.send(command).unwrap();
    }

    drop(sender);
    tokio::time::timeout(
        Duration::from_secs(20),
        serve(&mut receiver, Arc::new(launcher), reporter),
    )
    .await
    .unwrap();

    report_queue.try_iter().collect()
}

async fn run_after(
    mut commands: Vec<ApplyCommand>,
    plan: Plan,
    launcher: impl Launcher + 'static,
) -> Vec<Report> {
    commands.push(sent(PLAN, plan));

    serve_all(launcher, commands).await
}

async fn run(plan: Plan, launcher: impl Launcher + 'static) -> Vec<Report> {
    run_after(Vec::new(), plan, launcher).await
}

fn started() -> Report {
    Report::PlanStarted {
        plan: PLAN,
        steps: vec![Listed {
            id: StepId::new(1),
            commands: vec!["pacman-key --refresh-keys".to_owned()],
            kind: StepKind::Plain,
            label: "Refresh the keyring",
            area: Area::UpdateRepair,
        }],
    }
}

const fn finished(succeeded: bool) -> Report {
    Report::PlanFinished { succeeded }
}

#[tokio::test]
async fn a_failed_root_step_fails_the_plan() {
    let step = StepId::new(1);
    let events = [
        Event::Accepted,
        Event::Finished {
            step,
            outcome: Outcome::Failed {
                cause: Failure::ExitCode { code: 1_i32 },
                cleanup_failed: Vec::new(),
            },
        },
        Event::Done,
    ];

    let launcher = FakeLauncher {
        script: format!("{}; exit 1", events_script(&events)),
        mode: Mode::Run,
    };

    let reports = run(root_plan(), launcher).await;

    assert_eq!(reports.last(), Some(&finished(false)));
}

#[tokio::test]
async fn a_helper_that_dies_mid_plan_is_reported_with_its_end() {
    let events = [
        Event::Accepted,
        Event::Started {
            step: StepId::new(1),
        },
    ];

    let launcher = FakeLauncher {
        script: format!("{}; kill -9 $$", events_script(&events)),
        mode: Mode::Run,
    };

    let reports = run(root_plan(), launcher).await;

    assert!(
        reports.iter().any(|report| matches!(
            report,
            Report::Problem(Problem::HelperFailed(HelperFault::Ended(detail)))
                if detail.contains("signal")
        )),
        "{reports:?}"
    );
}

/// 127 without words is a denial, so this answer needs both the code and
/// the words.
#[tokio::test]
async fn a_pkexec_refusal_is_told_by_its_exit_code_and_words() {
    let launcher = FakeLauncher {
        script: "echo 'Error executing command as another user: No authentication agent found.' >&2; exit 127".to_owned(),
        mode: Mode::Run,
    };

    let reports = run(root_plan(), launcher).await;

    assert_eq!(
        reports,
        [
            started(),
            Report::Problem(Problem::Refused(Refusal::NoAgent)),
            finished(false),
        ]
    );
}

#[tokio::test]
async fn a_pkexec_that_cannot_run_says_why_and_is_no_denial() {
    let launcher = FakeLauncher {
        script: "echo 'pkexec must be setuid root' >&2; exit 127".to_owned(),
        mode: Mode::Run,
    };

    let reports = run(root_plan(), launcher).await;

    assert_eq!(
        reports,
        [
            started(),
            Report::Problem(Problem::HelperFailed(HelperFault::Pkexec(
                "pkexec must be setuid root".to_owned()
            ))),
            finished(false),
        ]
    );
}

#[tokio::test]
async fn user_steps_run_in_the_app_and_skip_in_a_dry_run() {
    let plan = Plan::user(UserAction::UpgradeAur);
    let launcher = FakeLauncher {
        script: "exit 99".to_owned(),
        mode: Mode::DryRun,
    };

    let reports = run(plan, launcher).await;

    assert!(
        reports.contains(&Report::Step(Event::Finished {
            step: StepId::new(1),
            outcome: Outcome::Skipped
        })),
        "{reports:?}"
    );
    assert_eq!(reports.last(), Some(&finished(true)));
}

#[tokio::test]
async fn a_later_segment_does_not_start_after_a_failure() {
    let plan = Plan::new([
        PlannedAction::Root(RootAction::RefreshKeyring),
        PlannedAction::User(UserAction::UpgradeAur),
    ]);

    let launcher = FakeLauncher {
        script: "exit 127".to_owned(),
        mode: Mode::DryRun,
    };

    let reports = run(plan, launcher).await;

    assert!(
        !reports.iter().any(|report| matches!(
            report,
            Report::Step(Event::Started { step }) if *step == StepId::new(2)
        )),
        "{reports:?}"
    );
}

#[tokio::test]
async fn a_helper_that_does_not_start_is_reported_with_the_systems_words() {
    let reports = run(root_plan(), MissingHelper).await;

    assert!(
        reports.iter().any(|report| matches!(
            report,
            Report::Problem(Problem::HelperFailed(HelperFault::Start(detail)))
                if !detail.is_empty()
        )),
        "{reports:?}"
    );
    assert_eq!(reports.last(), Some(&finished(false)));
}
