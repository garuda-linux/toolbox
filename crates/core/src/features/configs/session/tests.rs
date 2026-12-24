mod home;
mod link;
mod problem;
mod stopped;

use toolbox_plan::{ConfigFilePath, ConfigText, ConfigWrite, EditCopy, Editor, WritableConfigPath};

use super::{Changes, Compared, EditWrite, Edited, Fetched, Phase, Problem, Run, Session, Work};
use crate::features::PlanEnd;
use crate::features::configs::session::ProblemCode::{CopyFailed, Dismissed};
use crate::features::configs::{Diff, Refusal};

const OLD: &str = "a = 1\n";
const NEW: &str = "a = 2\n";

fn path() -> WritableConfigPath {
    writable("/etc/fstab")
}

fn writable(path: &str) -> WritableConfigPath {
    WritableConfigPath::try_from(ConfigFilePath::new(path).unwrap()).unwrap()
}

fn copy() -> EditCopy {
    EditCopy::new("/run/user/1000/garuda-toolbox/edit/7-a/fstab").unwrap()
}

fn text(content: &str) -> ConfigText {
    ConfigText::new(content).unwrap()
}

fn fetched() -> Fetched {
    Fetched {
        editor: Editor::Micro,
        copy: copy(),
        original: text(OLD),
        target: path().into(),
    }
}

fn changed(original: &str, edited: &str) -> Compared {
    Compared::Changed(Changes {
        original: text(original),
        edited: text(edited),
        rows: Diff::new(original, edited).rows(),
        added: 1,
        removed: 1,
    })
}

fn editing() -> Session {
    let mut session = Session::default();

    assert_eq!(session.start(path()), Ok(Work::Fetch(path().into())));
    assert_eq!(
        session.fetched(Ok(fetched())),
        Some(Work::RunEditor(Editor::Micro, copy()))
    );
    assert_eq!(session.plan_started(), None);
    assert!(matches!(session, Session::Editing(_, Run::Running)));
    session
}

fn reviewing() -> Session {
    let mut session = editing();

    assert_eq!(
        session.plan_finished(PlanEnd::Succeeded),
        Some(Work::Compare(copy(), text(OLD)))
    );
    assert_eq!(session.compared(Ok(changed(OLD, NEW))), None);
    assert_eq!(session.phase(), Phase::Review);
    session
}

fn code(session: &Session) -> &'static str {
    let (Session::Review(_, Some(problem)) | Session::Failed(_, problem)) = session else {
        return "";
    };

    problem.code.into()
}

fn in_review(session: &Session) -> &Edited {
    let Session::Review(edited, _) = session else {
        panic!("no review: {session:?}");
    };

    edited
}

#[test]
fn an_edit_goes_from_reading_to_saved() {
    let mut session = reviewing();
    let Edited { edit, changes } = in_review(&session);

    assert_eq!(edit.path, path().into());
    assert_eq!(edit.target, path().into());
    assert_eq!(edit.editor, Editor::Micro);
    assert_eq!((changes.added, changes.removed), (1, 1));

    assert_eq!(
        session.apply(),
        Some(Work::Write(EditWrite::Root(ConfigWrite::new(
            path(),
            text(NEW),
            text(OLD).fingerprint(),
        ))))
    );
    assert!(matches!(session, Session::Writing(_, Run::Starting)));
    assert_eq!(session.plan_started(), None);
    assert_eq!(
        session.plan_finished(PlanEnd::Succeeded),
        Some(Work::RemoveCopy(copy()))
    );
    assert_eq!(
        session,
        Session::Saved {
            path: path().into(),
            backup: "/var/lib/garuda-toolbox/backups/etc/fstab".to_owned(),
        }
    );

    session.dismiss();
    assert_eq!(session, Session::default());
}

