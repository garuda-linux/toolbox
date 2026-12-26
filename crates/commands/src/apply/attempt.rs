//! The run after the question: through pkexec, and through sudo when
//! pkexec could not ask.

use core::num::NonZeroUsize;
use core::sync::atomic::AtomicBool;
use core::time::Duration;
use std::io::{self, IsTerminal as _};
use std::sync::Arc;
use std::time::Instant;

use tokio::runtime::Handle;
use toolbox_cli::Exit;
use toolbox_cli::output::{Paint, Style};
use toolbox_plan::Plan;
use toolbox_services::apply::{self, ApplyCommand, Launcher, PlanId, Report};
use toolbox_services::queue::Marked;
use toolbox_services::waking::Wake;
use toolbox_system::AgentError;

use super::events::{self, Events, done, error, warning};
use super::follow::{follow, put};
use super::gate::Gate;
use super::look::Look;
use super::resize::{self, program_size};
use super::show::{Show, Words};
use super::{Ended, Running, typing};
use crate::interrupt::Stopper;
use crate::out::{Out, say_error};

const PLAN: PlanId = PlanId::new(1);

const AGENT_HINT: &str = "run it again, `systemctl status polkit` tells whether polkit works";

#[derive(Clone)]
pub(super) struct Attempt<'a> {
    pub runtime: &'a Handle,
    pub launcher: Arc<dyn Launcher>,
    /// A pkexec that could not ask stays unprinted, as the caller tries
    /// another way.
    pub quiet: bool,
    pub json: bool,
    /// The command's work before the question, for the closing time.
    pub prepared: Duration,
    pub paint: Paint,
}

/// Runs `plan` as `first` says. When pkexec could not ask, it runs what is
/// left through `sudo`, or ends with the reason `agentless` gives.
pub(super) fn run(
    plan: &Plan,
    first: &Attempt<'_>,
    (sudo, agentless): (Option<Arc<dyn Launcher>>, Option<Arc<AgentError>>),
    mut stopper: Stopper,
    out: &mut Out<'_>,
) -> Ended {
    let first_run = run_once(plan.clone(), first.clone(), &mut stopper, out);
    let Some(note) = first_run.pkexec_could_not_ask else {
        return first_run;
    };

    if let Some(error) = agentless {
        say_agentless(&error, first.json, out);
        return Ended {
            exit: Exit::Refused,
            ..first_run
        };
    }

    let Some(sudo) = sudo else {
        return first_run;
    };

    if first.json {
        write!(out, "{}", warning(note));
    } else {
        writeln!(out, "\n{}", first.paint.warning(note));
    }

    // Steps of the first try ran too, before pkexec could not ask.
    // They do not run again. A failed or cancelled one does, whole,
    // with its `Always` part.
    let done = first_run.ended_well_steps();
    let sudo = Attempt {
        launcher: sudo,
        quiet: false,
        ..first.clone()
    };

    run_once(plan.clone().without(&done), sudo, &mut stopper, out).after(first_run)
}

/// Neither the text agent nor a desktop one could ask for the password.
fn say_agentless(why: &AgentError, json: bool, out: &mut Out<'_>) {
    let said =
        format!("not carried out: the password question could not be set up, {why}\n{AGENT_HINT}");

    if json {
        write!(out, "{}{}", error(&said, None), done(false));
    } else {
        say_error(out, &said);
    }
}

fn run_once(plan: Plan, attempt: Attempt<'_>, stopper: &mut Stopper, out: &mut Out<'_>) -> Ended {
    let Attempt {
        runtime,
        launcher,
        quiet,
        json,
        prepared,
        paint,
    } = attempt;

    let terminal = if json { None } else { resize::terminal() };
    let look = if json {
        Look::Json(Box::new(Events::new(Box::new(Instant::now))))
    } else {
        Look::Text(Box::new(
            Show::new(paint, launcher.mode(), Box::new(Instant::now))
                .words(if out.verbose() {
                    Words::Shown
                } else {
                    Words::Hinted
                })
                .prepared(prepared)
                .plain(plain_output(out))
                .width(out.columns().map(NonZeroUsize::get))
                .copied(!io::stdout().is_terminal()),
        ))
    };

    // Also a signal while the text agent registered: nothing may ask now.
    if stopper.signalled().is_some() {
        show_stopped(&plan, look, out);
        return Ended::early(stopper.exit());
    }

    let run = Arc::new(Running {
        service: apply::spawn(runtime, Wake::none(), launcher),
        gate: Gate::default(),
        stopped: AtomicBool::new(false),
        at_once: events::at_once(&plan),
        resized: terminal.map_or_else(crossbeam_channel::never, |_| resize::listen(runtime)),
    });

    // Under `--json` no step waits for typing, and standard input stays
    // the script's.
    let typing = if json {
        None
    } else {
        typing::forward_input(&run)
    };

    if let Some((columns, rows)) = terminal {
        run.service
            .send(ApplyCommand::Resize(program_size(columns, rows)));
    }

    // `queue apply` marked its changes before it came here.
    run.service.send(ApplyCommand::Run {
        id: PLAN,
        plan,
        marked: Marked::nothing(),
    });

    let ended = follow(&run, stopper, look, quiet, out);

    // The reader puts the terminal's echo back before the command ends.
    run.gate.note(&Report::PlanFinished { succeeded: false });
    if let Some(typing) = typing
        && typing.join().is_err()
    {
        tracing::warn!("the reader of typed answers stopped unexpectedly");
    }

    ended
}

/// The end of a run that a signal stopped before it started.
fn show_stopped(plan: &Plan, mut look: Look, out: &mut Out<'_>) {
    let steps = apply::listed(plan);
    put(out, &mut look, |look| {
        let started = look.report(&Report::PlanStarted { plan: PLAN, steps });
        look.stop();
        let finished = look.report(&Report::PlanFinished { succeeded: false });

        [started, finished].concat()
    });
}

/// Whether a step's output is cut into the lines a terminal would leave:
/// in a pipe, a file and without colour.
fn plain_output(out: &Out<'_>) -> bool {
    out.paint().style() != Style::Color || !io::stdout().is_terminal()
}
