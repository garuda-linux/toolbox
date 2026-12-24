use core::time::Duration;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::thread::{self, JoinHandle};

use toolbox_plan::StepId;
use toolbox_plan::protocol::{Answer, Event};
use toolbox_pty::{PtyCommand, Session};

use super::super::Stops;
use super::{Environment, PtyRunner};
use crate::apply::{EventSink, Runner as _};

/// Long enough for a wait to report itself on a loaded test machine.
const SOON: Duration = Duration::from_secs(10);

/// Hands the events of a wait to the test thread.
struct Heard(Sender<Event>);

impl EventSink for Heard {
    fn send(&mut self, event: Event) {
        self.0.send(event).ok();
    }
}

/// Runs `work` on a named thread of its own, as the helper names its threads.
fn spawn<F, T>(work: F) -> JoinHandle<T>
where
    F: FnOnce() -> T + Send + 'static,
    T: Send + 'static,
{
    thread::Builder::new()
        .name("test-gate".to_owned())
        .spawn(work)
        .unwrap()
}

/// Waits at the gate of step 2 on another thread. The events come back on
/// the second channel, so the test answers only once the wait reported.
fn waiting_at_gate(answers: Receiver<Answer>) -> (JoinHandle<bool>, Receiver<Event>) {
    let (heard, events) = channel();

    let handle = spawn(move || {
        let mut runner = PtyRunner::new(answers, Environment::Clean);
        runner.wait_to_proceed(StepId::new(2), &mut Heard(heard))
    });

    (handle, events)
}

fn waiting(step: u32) -> Event {
    Event::Waiting {
        step: StepId::new(step),
    }
}

fn proceed(step: u32) -> Answer {
    Answer::Proceed {
        step: StepId::new(step),
    }
}

/// A wait at the gate of step 2, once the wait has reported it.
fn parked_at_gate() -> (Sender<Answer>, JoinHandle<bool>) {
    let (app, answers) = channel();
    let (handle, events) = waiting_at_gate(answers);

    assert_eq!(events.recv_timeout(SOON), Ok(waiting(2)));
    (app, handle)
}

/// A proceed for step 5 reaches the wait of step 2. The cancel after it
/// ends the wait only if the proceed did not pass the gate.
#[test]
fn a_proceed_for_another_step_does_not_pass_the_gate() {
    let (app, handle) = parked_at_gate();

    app.send(proceed(5)).unwrap();
    app.send(Answer::Cancel).unwrap();

    assert!(!handle.join().unwrap());
}

/// A proceed for step 2 sent before its own gate is dropped with the other
/// stale answers, so it does not pass the gate.
#[test]
fn a_proceed_sent_before_the_gate_does_not_pass_it() {
    let (app, answers) = channel();
    app.send(proceed(2)).unwrap();
    drop(app);

    let mut runner = PtyRunner::new(answers, Environment::Clean);
    let mut events = Vec::new();
    let passed = runner.wait_to_proceed(StepId::new(2), &mut events);

    assert!(!passed);
    assert_eq!(events, [waiting(2)]);
}

#[test]
fn a_proceed_at_the_gate_passes_it() {
    let (app, handle) = parked_at_gate();

    app.send(proceed(2)).unwrap();

    assert!(handle.join().unwrap());
}

#[test]
fn a_cancel_or_a_finish_at_the_gate_ends_the_wait() {
    for answer in [Answer::Cancel, Answer::Finish] {
        let (app, handle) = parked_at_gate();

        app.send(answer).unwrap();

        assert!(!handle.join().unwrap());
    }
}

#[test]
fn a_gone_app_ends_the_wait() {
    let (app, handle) = parked_at_gate();

    drop(app);

    assert!(!handle.join().unwrap());
}

/// The helper's first SIGTERM. The app is still there, so only the signal
/// can end the wait.
#[test]
fn one_signal_ends_the_wait() {
    let (_app, answers) = channel();
    let stops = Stops::default();
    let (heard, events) = channel();
    let counted = stops.clone();

    let handle = spawn(move || {
        let mut runner = PtyRunner::new(answers, Environment::Clean).stop_on(counted);
        runner.wait_to_proceed(StepId::new(2), &mut Heard(heard))
    });

    assert_eq!(events.recv_timeout(SOON), Ok(waiting(2)));
    stops.signal();

    assert!(!handle.join().unwrap());
}

/// Keystrokes and secrets have no program to reach at a gate. The answer
/// after them still decides, so they neither pass the gate nor end the wait.
#[test]
fn input_at_the_gate_neither_passes_nor_stops_it() {
    for (answer, passes) in [(proceed(2), true), (Answer::Cancel, false)] {
        let (app, handle) = parked_at_gate();

        app.send(Answer::Input {
            data: "yes\n".to_owned(),
        })
        .unwrap();
        app.send(answer).unwrap();

        assert_eq!(handle.join().unwrap(), passes);
    }
}

/// A proceed that arrives while a program runs is no answer to a gate that
/// does not exist yet, so it must not pass the next one.
#[test]
fn a_proceed_during_a_step_is_not_kept_for_a_later_gate() {
    let (app, answers) = channel();
    app.send(proceed(2)).unwrap();
    let mut runner = PtyRunner::new(answers, Environment::Clean);
    let mut session =
        Session::spawn(&PtyCommand::new("/bin/sh").args(["-c", "sleep 0.3"])).unwrap();

    runner
        .pump(StepId::new(1), &mut session, &mut Vec::new())
        .unwrap();

    let (heard, events) = channel();
    let handle = spawn(move || runner.wait_to_proceed(StepId::new(2), &mut Heard(heard)));

    assert_eq!(events.recv_timeout(SOON), Ok(waiting(2)));
    thread::sleep(Duration::from_millis(300));
    assert!(!handle.is_finished());

    app.send(Answer::Cancel).unwrap();
    assert!(!handle.join().unwrap());
}