#[test]
fn one_edit_at_a_time() {
    let mut reading = Session::default();

    reading.start(path()).unwrap();
    assert_eq!(reading.start(path()), Err(Refusal::Busy));
    assert_eq!(editing().start(path()), Err(Refusal::Busy));
    let other = writable("/etc/hosts");
    assert_eq!(reviewing().start(other), Err(Refusal::Busy));

    let mut saved = reviewing();

    saved.apply();
    saved.plan_started();
    saved.plan_finished(PlanEnd::Succeeded);
    saved.start(path()).unwrap();
    assert_eq!(saved.phase(), Phase::Reading);
}

#[test]
fn a_failed_read_ends_the_edit_with_its_reason() {
    let mut session = Session::default();

    session.start(path()).unwrap();
    assert_eq!(session.fetched(Err(Problem::of(Dismissed))), None);
    assert_eq!(session.phase(), Phase::Failed);
    assert_eq!(code(&session), "dismissed");

    session.dismiss();
    assert_eq!(session.phase(), Phase::Idle);
}

#[test]
fn an_unchanged_copy_is_removed_and_said() {
    let mut session = editing();

    session.plan_finished(PlanEnd::Succeeded);
    assert_eq!(
        session.compared(Ok(Compared::Unchanged)),
        Some(Work::RemoveCopy(copy()))
    );
    assert_eq!(session.phase(), Phase::Unchanged);
}

#[test]
fn an_editor_that_failed_without_a_change_is_a_failure() {
    let mut session = editing();

    session.plan_finished(PlanEnd::Failed);
    assert_eq!(
        session.compared(Ok(Compared::Unchanged)),
        Some(Work::RemoveCopy(copy()))
    );
    assert_eq!(session.phase(), Phase::Failed);
    assert_eq!(code(&session), "editor-failed");

    let mut saved_then_crashed = editing();

    saved_then_crashed.plan_finished(PlanEnd::Failed);
    assert_eq!(saved_then_crashed.compared(Ok(changed(OLD, NEW))), None);
    assert_eq!(saved_then_crashed.phase(), Phase::Review);
}

#[test]
fn a_copy_that_cannot_be_read_ends_the_edit() {
    let mut session = editing();

    session.plan_finished(PlanEnd::Succeeded);
    assert_eq!(
        session.compared(Err(Problem::new(CopyFailed, "no such file"))),
        Some(Work::RemoveCopy(copy()))
    );
    assert_eq!(session.phase(), Phase::Failed);
    assert_eq!(code(&session), "copy-failed");
}

/// The other plan's end must never count as this edit's: that would
/// remove the copy of an edit that was not written.
#[test]
fn a_refused_plan_is_not_mistaken_for_a_finished_one() {
    let mut session = reviewing();

    session.apply().unwrap();
    assert!(matches!(session, Session::Writing(_, Run::Starting)));
    assert_eq!(
        session.plan_finished(PlanEnd::Succeeded),
        None,
        "another plan ended"
    );
    assert!(matches!(session, Session::Writing(_, Run::Starting)));
    assert_eq!(session.plan_refused(), None);
    assert_eq!(session.phase(), Phase::Review);
    assert_eq!(code(&session), "busy");
    assert_eq!(
        session.plan_finished(PlanEnd::Succeeded),
        None,
        "the other plan ended"
    );
    assert_eq!(in_review(&session).changes.edited, text(NEW));

    let mut first = Session::default();

    first.start(path()).unwrap();
    first.fetched(Ok(fetched()));
    assert_eq!(first.plan_refused(), Some(Work::RemoveCopy(copy())));
    assert_eq!(first.phase(), Phase::Failed);
    assert_eq!(code(&first), "busy");
}

#[test]
fn a_failed_write_keeps_the_edit_for_another_try() {
    let mut session = reviewing();

    session.apply();
    session.plan_started();
    assert_eq!(session.plan_finished(PlanEnd::Failed), None);
    assert_eq!(session.phase(), Phase::Review);
    assert_eq!(code(&session), "write-failed");
    assert_eq!(in_review(&session).changes.edited, text(NEW));

    assert_eq!(
        session.reread(),
        Some(Work::Reread(path().into(), text(NEW)))
    );
    assert_eq!(session.phase(), Phase::Rereading);
    assert_eq!(session.compared(Ok(changed("a = 9\n", NEW))), None);
    assert_eq!(code(&session), "");
    assert_eq!(
        session.apply(),
        Some(Work::Write(EditWrite::Root(ConfigWrite::new(
            path(),
            text(NEW),
            text("a = 9\n").fingerprint(),
        ))))
    );
}

