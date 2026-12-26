//! The run as it happens: reports shown as they come, Ctrl+C and resizes
//! passed on, and how the run ended counted.

#[cfg(test)]
mod tests;

use core::sync::atomic::Ordering;
use core::time::Duration;
use std::io::Write as _;

use toolbox_cli::Exit;
use toolbox_plan::StepId;
use toolbox_plan::protocol::{Event, Outcome};
use toolbox_services::apply::{ApplyCommand, HelperFault, Problem, Report};
use toolbox_system::pkexec::Refusal;

use super::ended::{Ended, exit_of};
use super::look::Look;
use super::resize::{self, program_size};
use super::{Running, events};
use crate::interrupt::{self, Ending, Signal, Stopper};
use crate::log_notes;
use crate::out::Out;
use crate::root::{NO_AGENT_NOTE, SUDO_NOTE};

/// How long output may rest before a line without its break is shown, as
/// a question waits so for its answer.
const PAUSE: Duration = Duration::from_millis(300);

/// The note of a pkexec that could not even ask: no agent, a broken pkexec,
/// or none at all. A closed dialog or a wrong password is an answer, not this.
const fn could_not_ask(problem: &Problem) -> Option<&'static str> {
    match problem {
        Problem::Refused(Refusal::NoAgent) => Some(NO_AGENT_NOTE),
        Problem::Refused(Refusal::Broken)
        | Problem::HelperFailed(HelperFault::Pkexec(_) | HelperFault::Start(_)) => Some(SUDO_NOTE),
        Problem::Refused(Refusal::Dismissed | Refusal::Denied | Refusal::HelperMissing)
        | Problem::HelperFailed(
            HelperFault::MissingSecret(_)
            | HelperFault::NoPipes
            | HelperFault::Lost(_)
            | HelperFault::Ended(_)
            | HelperFault::UserSteps(_),
        ) => None,
    }
}

pub(super) fn follow(
    run: &Running,
    stopper: &mut Stopper,
    mut look: Look,
    quiet: bool,
    out: &mut Out<'_>,
) -> Ended {
    let mut ended = Ended::early(Exit::Failure);

    loop {
        let presses = stopper.take();
        for press in presses {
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

        if follows_a_stop(&report, run, stopper) {
            tracing::info!("stopped while no step ran: {report:?}");
            continue;
        }

        if let Report::Problem(problem) = &report
            && let Some(note) = could_not_ask(problem)
        {
            ended.pkexec_could_not_ask = Some(note);

            if quiet {
                continue;
            }
        }

        if quiet && ended.pkexec_could_not_ask.is_some() && events::finishes(&report) {
            break;
        }

        if events::finishes(&report) && unasked(ended.cancelled, run, stop_exit(run, stopper)) {
            let fault = HelperFault::Ended("it cancelled a step nobody stopped here".to_owned());
            put(out, &mut look, |look| {
                look.report(&Report::Problem(Problem::HelperFailed(fault)))
            });
        }

        put(out, &mut look, |look| look.report(&report));
        let exit = stop_exit(run, stopper);
        if settle(&mut ended, &report, exit) {
            if unasked(ended.cancelled, run, exit) {
                ended.exit = Exit::Failure;
            }

            break;
        }
    }

    // Also when the reports stopped before the plan's end, so no held
    // error is lost.
    put(out, &mut look, Look::end);
    ended
}

/// A problem with the password question a signal closed, for pkexec and its
/// agent get Ctrl+C too.
fn follows_a_stop(report: &Report, run: &Running, stopper: &Stopper) -> bool {
    matches!(report, Report::Problem(_))
        && stopper.signalled().is_some()
        && run.gate.running().is_none()
}

/// The exit of what stopped the run here: a signal, or Ctrl+C at a step's
/// password question.
fn stop_exit(run: &Running, stopper: &Stopper) -> Option<Exit> {
    let key = run.stopped.load(Ordering::Acquire);
    stopper
        .signalled()
        .map(Signal::exit)
        .or_else(|| key.then_some(Exit::Interrupted))
}

/// A step was cancelled with nothing `stopped` here, and not by the no to
/// a question of its own: the helper was stopped from elsewhere, such as by
/// a `kill` of its own.
fn unasked(cancelled: Option<StepId>, run: &Running, stopped: Option<Exit>) -> bool {
    cancelled.is_some_and(|step| !run.at_once.contains(&step)) && stopped.is_none()
}

/// Counts `report` into `ended`. `true` once the plan finished. The first
/// cancelled step was stopped, those cancelled after it did not run.
fn settle(ended: &mut Ended, report: &Report, stopped: Option<Exit>) -> bool {
    match report {
        Report::Problem(Problem::Refused(_)) => ended.exit = Exit::Refused,
        Report::Step(Event::Started { step }) => ended.started.push(*step),
        Report::Step(Event::Finished {
            step,
            outcome: Outcome::Cancelled,
        }) => {
            ended.cancelled.get_or_insert(*step);
        }
        Report::Step(Event::Finished {
            step,
            outcome: Outcome::Succeeded,
        }) => ended.succeeded.push(*step),
        Report::Step(Event::Finished {
            step,
            outcome: Outcome::Skipped,
        }) => ended.skipped.push(*step),
        Report::PlanFinished { succeeded } => {
            if ended.exit != Exit::Refused {
                let declined = ended.cancelled.map(|_| Exit::Declined);
                ended.exit = exit_of(*succeeded, stopped.or(declined));
            }

            return true;
        }
        Report::PlanStarted { plan: _, steps: _ }
        | Report::Step(_)
        | Report::Problem(_)
        | Report::Busy { plan: _ }
        | Report::OthersEnded
        | Report::CutOff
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
    let ending = match run.gate.running() {
        Some(step) if run.at_once.contains(&step) => Ending::AtOnce,
        Some(_) => Ending::AfterTheStep,
        None => Ending::NothingRuns,
    };

    if let Some(note) = interrupt::note(press, ending) {
        put(out, look, |look| look.note(note));
    }
}

/// What `said` makes `look` show on standard output, then the `error:`
/// lines it gathered on standard error.
pub(super) fn put(out: &mut Out<'_>, look: &mut Look, said: impl FnOnce(&mut Look) -> String) {
    log_notes::say(out);
    let text = said(look);
    out.write_all(text.as_bytes()).ok();
    out.flush().ok();
    out.say_errors(&look.take_errors());
}
