use super::super::LOCK_HINT;
use super::*;

#[test]
fn a_locked_database_hints_at_the_task_that_removes_the_lock() {
    let text = lines(&[
        two_steps(),
        step(1, |step| Event::Started { step }),
        step(1, |step| Event::Output {
            step,
            data: include_str!("../../show/fixtures/host/pacman-locked.pty").to_owned(),
        }),
        step(1, |step| Event::Finished {
            step,
            outcome: Outcome::Failed {
                cause: Failure::ExitCode { code: 1_i32 },
                cleanup_failed: Vec::new(),
            },
        }),
        Report::PlanFinished { succeeded: false },
    ]);

    let error = text
        .lines()
        .find(|line| line.contains("\"error\""))
        .unwrap();

    let error: serde_json::Value = serde_json::from_str(error).unwrap();

    assert_eq!(error["message"], "the change did not finish");
    assert_eq!(error["hint"], LOCK_HINT);
}
