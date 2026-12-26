use core::time::Duration;
use std::io::Write as _;
use std::os::unix::net::UnixStream;
use std::thread;
use std::time::Instant;

use parking_lot::Mutex;
use rustix::process::{Signal, getpid, kill_process};
use toolbox_plan::StepId;
use toolbox_plan::protocol::Answer;

use super::{answers, stop_on_signals};
use crate::io::spawn_answer_reader;
use crate::wiping::WipingReader;

/// Signals reach every handler of the process, and `cargo test` runs the
/// tests of one binary as threads of one process. A test that sends one
/// holds this, so another test's flag never sees it.
static SIGNALS: Mutex<()> = Mutex::new(());

#[test]
fn a_proceed_line_reaches_the_runner() {
    let line = b"{\"type\":\"proceed\",\"step\":2}\n".to_vec();

    let answers = spawn_answer_reader(std::io::Cursor::new(line), |_| {});

    assert_eq!(
        answers.recv(),
        Ok(Answer::Proceed {
            step: StepId::new(2)
        })
    );
}

/// Sends `signal` to this very process and waits until `seen` holds.
fn send_until(signal: Signal, seen: impl Fn() -> bool) {
    kill_process(getpid(), signal).unwrap();

    let sent = Instant::now();

    while !seen() && sent.elapsed() < Duration::from_secs(10) {
        thread::sleep(Duration::from_millis(5));
    }

    assert!(seen(), "{signal:?} was not counted");
}

/// Without the handlers the first signal would end the test run. The
/// first lets the running step end, the second stops it.
#[test]
fn the_signals_that_end_a_program_are_counted_as_ctrl_c() {
    let _signals = SIGNALS.lock();

    for signal in [Signal::TERM, Signal::HUP, Signal::QUIT] {
        let stops = stop_on_signals();

        send_until(signal, || stops.finishing());
        assert!(!stops.cancelled(), "{signal:?} stopped at once");

        send_until(signal, || stops.cancelled());
    }
}

/// A terminal's Ctrl+C reaches the helper too. The command line answers
/// it with a finish or a cancel, so the helper itself neither ends nor
/// cancels.
#[test]
fn a_ctrl_c_neither_ends_nor_cancels_the_helper() {
    let _signals = SIGNALS.lock();
    let stops = stop_on_signals();

    kill_process(getpid(), Signal::INT).unwrap();
    thread::sleep(Duration::from_millis(100));

    assert!(!stops.finishing());
}

/// The app sends a stop into the socket while pkexec still asks.
#[test]
fn answers_sent_before_the_helper_read_are_in_before_it_goes_on() {
    let (mut app, helper) = UnixStream::pair().unwrap();
    for _ in 0..50_u8 {
        app.write_all(b"{\"type\":\"proceed\",\"step\":2}\n")
            .unwrap();
    }

    app.write_all(b"{\"type\":\"finish\"}\n").unwrap();

    let (answers, early) = answers(WipingReader::new(helper));
    early.recv_timeout(Duration::from_secs(20)).unwrap();

    assert_eq!(answers.try_iter().last(), Some(Answer::Finish));
}
