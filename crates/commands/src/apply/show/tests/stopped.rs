use toolbox_plan::protocol::{Event, Mode, Outcome};
use toolbox_services::apply::Report;

use super::{
    FIRST, PLAIN, SECOND, begun, ended, finished, output, plain_run, plan_finished, run_in, shown,
    split, two_started,
};

#[test]
fn a_cancelled_run_names_the_steps_that_did_not_run() {
    let text = shown(
        &mut plain_run(),
        &[
            two_started(),
            begun(FIRST),
            ended(FIRST, Outcome::Cancelled),
            plan_finished(false),
        ],
    );

    assert_eq!(
        text,
        "\n● Refresh the keyring  1/2\n\
         ⊘ Refresh the keyring cancelled  4.2s\n\
         ○ Update the system  not run\n\
         \n◆ Cancelled · 0 of 2 steps\n"
    );
}

#[test]
fn a_step_cancelled_before_it_started_did_not_run() {
    let text = shown(
        &mut plain_run(),
        &[
            two_started(),
            begun(FIRST),
            ended(FIRST, Outcome::Succeeded),
            ended(SECOND, Outcome::Cancelled),
            plan_finished(false),
        ],
    );

    assert!(
        text.ends_with("○ Update the system  not run\n\n◆ Cancelled · 1 of 2 steps\n"),
        "{text}"
    );
}

/// Ctrl+C mid-line: the note starts a line of its own.
#[test]
fn a_note_mid_line_closes_the_line_first() {
    let mut show = run_in(PLAIN, Mode::Run);

    let mut text = shown(
        &mut show,
        &[super::started(), begun(FIRST), output("half a line")],
    );

    text.push_str(&show.note("stopping now"));
    let errors = show.take_errors();
    text.push_str(&show.report(&finished(Outcome::Cancelled)));

    assert_eq!(
        text,
        "\n● Refresh the keyring\n│  half a line\n⊘ Refresh the keyring cancelled  4.2s\n"
    );
    assert_eq!(
        errors, "warning: stopping now\n",
        "notes go to standard error"
    );
}

#[test]
fn a_note_on_a_terminal_starts_on_a_clean_line() {
    let mut show = run_in(PLAIN, Mode::Run).width(Some(80));
    shown(&mut show, &[super::started(), begun(FIRST)]);

    assert_eq!(show.note("stopping now"), "\r\u{1b}[K");
    assert_eq!(
        run_in(PLAIN, Mode::Run).note("stopping now"),
        "",
        "a pipe has no echo to clear"
    );
}

/// The helper of a killed command still finishes its step.
#[test]
fn a_helper_that_waits_for_another_says_so_on_standard_error() {
    let (out, errors) = split(
        &mut plain_run(),
        &[two_started(), Report::Step(Event::OthersRun), begun(FIRST)],
    );

    assert_eq!(out, "● Refresh the keyring  1/2\n");
    assert_eq!(
        errors,
        "\nwaiting for other changes, in the window or another terminal\n"
    );
}