#[test]
fn a_file_that_cannot_be_read_again_keeps_the_edit() {
    let mut session = reviewing();

    session.reread().unwrap();
    assert_eq!(session.compared(Err(Problem::of(Dismissed))), None);
    assert_eq!(session.phase(), Phase::Review);
    assert_eq!(code(&session), "dismissed");
    assert_eq!(in_review(&session).changes.edited, text(NEW));
}

#[test]
fn editing_the_reviewed_file_again_opens_the_same_copy() {
    let mut session = reviewing();

    assert_eq!(
        session.start(path()),
        Ok(Work::RunEditor(Editor::Micro, copy()))
    );
    assert!(matches!(session, Session::Editing(_, Run::Starting)));
    session.plan_started();
    assert_eq!(
        session.plan_finished(PlanEnd::Succeeded),
        Some(Work::Compare(copy(), text(OLD)))
    );

    assert_eq!(
        session.compared(Ok(Compared::Unchanged)),
        Some(Work::RemoveCopy(copy()))
    );
    assert_eq!(session.phase(), Phase::Unchanged);
}

#[test]
fn discarding_a_review_removes_the_copy() {
    let mut session = reviewing();

    assert_eq!(session.discard(), Some(Work::RemoveCopy(copy())));
    assert_eq!(session, Session::default());
}

#[test]
fn giving_up_while_the_editor_runs_stops_it_then_removes_the_copy() {
    let mut session = editing();

    assert_eq!(session.discard(), Some(Work::Cancel));
    assert!(matches!(&session, Session::Editing(editing, Run::Running) if editing.cancelled));
    assert_eq!(
        session.plan_finished(PlanEnd::Failed),
        Some(Work::RemoveCopy(copy()))
    );
    assert_eq!(session, Session::default());
}

/// Before the plan started a cancel could hit another page's plan, so it
/// waits until this edit's own plan runs.
#[test]
fn giving_up_before_the_editor_started_cancels_only_its_own_plan() {
    let mut session = Session::default();

    session.start(path()).unwrap();
    session.fetched(Ok(fetched()));
    assert_eq!(session.discard(), None);
    assert_eq!(session.plan_started(), Some(Work::Cancel));
    assert_eq!(
        session.plan_finished(PlanEnd::Failed),
        Some(Work::RemoveCopy(copy()))
    );
    assert_eq!(session, Session::default());

    let mut refused = Session::default();

    refused.start(path()).unwrap();
    refused.fetched(Ok(fetched()));
    refused.discard();
    assert_eq!(refused.plan_refused(), Some(Work::RemoveCopy(copy())));
    assert_eq!(refused, Session::default());
}

#[test]
fn nothing_is_discarded_while_a_write_runs_and_late_notes_do_nothing() {
    let mut session = reviewing();

    session.apply();
    session.plan_started();
    assert_eq!(session.discard(), None);
    assert!(matches!(session, Session::Writing(_, Run::Running)));

    let mut idle = Session::default();

    assert_eq!(idle.plan_started(), None);
    assert_eq!(idle.plan_refused(), None);
    assert_eq!(idle.plan_finished(PlanEnd::Succeeded), None);
    assert_eq!(idle.compared(Ok(Compared::Unchanged)), None);
    assert_eq!(idle.apply(), None);
    assert_eq!(idle.reread(), None);
    assert_eq!(idle.discard(), None);
    assert_eq!(
        idle.fetched(Ok(fetched())),
        Some(Work::RemoveCopy(copy())),
        "a copy nobody waits for must not stay"
    );
    assert_eq!(idle, Session::default());
}
