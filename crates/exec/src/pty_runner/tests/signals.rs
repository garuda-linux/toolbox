//! The helper's own SIGTERM and SIGHUP. The app is still there, so no
//! answer and no closed channel says to stop.

use core::time::Duration;
use std::sync::mpsc::channel;
use std::thread::{self, JoinHandle};
use std::time::Instant;

use toolbox_plan::StepId;
use toolbox_plan::procedure::{Command, Program};
use toolbox_plan::protocol::{Event, Outcome};
use toolbox_pty::{Exit, PtyCommand, Session};

use super::super::{Ending, Environment, Guard, PtyRunner, Stops};
use crate::apply::Runner as _;

fn signals_after(stops: &Stops, delay: Duration, count: usize) -> JoinHandle<()> {
    let stops = stops.clone();
    thread::Builder::new()
        .name("test-signal".to_owned())
        .spawn(move || {
            thread::sleep(delay);
            for _ in 0..count {
                stops.signal();
            }
        })
        .unwrap()
}

#[test]
fn one_signal_lets_the_running_program_end_and_runs_no_further_step() {
    let (_app, answers) = channel();
    let stops = Stops::default();
    let mut runner = PtyRunner::new(answers, Environment::Clean).stop_on(stops.clone());
    let mut session =
        Session::spawn(&PtyCommand::new("/bin/sh").args(["-c", "sleep 0.5; exit 0"])).unwrap();

    let signal = signals_after(&stops, Duration::from_millis(100), 1);
    let exit = runner
        .pump(StepId::new(1), &mut session, &mut Vec::<Event>::new())
        .unwrap();

    signal.join().unwrap();

    assert_eq!(exit, Exit::Code(0));
    assert_eq!(runner.ending, Ending::Finishing);
    assert!(runner.finish_requested());
}

#[test]
fn a_second_signal_cancels_the_running_program_and_the_steps_after_it() {
    let (_app, answers) = channel();
    let stops = Stops::default();
    let mut runner = PtyRunner::new(answers, Environment::Clean).stop_on(stops.clone());
    let mut session =
        Session::spawn(&PtyCommand::new("/bin/sh").args(["-c", "read -r line"])).unwrap();

    let started = Instant::now();
    let signal = signals_after(&stops, Duration::from_millis(200), 2);
    let exit = runner
        .pump(StepId::new(1), &mut session, &mut Vec::<Event>::new())
        .unwrap();

    signal.join().unwrap();

    assert_ne!(exit, Exit::Code(0));
    assert!(started.elapsed() < Duration::from_secs(20));
    assert_eq!(runner.ending, Ending::Cancelled);
    assert_eq!(
        runner.run(
            StepId::new(2),
            &Command::new(Program::Pacman),
            &mut Vec::<Event>::new()
        ),
        Outcome::Cancelled
    );
}

#[test]
fn two_signals_leave_a_shielded_program_running_to_its_end() {
    let (_app, answers) = channel();
    let stops = Stops::default();
    stops.signal();
    stops.signal();
    let mut runner = PtyRunner::new(answers, Environment::Clean).stop_on(stops);
    let mut session =
        Session::spawn(&PtyCommand::new("/bin/sh").args(["-c", "sleep 0.3; exit 0"])).unwrap();

    runner.guard = Guard::Shielded;

    let exit = runner
        .pump(StepId::new(1), &mut session, &mut Vec::<Event>::new())
        .unwrap();

    assert_eq!(exit, Exit::Code(0_i32));
    assert_eq!(runner.ending, Ending::Cancelled);
}
