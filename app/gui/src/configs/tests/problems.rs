//! The problems a read of a file ends with, as codes the window words.

use toolbox_core::features::configs::session::ProblemCode;
use toolbox_system::ReadProblem;
use toolbox_system::pkexec::HelperError;

use crate::configs::jobs::{problem_of, stopped};

/// The helper's sentence is a code the window words, and only the words the
/// helper printed stay as the detail.
#[test]
fn a_helper_failure_names_its_cause_and_keeps_the_helpers_words() {
    let ended = problem_of(ReadProblem::Failed(HelperError::Ended {
        code: Some(3_i32),
        words: "no key".to_owned(),
    }));

    let timed_out = problem_of(ReadProblem::Failed(HelperError::TimedOut));

    assert_eq!(
        [
            (ended.code, ended.detail().as_ref()),
            (timed_out.code, timed_out.detail().as_ref())
        ],
        [
            (ProblemCode::HelperEnded, "no key"),
            (ProblemCode::HelperTimedOut, "")
        ]
    );
}

#[test]
fn a_cancelled_read_and_a_stopped_worker_bring_no_english_detail() {
    let cancelled = problem_of(ReadProblem::Cancelled);
    let worker = stopped();

    assert_eq!(
        [
            (cancelled.code, cancelled.detail().as_ref()),
            (worker.code, worker.detail().as_ref())
        ],
        [(ProblemCode::Cancelled, ""), (ProblemCode::Failed, "")]
    );
}
