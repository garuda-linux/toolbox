use std::sync::Arc;

use toolbox_cli::Exit;
use toolbox_cli::confirm::Asking;
use toolbox_services::apply::ApplyCommand;

use super::{Ask, Ending, Presses, Signal, Stopper, asked, command, note};
use crate::terminal::NoTerminal;
use crate::testing::under_json;

#[test]
fn the_first_press_finishes_and_the_second_cancels() {
    assert!(matches!(command(1), Some(ApplyCommand::Finish)));
    assert!(matches!(command(2), Some(ApplyCommand::Cancel)));
    assert!(command(3).is_none());
}

#[test]
fn each_of_the_two_presses_says_what_happens_next() {
    assert_eq!(
        note(1, Ending::AfterTheStep),
        Some("stopping after this step, press Ctrl+C again to stop it now")
    );
    assert_eq!(
        note(2, Ending::AfterTheStep),
        Some("stopping now, the step's cleanup still runs")
    );
    assert_eq!(note(3, Ending::AfterTheStep), None);
}

/// A step that cannot wait for its end, such as the review of an AUR
/// build, stops at the first press.
#[test]
fn the_first_press_at_a_step_that_ends_at_once_says_so() {
    assert_eq!(
        note(1, Ending::AtOnce),
        Some("stopping now, this step cannot finish first")
    );
}

/// A Ctrl+C of an earlier run, such as pkexec's before the sudo route,
/// does not count for this one.
#[test]
fn only_the_presses_of_this_run_count() {
    let presses = Arc::new(Presses::default());
    presses.press();

    let mut stopper = Stopper::new(Arc::clone(&presses));
    assert!(stopper.take().is_empty());

    presses.press();
    assert_eq!(stopper.take(), 1..=1);

    presses.press();
    presses.press();
    assert_eq!(stopper.take(), 2..=3);
    assert!(stopper.take().is_empty());
}

/// SIGTERM and SIGHUP stop a change as Ctrl+C does, and the exit code is
/// the one of the first signal that came.
#[test]
fn a_signal_counts_as_a_press_and_names_the_exit_code() {
    let presses = Arc::new(Presses::default());
    let mut stopper = Stopper::new(Arc::clone(&presses));

    presses.signal(Signal::HangUp);
    presses.signal(Signal::Terminate);

    assert_eq!(stopper.take(), 1..=2);
    assert_eq!(stopper.exit(), Exit::HungUp);
}

/// A step can end as cancelled with no key pressed: a "no" to the review
/// of an AUR build.
#[test]
fn a_cancel_without_a_press_is_a_decline() {
    let presses = Arc::new(Presses::default());
    presses.press();
    let stopper = Stopper::new(Arc::clone(&presses));

    assert_eq!(stopper.exit(), Exit::Declined);
}

#[test]
fn each_signal_has_its_shell_code() {
    assert_eq!(Signal::Interrupt.exit(), Exit::Interrupted);
    assert_eq!(Signal::Terminate.exit(), Exit::Terminated);
    assert_eq!(Signal::HangUp.exit(), Exit::HungUp);
    assert_eq!(Signal::Quit.exit(), Exit::Quit);
}

#[test]
fn a_press_is_ctrl_c() {
    let presses = Arc::new(Presses::default());
    let stopper = Stopper::new(Arc::clone(&presses));

    presses.press();

    assert_eq!(stopper.exit(), Exit::Interrupted);
}

#[test]
fn a_question_without_a_terminal_says_why_it_ends_with_4() {
    let runtime = tokio::runtime::Runtime::new().unwrap();

    let (exit, stdout, kept) = under_json(|out| {
        asked(
            &mut NoTerminal,
            Asking::Ask,
            Ask::CONTINUE,
            runtime.handle(),
            out,
        )
    });

    assert_eq!((exit, stdout.as_str()), (Some(Exit::NeedsYes), ""));
    let said = serde_json::to_string(&kept).unwrap();
    assert!(
        said.contains(r#""message":"no terminal to ask on""#),
        "{said}"
    );
}
