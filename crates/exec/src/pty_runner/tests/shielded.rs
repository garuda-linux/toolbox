//! A step that runs always is shielded from a cancel only while it runs.

use core::panic::AssertUnwindSafe;
use core::time::Duration;
use std::panic::catch_unwind;
use std::time::Instant;

use toolbox_plan::StepId;
use toolbox_plan::procedure::{Command, Program};
use toolbox_plan::protocol::{Answer, Event};
use toolbox_pty::{PtyCommand, Session};

use super::super::{Ending, Guard, PtyRunner};
use super::runner_with;
use crate::apply::{EventSink, Runner as _};

/// Breaks at the first event, as a panic inside a step would.
struct Broken;

impl EventSink for Broken {
    fn send(&mut self, _event: Event) {
        panic!("the sink broke");
    }
}

#[test]
fn a_panic_in_a_step_that_runs_always_leaves_the_runner_cancellable() {
    let (mut runner, app): (PtyRunner, _) = runner_with(Vec::new());

    let panicked = catch_unwind(AssertUnwindSafe(|| {
        runner.run_always(StepId::new(1), &Command::new(Program::Pacman), &mut Broken)
    }));

    panicked.unwrap_err();
    assert_eq!(runner.guard, Guard::Cancellable);

    app.send(Answer::Cancel).unwrap();

    let mut session =
        Session::spawn(&PtyCommand::new("/bin/sh").args(["-c", "read -r line"])).unwrap();

    let started = Instant::now();

    runner
        .pump(StepId::new(2), &mut session, &mut Vec::<Event>::new())
        .unwrap();

    assert_eq!(runner.ending, Ending::Cancelled);
    assert!(started.elapsed() < Duration::from_secs(20));
}
