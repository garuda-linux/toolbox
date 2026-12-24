use toolbox_plan::protocol::Mode;

use super::{FakeLauncher, recording_script, root_plan, serve_all};
use crate::apply::{ApplyCommand, PlanId, Report};

/// The command line's first Ctrl+C reaches the helper as its own answer,
/// so the running step can end on its own.
#[tokio::test]
async fn a_finish_during_a_run_reaches_the_helper() {
    let dir = tempfile::tempdir().unwrap();
    let record = dir.path().join("stdin");
    let launcher = FakeLauncher {
        script: recording_script(&record, 2),
        mode: Mode::DryRun,
    };

    serve_all(
        launcher,
        vec![
            ApplyCommand::Run {
                id: PlanId::new(1),
                plan: root_plan(),
            },
            ApplyCommand::Finish,
        ],
    )
    .await;

    let sent = std::fs::read_to_string(&record).unwrap();

    assert_eq!(sent.lines().nth(1), Some("{\"type\":\"finish\"}"));
}

/// The helper waits for the Finish after the second plan, so that plan
/// arrives while the first runs.
#[tokio::test]
async fn a_plan_sent_during_a_run_is_refused_under_its_own_id() {
    let dir = tempfile::tempdir().unwrap();
    let launcher = FakeLauncher {
        script: recording_script(&dir.path().join("stdin"), 2),
        mode: Mode::DryRun,
    };

    let reports = serve_all(
        launcher,
        vec![
            ApplyCommand::Run {
                id: PlanId::new(1),
                plan: root_plan(),
            },
            ApplyCommand::Run {
                id: PlanId::new(2),
                plan: root_plan(),
            },
            ApplyCommand::Finish,
        ],
    )
    .await;

    let ids: Vec<_> = reports
        .iter()
        .filter_map(|report| match report {
            Report::PlanStarted { plan, steps: _ } => Some(("started", Some(*plan))),
            Report::Busy { plan } => Some(("refused", Some(*plan))),
            Report::PlanFinished { succeeded: _ } => Some(("finished", None)),
            Report::Step(_)
            | Report::Problem(_)
            | Report::OthersEnded
            | Report::CutOff
            | Report::CancelWaits => None,
        })
        .collect();

    assert_eq!(
        ids,
        [
            ("started", Some(PlanId::new(1))),
            ("refused", Some(PlanId::new(2))),
            ("finished", None),
        ]
    );
}

/// While pkexec asks no step runs, so there is nothing to wait for. The
/// stand-in says nothing and would sleep past the limit of `serve_all`.
#[tokio::test]
async fn a_finish_at_the_password_question_ends_the_question() {
    let launcher = FakeLauncher {
        script: "exec sleep 60".to_owned(),
        mode: Mode::Run,
    };

    let reports = serve_all(
        launcher,
        vec![
            ApplyCommand::Run {
                id: PlanId::new(1),
                plan: root_plan(),
            },
            ApplyCommand::Finish,
        ],
    )
    .await;

    assert!(
        !reports
            .iter()
            .any(|report| matches!(report, Report::Step(_)))
    );
    assert_eq!(
        reports.last(),
        Some(&Report::PlanFinished { succeeded: false })
    );
}
