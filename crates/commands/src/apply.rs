//! A change from the command line: the plan's steps, the question, then
//! the same apply service the window's Console uses, its output streamed
//! to the terminal.

#[cfg(test)]
mod tests;

mod elapsed;
mod ended;
mod events;
mod gate;
mod planned;
mod show;
mod typing;

use std::io::Write as _;
use std::sync::Arc;
use std::time::Instant;

use tokio::runtime::Handle;
use toolbox_cli::Exit;
use toolbox_cli::args::Confirm;
use toolbox_cli::confirm::{Asking, Prompt, consent};
use toolbox_plan::protocol::{Event, Outcome};
use toolbox_plan::{Plan, PlannedAction, RootAction, UserAction};
use toolbox_services::apply::{
    self, ApplyCommand, ApplyHandle, HelperFault, Launcher, PlanId, Problem, Report,
};
use toolbox_services::waking::Wake;
use toolbox_system::pkexec::Refusal;

pub use self::ended::Ended;
use self::ended::{exit_of, stopped};
use self::events::Events;
pub use self::events::{
    done as done_line, error as error_line, nothing as nothing_lines, plan_line,
    warning as warning_line,
};
use self::gate::Gate;
pub use self::planned::planned;
use self::planned::planned_out;
use self::show::{Show, Words};
use super::interrupt::{self, Stopper};
use crate::out::{Out, OutputSettings};

const PLAN: PlanId = PlanId::new(1);

struct Running {
    service: ApplyHandle,
    gate: Gate,
}

struct Attempt<'a> {
    runtime: &'a Handle,
    launcher: Arc<dyn Launcher>,
    /// A pkexec that could not ask stays unprinted, as the caller tries
    /// another way.
    quiet: bool,
    json: bool,
}

enum Look {
    Text(Show),
    Json(Events),
}

impl Look {
    fn report(&mut self, report: &Report) -> String {
        match self {
            Self::Text(show) => show.report(report),
            Self::Json(events) => events.report(report),
        }
    }

    /// A note of the command line, a `warning` line under JSON Lines.
    fn note(&mut self, text: &str) -> String {
        match self {
            Self::Text(show) => show.note(text),
            Self::Json(_) => warning_line(text),
        }
    }

    /// The `error:` lines of the last report, for standard error.
    fn take_errors(&mut self) -> String {
        match self {
            Self::Text(show) => show.take_errors(),
            Self::Json(_) => String::new(),
        }
    }

    const fn stop(&mut self) {
        if let Self::Text(show) = self {
            show.stop();
        }
    }
}

#[expect(
    clippy::too_many_arguments,
    reason = "the ports and the terminal, each a seam the tests use"
)]
pub fn carry_out(
    plan: Plan,
    confirm: Confirm,
    typed: Option<&str>,
    runtime: &Handle,
    launcher: Arc<dyn Launcher>,
    prompt: &mut dyn Prompt,
    out: &mut Out<'_>,
) -> Exit {
    carry_out_steps(plan, confirm, typed, runtime, launcher, prompt, out).exit
}

/// [`carry_out`], also naming the steps that succeeded, so the queue
/// settles what ran.
#[expect(
    clippy::too_many_arguments,
    reason = "the ports and the terminal, each a seam the tests use"
)]
pub fn carry_out_steps(
    plan: Plan,
    confirm: Confirm,
    typed: Option<&str>,
    runtime: &Handle,
    launcher: Arc<dyn Launcher>,
    prompt: &mut dyn Prompt,
    out: &mut Out<'_>,
) -> Ended {
    if confirm.cannot_ask() {
        return Ended::early(cannot_ask(out.settings()));
    }

    let plan = if confirm.yes { plan.unattended() } else { plan };
    let paint = out.paint();
    if let Some(exit) = planned_out(paint, &plan, confirm, prompt.is_terminal(), out) {
        return Ended::early(exit);
    }

    set_apart(prompt, confirm.asking(), out);

    // Made before the question, so a signal while it waits, or between
    // the answer and the run, stops the change instead of counting as stale.
    let stopper = Stopper::new(interrupt::listen(runtime));
    let consent = consent(prompt, confirm.asking(), typed);
    if let Some(signal) = stopper.signalled() {
        return Ended::early(signal.exit());
    }

    if let Some(exit) = consent.exit() {
        if exit == Exit::NeedsYes {
            super::out::say_error(out, interrupt::NO_TERMINAL);
        }

        return Ended::early(exit);
    }

    let fallback = (prompt.is_terminal() && !split_build(&plan))
        .then(|| launcher.fallback())
        .flatten();

    let json = confirm.json;
    let first = Attempt {
        runtime,
        launcher,
        quiet: fallback.is_some(),
        json,
    };

    let first_run = run_once(plan.clone(), first, stopper, out);

    match fallback {
        Some(sudo) if first_run.pkexec_could_not_ask => {
            if json {
                write!(out, "{}", warning_line(super::root::SUDO_NOTE));
            } else {
                writeln!(out, "\n{}", paint.warning(super::root::SUDO_NOTE));
            }

            let sudo = Attempt {
                runtime,
                launcher: sudo,
                quiet: false,
                json,
            };

            // Steps of the first try ran too, before pkexec could not ask.
            // They do not run again. A failed or cancelled one does, whole,
            // with its `Always` part.
            let done: Vec<_> = first_run
                .succeeded
                .iter()
                .chain(&first_run.skipped)
                .copied()
                .collect();

            let again = Stopper::new(interrupt::listen(runtime));
            let mut second_run = run_once(plan.without(&done), sudo, again, out);
            second_run.succeeded.extend(first_run.succeeded);
            second_run.skipped.extend(first_run.skipped);
            second_run
        }
        Some(_) | None => first_run,
    }
}

