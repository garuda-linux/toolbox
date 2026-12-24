use super::{Compared, NEW, OLD, Phase, Work, changed, code, copy, editing};
use crate::features::PlanEnd;

#[test]
fn an_editor_the_user_stopped_is_no_failure() {
    let mut session = editing();

    session.plan_finished(PlanEnd::Stopped);
    assert_eq!(
        session.compared(Ok(Compared::Unchanged)),
        Some(Work::RemoveCopy(copy()))
    );
    assert_eq!(session.phase(), Phase::Unchanged);
    assert_eq!(code(&session), "");

    let mut saved_then_stopped = editing();

    saved_then_stopped.plan_finished(PlanEnd::Stopped);
    assert_eq!(saved_then_stopped.compared(Ok(changed(OLD, NEW))), None);
    assert_eq!(saved_then_stopped.phase(), Phase::Review);
}
