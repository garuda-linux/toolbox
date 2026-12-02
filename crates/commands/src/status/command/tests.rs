use core::time::Duration;
use std::sync::Arc;
use std::thread;
use std::time::Instant;

use super::waited;
use crate::interrupt::{Presses, Stopper};

const LONG: Duration = Duration::from_secs(60);

#[test]
fn a_press_during_the_wait_ends_it_at_once() {
    let presses = Arc::new(Presses::default());
    let mut stopper = Stopper::new(Arc::clone(&presses));
    let started = Instant::now();

    let ended = thread::scope(|scope| {
        scope.spawn(|| {
            thread::sleep(Duration::from_millis(20));
            presses.press();
        });

        waited(&mut stopper, LONG)
    });

    assert!(ended);
    assert!(started.elapsed() < LONG / 2);
}

#[test]
fn a_wake_of_an_earlier_run_does_not_end_the_wait() {
    let presses = Arc::new(Presses::default());
    presses.press();
    let mut stopper = Stopper::new(Arc::clone(&presses));

    assert!(!waited(&mut stopper, Duration::from_millis(20)));
}

#[test]
fn an_interval_past_the_end_of_the_clock_waits_for_a_press() {
    let presses = Arc::new(Presses::default());
    let mut stopper = Stopper::new(Arc::clone(&presses));
    presses.press();

    assert!(waited(&mut stopper, Duration::MAX));
}