/// `--json` without `--yes` or `--dry-run`: nothing on standard output, the
/// reason on standard error.
pub fn cannot_ask(settings: OutputSettings) -> Exit {
    let paint = super::out::stderr_paint(settings.color);
    let error = paint.error("--json cannot ask before a change");
    let hint = paint.hint("pass --yes to carry it out, or --dry-run to see the plan");
    writeln!(std::io::stderr(), "{error}\n{hint}").ok();
    Exit::NeedsYes
}

/// A blank line between printed text and the question after it. A
/// question with nothing printed above goes without, it would look stray.
pub fn set_apart(prompt: &dyn Prompt, asking: Asking, out: &mut Out<'_>) {
    if asking == Asking::Ask && prompt.is_terminal() {
        writeln!(out);
    }
}

/// Whether the plan has steps of the split AUR path. Those never fall back to
/// sudo: the helper finds the build folder through the caller of its stdin,
/// which sudo has not been shown to keep.
fn split_build(plan: &Plan) -> bool {
    plan.steps().iter().any(|step| {
        matches!(
            step.action,
            PlannedAction::User(
                UserAction::ReviewAur { bases: _ } | UserAction::BuildAur { base: _, run: _ }
            ) | PlannedAction::Root(RootAction::InstallBuilt {
                run: _,
                packages: _,
                reason: _,
            })
        )
    })
}

fn run_once(plan: Plan, attempt: Attempt<'_>, stopper: Stopper, out: &mut Out<'_>) -> Ended {
    let Attempt {
        runtime,
        launcher,
        quiet,
        json,
    } = attempt;

    let look = if json {
        Look::Json(Events::new(Box::new(Instant::now)))
    } else {
        Look::Text(
            Show::new(out.paint().style(), launcher.mode(), Box::new(Instant::now)).words(
                if out.verbose() {
                    Words::Shown
                } else {
                    Words::Hinted
                },
            ),
        )
    };

    // The service only asks the context for a repaint, a context without
    // a window takes that and does nothing.
    let run = Arc::new(Running {
        service: apply::spawn(runtime, Wake::none(), launcher),
        gate: Gate::default(),
    });

    // Under `--json` no step waits for typing, and standard input stays
    // the script's.
    let typing = if json {
        None
    } else {
        typing::forward_input(&run)
    };

    run.service.send(ApplyCommand::Run { id: PLAN, plan });

    let ended = follow(&run, stopper, look, quiet, out);

    // The reader puts the terminal's echo back before the command ends.
    run.gate.note(&Report::PlanFinished {
        plan: PLAN,
        succeeded: false,
    });
    if let Some(typing) = typing
        && typing.join().is_err()
    {
        tracing::warn!("the reader of typed answers stopped unexpectedly");
    }

    ended
}

/// Whether pkexec could not even ask: no agent, a broken pkexec, or none
/// at all. A closed dialog or a wrong password is an answer, not this.
const fn could_not_ask(problem: &Problem) -> bool {
    matches!(
        problem,
        Problem::Refused(Refusal::NoAgent | Refusal::Broken)
            | Problem::HelperFailed(HelperFault::Pkexec(_) | HelperFault::Start(_))
    )
}

fn follow(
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

        let finished = events::finishes(&report);

        if quiet && ended.pkexec_could_not_ask && finished {
            break;
        }

        out.write_all(look.report(&report).as_bytes()).ok();
        out.flush().ok();
        write!(std::io::stderr(), "{}", look.take_errors()).ok();

        match report {
            Report::Problem(Problem::Refused(_)) => ended.exit = Exit::Refused,
            Report::Step(Event::Finished {
                step: _,
                outcome: Outcome::Cancelled,
            }) => cancelled = true,
            Report::Step(Event::Finished {
                step,
                outcome: Outcome::Succeeded,
            }) => ended.succeeded.push(step),
            Report::Step(Event::Finished {
                step,
                outcome: Outcome::Skipped,
            }) => ended.skipped.push(step),
            Report::PlanFinished { plan: _, succeeded } => {
                if ended.exit != Exit::Refused {
                    let signalled = cancelled || stopper.signalled().is_some();
                    ended.exit = exit_of(succeeded, signalled.then(|| stopper.exit()));
                }

                break;
            }
            Report::PlanStarted { plan: _, steps: _ }
            | Report::Step(_)
            | Report::Problem(_)
            | Report::Busy { plan: _ }
            | Report::CancelWaits => {}
        }
    }

    ended
}

fn stop(run: &Running, press: u8, look: &mut Look, out: &mut Out<'_>) {
    if let Some(command) = interrupt::command(press) {
        run.service.send(command);
    }

    look.stop();
    if let Some(note) = interrupt::note(press) {
        out.write_all(look.note(note).as_bytes()).ok();
        out.flush().ok();
    }
}
