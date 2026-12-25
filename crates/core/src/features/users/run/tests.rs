use super::{PageRun, Retry, RetryStep, RunKind, RunPhase};
use crate::features::PlanEnd;
use crate::test_support::user_name;

fn run(kind: RunKind, user: &str, phase: RunPhase) -> PageRun {
    PageRun::Run {
        kind,
        user: user_name(user),
        phase,
    }
}

fn hopper(phase: RunPhase) -> PageRun {
    run(RunKind::NewAccount, "hopper", phase)
}

fn grace(phase: RunPhase) -> PageRun {
    run(RunKind::Password, "grace", phase)
}

/// The form of `hopper`, past the frame that sent it.
fn retry() -> Retry<&'static str> {
    let sent = Retry::new("form", RunKind::NewAccount, user_name("hopper"));
    step(sent, &PageRun::None)
}

fn step(retry: Retry<&'static str>, run: &PageRun) -> Retry<&'static str> {
    match retry.step(run) {
        RetryStep::Wait(waiting) => waiting,
        RetryStep::Reopen(form) => panic!("reopened {form} at {run:?}"),
        RetryStep::Forget => panic!("dropped at {run:?}"),
    }
}

/// The add-user dialog closes when it sends the account and opens again,
/// without its passwords, when the account could not be added.
#[test]
fn a_failed_run_gives_its_form_back() {
    let sent = step(retry(), &hopper(RunPhase::Sent));

    let started = step(sent, &hopper(RunPhase::Running));

    assert_eq!(
        started.step(&hopper(RunPhase::Failed)),
        RetryStep::Reopen("form")
    );
}

#[test]
fn a_done_run_drops_its_form() {
    let started = step(retry(), &hopper(RunPhase::Running));

    assert_eq!(started.step(&hopper(RunPhase::Done)), RetryStep::Forget);
}

/// Another plan ran, so nothing was added. A run refused as it was sent
/// never shows as sent.
#[test]
fn a_refused_run_gives_its_form_back() {
    let sent = step(retry(), &hopper(RunPhase::Sent));

    assert_eq!(sent.step(&PageRun::None), RetryStep::Reopen("form"));
    assert_eq!(retry().step(&PageRun::None), RetryStep::Reopen("form"));
}

/// In the frame that sends it the page still shows an earlier try.
#[test]
fn an_earlier_outcome_is_not_the_forms() {
    for earlier in [RunPhase::Failed, RunPhase::Done] {
        let sent = Retry::new("form", RunKind::NewAccount, user_name("hopper"));

        assert_eq!(sent.step(&hopper(earlier)), RetryStep::Wait(retry()));
    }
}

#[test]
fn another_run_is_not_the_forms() {
    assert_eq!(
        retry().step(&grace(RunPhase::Failed)),
        RetryStep::Wait(retry())
    );
}

#[test]
fn a_run_ends_in_the_outcome_of_its_plan() {
    let running = || grace(RunPhase::Running);

    assert_eq!(
        running().finished(PlanEnd::Succeeded),
        grace(RunPhase::Done)
    );
    assert_eq!(running().finished(PlanEnd::Failed), grace(RunPhase::Failed));
}

/// Plans run one after the other, so a sent run that another plan's end
/// meets has not started and takes no outcome from it.
#[test]
fn a_sent_run_takes_no_outcome_before_it_started() {
    let sent = || PageRun::sent(RunKind::Password, user_name("grace"));

    assert_eq!(sent().finished(PlanEnd::Succeeded), grace(RunPhase::Sent));
    assert_eq!(
        sent().started().finished(PlanEnd::Succeeded),
        grace(RunPhase::Done)
    );
}

#[test]
fn a_refused_run_names_its_user() {
    assert_eq!(
        grace(RunPhase::Sent).refused(),
        (PageRun::None, Some(user_name("grace")))
    );
    assert_eq!(
        grace(RunPhase::Running).refused(),
        (grace(RunPhase::Running), None)
    );
}

/// Only the run the page started has an outcome to show. A later plan,
/// such as an apply of the queue, leaves the shown outcome alone.
#[test]
fn only_a_running_run_takes_an_outcome() {
    assert_eq!(
        PageRun::default().finished(PlanEnd::Succeeded),
        PageRun::None
    );
    assert_eq!(
        grace(RunPhase::Running)
            .finished(PlanEnd::Succeeded)
            .finished(PlanEnd::Failed),
        grace(RunPhase::Done)
    );
}

#[test]
fn a_later_plan_takes_the_outcome_away() {
    for phase in [RunPhase::Done, RunPhase::Failed] {
        assert_eq!(grace(phase).started(), PageRun::None, "{phase:?}");
    }

    assert_eq!(grace(RunPhase::Sent).started(), grace(RunPhase::Running));
}
