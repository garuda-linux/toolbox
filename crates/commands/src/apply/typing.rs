//! Lines typed in the terminal go to the running step, so paru can ask its
//! questions. Only from a terminal, and only while a step runs: pkexec asks
//! for the password before any step, so nothing typed for it is read here.
//! In the background nothing is read until the job is back in front.

use core::sync::atomic::Ordering;
use core::time::Duration;
use std::io::{BufRead as _, IsTerminal as _};
use std::os::fd::AsFd as _;
use std::sync::Arc;
use std::thread::JoinHandle;

use toolbox_services::apply::ApplyCommand;

use super::Running;
use crate::terminal::{self, Ahead, Typed};

/// Bounds each wait, so the reader notices a plan that ended without a
/// report.
const LOOK_AGAIN: Duration = Duration::from_millis(100);

pub(super) fn forward_input(run: &Arc<Running>) -> Option<JoinHandle<()>> {
    if !std::io::stdin().is_terminal() {
        return None;
    }

    let run = Arc::clone(run);

    std::thread::Builder::new()
        .name("cli-input".to_owned())
        .spawn(move || type_into(&run))
        .inspect_err(|error| tracing::warn!("typed answers cannot reach the program: {error}"))
        .ok()
}

fn type_into(run: &Running) {
    let gate = &run.gate;

    while !gate.done() {
        if !gate.wait_open(LOOK_AGAIN) {
            continue;
        }

        // Typing waits for `fg`, as a job that reads in the background
        // stops with the helper and its step.
        if !terminal::in_foreground(std::io::stdin().as_fd()) {
            std::thread::sleep(LOOK_AGAIN);
            continue;
        }

        if gate.secret() {
            match terminal::hidden_line(&|| gate.secret()) {
                Some(Typed::Line(mut line)) => {
                    line.push('\n');
                    run.service.send(ApplyCommand::Input(line.into_bytes()));
                }
                // A step that waits for a password cannot end on its own,
                // so the key stops it at once instead of after it.
                Some(Typed::Cancelled) => {
                    run.stopped.store(true, Ordering::Release);
                    run.service.send(ApplyCommand::Cancel);
                }
                Some(Typed::Closed) | None => std::thread::sleep(LOOK_AGAIN),
            }

            continue;
        }

        let ahead = terminal::typed_ahead(std::io::stdin().as_fd(), LOOK_AGAIN);
        if ahead != Ahead::Nothing && gate.open() {
            let mut line = String::new();
            let read = std::io::stdin().lock().read_line(&mut line);
            match read {
                Ok(read) if read > 0 => run.service.send(ApplyCommand::Input(line.into_bytes())),
                // A hung-up terminal stays ready and reads nothing for good.
                _ if ahead == Ahead::HungUp => return,
                _ => {}
            }
        }
    }
}
