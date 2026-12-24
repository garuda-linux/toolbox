//! The one read of the answers that every wait of the runner shares.

use core::time::Duration;
use std::sync::mpsc::channel;

use toolbox_plan::protocol::{Answer, TerminalSize};
use toolbox_pty::DEFAULT_SIZE;

use super::super::{Environment, PtyRunner, Stops};

const NO_WAIT: Duration = Duration::ZERO;

#[test]
fn an_answer_is_handed_on_and_none_without_one() {
    let (app, answers) = channel();
    let mut runner = PtyRunner::new(answers, Environment::Clean);

    assert_eq!(runner.next_answer(NO_WAIT), None);

    app.send(Answer::Finish).unwrap();

    assert_eq!(runner.next_answer(NO_WAIT), Some(Answer::Finish));
}

#[test]
fn a_closed_channel_reads_as_one_finish() {
    let (app, answers) = channel::<Answer>();
    let mut runner = PtyRunner::new(answers, Environment::Clean);

    drop(app);

    assert_eq!(runner.next_answer(NO_WAIT), Some(Answer::Finish));

    runner.finish();

    assert_eq!(runner.next_answer(NO_WAIT), None);
}

#[test]
fn the_first_signal_reads_as_one_finish() {
    let (_app, answers) = channel();
    let stops = Stops::default();
    let mut runner = PtyRunner::new(answers, Environment::Clean).stop_on(stops.clone());

    stops.signal();

    assert_eq!(runner.next_answer(NO_WAIT), Some(Answer::Finish));

    runner.finish();

    assert_eq!(runner.next_answer(NO_WAIT), None);
}

#[test]
fn the_second_signal_reads_as_one_cancel() {
    let (_app, answers) = channel();
    let stops = Stops::default();
    let mut runner = PtyRunner::new(answers, Environment::Clean).stop_on(stops.clone());

    stops.signal();
    stops.signal();

    assert_eq!(runner.next_answer(NO_WAIT), Some(Answer::Cancel));

    runner.cancel(None);

    assert_eq!(runner.next_answer(NO_WAIT), None);
}

#[test]
fn a_resize_is_kept_for_the_next_program_and_handed_on() {
    let (app, answers) = channel();
    let mut runner = PtyRunner::new(answers, Environment::Clean);
    let size = TerminalSize {
        columns: 132,
        rows: 43,
    };

    app.send(Answer::Resize { size }).unwrap();

    assert_eq!(runner.next_answer(NO_WAIT), Some(Answer::Resize { size }));
    assert_ne!(runner.size, DEFAULT_SIZE);
    assert_eq!(runner.size, super::super::wire_size(size));
}
