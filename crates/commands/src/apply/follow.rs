//! The run as it happens: reports shown as they come, Ctrl+C and resizes
//! passed on, and how the run ended counted.

#[cfg(test)]
mod tests;

use core::time::Duration;
use std::io::Write as _;

use toolbox_cli::Exit;
use toolbox_plan::protocol::{Event, Outcome};
use toolbox_services::apply::{ApplyCommand, HelperFault, Problem, Report};
use toolbox_system::pkexec::Refusal;

use super::ended::{Ended, exit_of, stopped};
use super::look::Look;
use super::resize::{self, program_size};
use super::{Running, events};
use crate::interrupt::{self, Stopper};
use crate::out::Out;

/// How long output may rest before a line without its break is shown, as
/// a question waits so for its answer.
const PAUSE: Duration = Duration::from_millis(300);

/// Whether pkexec could not even ask: no agent, a broken pkexec, or none
/// at all. A closed dialog or a wrong password is an answer, not this.
const fn could_not_ask(problem: &Problem) -> bool {
    matches!(
        problem,
        Problem::Refused(Refusal::NoAgent | Refusal::Broken)
            | Problem::HelperFailed(HelperFault::Pkexec(_) | HelperFault::Start(_))
    )
}

pub(super) fn follow(
    run: &Running,
    mut stopper: Stopper,
    mut look: Look,
    quiet: bool,
    out: &mut Out<'_>,
) -> Ended {
    let mut ended = Ended::early(Exit::Failure);
    let mut cancelled = false;

    loop {
        for press in stopper.take() {
            stop(run, press, &mut look, out);
        }

        let received = crossbeam_channel::select! {
            recv(run.service.reports()) -> received => run.service.took(received),
            // The presses are counted, so the top of the loop takes them.
            recv(stopper.woken()) -> _woken => continue,
            recv(run.resized) -> _resized => {
                resized(run, &mut look);
                continue;
            }
            default(PAUSE) => {
                put(out, &mut look, Look::idle);
                continue;
            }
        };

        let Some(report) = received else { break };

        run.gate.note(&report);

        if let Report::Problem(problem) = &report
            && could_not_ask(problem)
        {
            ended.pkexec_could_not_ask = true;
            if quiet {
                continue;
            }
        }

        let report = stopped(report, stopper.signalled().is_some());

        if quiet && ended.pkexec_could_not_ask && events::finishes(&report) {
            break;
        }

        put(out, &mut look, |look| look.report(&report));
        if settle(&mut ended, &mut cancelled, &report, &stopper) {
            break;
        }
    }

    // Also when the reports stopped before the plan's end, so no held
    // error is lost.
    put(out, &mut look, Look::end);
    ended
}

/// Counts `report` into `ended`. `true` once the plan finished.
fn settle(ended: &mut Ended, cancelled: &mut bool, report: &Report, stopper: &Stopper) -> bool {
    match report {
        Report::Problem(Problem::Refused(_)) => ended.exit = Exit::Refused,
        Report::Step(Event::Finished {
            step: _,
            outcome: Outcome::Cancelled,
        }) => *cancelled = true,
        Report::Step(Event::Finished {
            step,
            outcome: Outcome::Succeeded,
        }) => ended.succeeded.push(*step),
        Report::Step(Event::Finished {
            step,
            outcome: Outcome::Skipped,
        }) => ended.skipped.push(*step),
        Report::PlanFinished { plan: _, succeeded } => {
            if ended.exit != Exit::Refused {
                let signalled = *cancelled || stopper.signalled().is_some();
                ended.exit = exit_of(*succeeded, signalled.then(|| stopper.exit()));
            }

            return true;
        }
        Report::PlanStarted { plan: _, steps: _ }
        | Report::Step(_)
        | Report::Problem(_)
        | Report::Busy { plan: _ }
        | Report::CancelWaits => {}
    }

    false
}

fn resized(run: &Running, look: &mut Look) {
    if let Some((columns, rows)) = resize::terminal() {
        run.service
            .send(ApplyCommand::Resize(program_size(columns, rows)));
        look.resize(usize::from(columns));
    }
}

fn stop(run: &Running, press: u8, look: &mut Look, out: &mut Out<'_>) {
    if let Some(command) = interrupt::command(press) {
        run.service.send(command);
    }

    look.stop();
    if let Some(note) = interrupt::note(press) {
        put(out, look, |look| look.note(note));
    }
}

/// What `said` makes `look` show on standard output, then the `error:`
/// lines it gathered on standard error.
fn put(out: &mut Out<'_>, look: &mut Look, said: impl FnOnce(&mut Look) -> String) {
    let text = said(look);
    out.write_all(text.as_bytes()).ok();
    out.flush().ok();
    out.say_errors(&look.take_errors());
}
