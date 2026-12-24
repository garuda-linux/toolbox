use std::sync::Arc;

use super::super::{Phase, Problem, ProblemCode, Session};
use super::{copy, editing};
use crate::features::PlanEnd;

/// An error of the system keeps its own type and shows as its text, as
/// the words a program printed do.
#[test]
fn a_problem_shows_its_words_or_else_the_text_of_its_cause() {
    let cause = Arc::new(std::io::Error::other("no space left"));
    let caused = Problem::caused_by(ProblemCode::CopyFailed, cause);
    let worded = Problem::new(ProblemCode::HelperEnded, "no key");
    let bare = Problem::of(ProblemCode::Cancelled);

    assert_eq!(caused.detail(), "no space left");
    assert!(caused.source.is_some());
    assert_eq!(worded.detail(), "no key");
    assert_eq!(bare.detail(), "");
}

/// A cause has no equality of its own, so two problems compare by what
/// they show.
#[test]
fn problems_with_causes_compare_by_their_code_and_text() {
    let one = Problem::caused_by(
        ProblemCode::ReadFailed,
        Arc::new(std::io::Error::other("gone")),
    );

    let same = Problem::caused_by(
        ProblemCode::ReadFailed,
        Arc::new(std::io::Error::other("gone")),
    );

    let other = Problem::caused_by(
        ProblemCode::ReadFailed,
        Arc::new(std::io::Error::other("lost")),
    );

    assert_eq!(one, same);
    assert_ne!(one, other);
}

#[test]
fn an_edit_no_review_can_show_keeps_its_copy() {
    for problem in [
        ProblemCode::EditNotText,
        ProblemCode::EditTooLarge,
        ProblemCode::EditUnread,
    ] {
        let mut session = editing();

        session.plan_finished(PlanEnd::Succeeded);
        assert_eq!(
            session.compared(Err(Problem::new(problem, copy().as_str()))),
            None
        );
        assert_eq!(session.phase(), Phase::Failed);

        session.dismiss();
        assert_eq!(session, Session::default());
    }
}
