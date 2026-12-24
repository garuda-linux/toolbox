use core::sync::atomic::{AtomicBool, Ordering};
use core::time::Duration;
use std::sync::Arc;
use std::thread;

use toolbox_cli::Exit;
use toolbox_cli::args::Confirm;
use toolbox_cli::confirm::Prompt;
use toolbox_plan::protocol::{Event, Outcome, encode};
use toolbox_plan::{Plan, PlannedAction, RootAction, StepId};

use super::{Script, helper, plan, run, terminal};
use crate::apply::{carry_out, carry_out_steps};
use crate::interrupt;
use crate::out::{Out, OutputSettings};

/// Answers yes, but a SIGTERM came while the question waited.
struct TerminatedAtTheQuestion(Arc<interrupt::Presses>);

impl Prompt for TerminatedAtTheQuestion {
    fn is_terminal(&self) -> bool {
        true
    }

    fn ask(&mut self, _question: &str) -> Option<String> {
        self.0.signal(interrupt::Signal::Terminate);
        Some("y\n".to_owned())
    }
}

/// Nobody here stopped it: the helper was stopped from elsewhere.
#[test]
fn a_step_cancelled_with_no_key_pressed_ends_the_command_as_a_failure() {
    let (exit, out) = run(plan(), true, &mut terminal(&[]), Outcome::Cancelled);

    assert_eq!(exit, Exit::Failure);
    let last = out.lines().last().unwrap_or_default();
    assert!(last == "◆ Cancelled · 0 of 1 step", "{out}");
}

fn lines(events: &[Event]) -> String {
    events.iter().map(|event| encode(event).unwrap()).collect()
}

/// A helper stand-in that waits for the first answer and acts as the real
/// one: a finish lets the first step end and reports the second cancelled
/// without a start.
fn finishing_helper() -> Arc<Script> {
    let (first, second) = (StepId::new(1), StepId::new(2));
    let start = lines(&[Event::Accepted, Event::Started { step: first }]);
    let finished = lines(&[
        Event::Finished {
            step: first,
            outcome: Outcome::Succeeded,
        },
        Event::Finished {
            step: second,
            outcome: Outcome::Cancelled,
        },
        Event::Done,
    ]);

    let failed = lines(&[
        Event::Finished {
            step: first,
            outcome: Outcome::Succeeded,
        },
        Event::Done,
    ]);

    Arc::new(Script(format!(
        "read request; printf '%s' '{start}'; read answer; case \"$answer\" in *finish*) printf '%s' '{finished}' ;; *) printf '%s' '{failed}' ;; esac"
    )))
}

/// Ctrl+C until the command ends: the first press is the one that counts,
/// and a press before the run started would be missed.
#[test]
fn the_first_ctrl_c_lets_the_step_end_and_skips_the_rest() {
    let plan = Plan::new([
        PlannedAction::Root(RootAction::RefreshKeyring),
        PlannedAction::Root(RootAction::CleanPackageCache),
    ]);

    let (exit, out, errors) = pressed_until_done(plan, finishing_helper());

    assert_eq!(exit, Exit::Interrupted, "{out}");
    assert!(!out.contains("stopping after this step"), "{out}");
    assert!(errors.contains("stopping after this step"), "{errors}");
    assert!(out.contains("○ Clean the package cache  not run"), "{out}");
}

/// `kill -HUP` while the terminal is still there: the note is the one
/// SIGTERM and Ctrl+c give.
#[test]
fn a_hangup_says_what_happens_next_as_ctrl_c_does() {
    let plan = Plan::new([
        PlannedAction::Root(RootAction::RefreshKeyring),
        PlannedAction::Root(RootAction::CleanPackageCache),
    ]);

    let (exit, out, errors) =
        signalled_until_done(interrupt::Signal::HangUp, plan, finishing_helper());

    assert_eq!(exit, Exit::HungUp, "{out}");
    assert!(
        errors.contains("warning: stopping after this step"),
        "{errors}"
    );
}

/// Nothing was left to stop.
#[test]
fn ctrl_c_in_a_last_step_that_ends_well_changes_nothing() {
    let step = StepId::new(1);
    let start = lines(&[Event::Accepted, Event::Started { step }]);
    let finished = lines(&[
        Event::Finished {
            step,
            outcome: Outcome::Succeeded,
        },
        Event::Done,
    ]);

    let helper = Arc::new(Script(format!(
        "read request; printf '%s' '{start}'; read answer; printf '%s' '{finished}'"
    )));

    let plan = Plan::new([PlannedAction::Root(RootAction::RefreshKeyring)]);
    let (exit, out, _) = pressed_until_done(plan, helper);

    assert_eq!(exit, Exit::Success, "{out}");
    let last = out.lines().last().unwrap_or_default();
    assert!(
        last.starts_with("◆ Test mode, nothing was changed · 1 step"),
        "{out}"
    );
}

/// The exit, standard output and standard error of `plan` while Ctrl+c
/// is pressed again and again.
fn pressed_until_done(plan: Plan, helper: Arc<Script>) -> (Exit, String, String) {
    signalled_until_done(interrupt::Signal::Interrupt, plan, helper)
}

/// [`pressed_until_done`] with `signal` in place of Ctrl+c.
fn signalled_until_done(
    signal: interrupt::Signal,
    plan: Plan,
    helper: Arc<Script>,
) -> (Exit, String, String) {
    let runtime = tokio::runtime::Runtime::new().unwrap();
    let presses = interrupt::listen(runtime.handle());
    let ended = Arc::new(AtomicBool::new(false));

    let pressing = {
        let ended = Arc::clone(&ended);
        thread::Builder::new()
            .name("test-ctrl-c".to_owned())
            .spawn(move || {
                while !ended.load(Ordering::Relaxed) {
                    thread::sleep(Duration::from_millis(150));
                    presses.signal(signal);
                }
            })
            .unwrap()
    };

    let (mut out, mut errors) = (Vec::new(), Vec::new());

    // Without the lock of `carry_out`: beside another test it would be waited
    // for, and a press at that wait ends the command.
    let ended_with = carry_out_steps(
        plan,
        Confirm {
            yes: true,
            dry_run: false,
            json: false,
        },
        None,
        runtime.handle(),
        helper,
        &mut terminal(&[]),
        &mut Out::new(&mut out, OutputSettings::default()).with_errors(&mut errors),
    );

    ended.store(true, Ordering::Relaxed);
    pressing.join().unwrap();
    let text = |bytes| String::from_utf8(bytes).unwrap();
    (ended_with.exit, text(out), text(errors))
}

#[test]
fn a_signal_at_the_question_stops_the_change_before_it_runs() {
    let runtime = tokio::runtime::Runtime::new().unwrap();
    let mut prompt = TerminatedAtTheQuestion(interrupt::listen(runtime.handle()));
    let mut out = Vec::new();

    let exit = carry_out(
        plan(),
        Confirm {
            yes: false,
            dry_run: false,
            json: false,
        },
        None,
        runtime.handle(),
        helper(Outcome::Succeeded),
        &mut prompt,
        &mut Out::new(&mut out, OutputSettings::default()),
    );

    let out = String::from_utf8(out).unwrap();
    assert_eq!(exit, Exit::Terminated, "{out}");
    assert!(!out.contains("keyring refreshed"), "{out}");
}
