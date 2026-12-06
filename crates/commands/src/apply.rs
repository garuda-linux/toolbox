//! A change from the command line: the plan's steps, the question, then
//! the same apply service the window's Console uses, its output streamed
//! to the terminal.

#[cfg(test)]
mod tests;

mod elapsed;
mod ended;
mod events;
mod follow;
mod gate;
mod gutter;
mod look;
mod planned;
mod resize;
mod said;
mod show;
mod typing;

use core::num::NonZeroUsize;
use core::time::Duration;
use std::io::IsTerminal as _;
use std::sync::Arc;
use std::time::Instant;

use crossbeam_channel::Receiver;
use tokio::runtime::Handle;
use toolbox_cli::Exit;
use toolbox_cli::args::Confirm;
use toolbox_cli::confirm::{Asking, Prompt, consent};
use toolbox_cli::output::{Glyph, Paint, Style};
use toolbox_plan::{Plan, PlannedAction, RootAction, UserAction};
use toolbox_services::apply::{self, ApplyCommand, ApplyHandle, Launcher, PlanId, Report};
use toolbox_services::waking::Wake;

pub use self::ended::Ended;
use self::events::Events;
pub use self::events::{
    done as done_line, error as error_line, nothing as nothing_lines, plan_line,
    warning as warning_line,
};
use self::follow::follow;
use self::gate::Gate;
use self::look::Look;
use self::planned::planned_out;
pub use self::planned::{Branch, cannot_ask, glyphs, planned, question, tree_of};
use self::resize::program_size;
use self::show::{Show, Words};
use super::interrupt::{self, Stopper};
use crate::out::Out;

const PLAN: PlanId = PlanId::new(1);

struct Running {
    service: ApplyHandle,
    gate: Gate,
    /// Ready when the terminal was resized, never off a terminal.
    resized: Receiver<()>,
}

#[derive(Clone)]
struct Attempt<'a> {
    runtime: &'a Handle,
    launcher: Arc<dyn Launcher>,
    /// A pkexec that could not ask stays unprinted, as the caller tries
    /// another way.
    quiet: bool,
    json: bool,
    /// The command's work before the question, for the closing time.
    prepared: Duration,
    paint: Paint,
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
        return Ended::early(cannot_ask());
    }

    let plan = if confirm.yes { plan.unattended() } else { plan };
    let count = plan.steps().len();
    let glyphs = glyphs(out.settings().glyphs, !confirm.json && count > 0);
    let paint = out.paint().glyphs(glyphs);
    if let Some(exit) = planned_out(paint, &plan, confirm, prompt.is_terminal(), out) {
        return Ended::early(exit);
    }

    set_apart(prompt, confirm.asking(), out);
    let prepared = out.begun().elapsed();

    // Made before the question, so a signal while it waits, or between
    // the answer and the run, stops the change instead of counting as stale.
    let stopper = Stopper::new(interrupt::listen(runtime));
    let consent = consent(prompt, confirm.asking(), &question(glyphs, count), typed);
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

    let first = Attempt {
        runtime,
        launcher,
        quiet: fallback.is_some(),
        json: confirm.json,
        prepared,
        paint,
    };

    let first_run = run_once(plan.clone(), first.clone(), stopper, out);

    match fallback {
        Some(sudo) if first_run.pkexec_could_not_ask => {
            if confirm.json {
                write!(out, "{}", warning_line(super::root::SUDO_NOTE));
            } else {
                writeln!(out, "\n{}", paint.warning(super::root::SUDO_NOTE));
            }

            let sudo = Attempt {
                launcher: sudo,
                quiet: false,
                ..first
            };

            // Steps of the first try ran too, before pkexec could not ask.
            // They do not run again. A failed or cancelled one does, whole,
            // with its `Always` part.
            let done = first_run.ended_well_steps();

            let again = Stopper::new(interrupt::listen(runtime));
            let mut second_run = run_once(plan.without(&done), sudo, again, out);
            second_run.succeeded.extend(first_run.succeeded);
            second_run.skipped.extend(first_run.skipped);
            second_run
        }
        Some(_) | None => first_run,
    }
}

/// A blank line between printed text and the question after it. A
/// question with nothing printed above goes without, it would look stray.
pub fn set_apart(prompt: &dyn Prompt, asking: Asking, out: &mut Out<'_>) {
    if asking == Asking::Ask && prompt.is_terminal() {
        writeln!(out);
    }
}

/// The question of a change that runs without the apply service, after its
/// plan is printed. `Some` ends the command: a dry run, a refusal or a signal.
pub fn confirmed(
    prompt: &mut dyn Prompt,
    confirm: Confirm,
    ask: interrupt::Ask<'_>,
    runtime: &Handle,
    out: &mut Out<'_>,
) -> Option<Exit> {
    if confirm.dry_run {
        return Some(Exit::Success);
    }

    if !confirm.json {
        set_apart(prompt, confirm.asking(), out);
    }

    interrupt::asked(prompt, confirm.asking(), ask, runtime, out)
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
                .copied(!std::io::stdout().is_terminal()),
        ))
    };

    launcher.prepare();

    // The service only asks the context for a repaint, a context without
    // a window takes that and does nothing.
    let run = Arc::new(Running {
        service: apply::spawn(runtime, Wake::none(), launcher),
        gate: Gate::default(),
        resized: if terminal.is_some() {
            resize::listen(runtime)
        } else {
            crossbeam_channel::never()
        },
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

/// Whether a step's output is cut into the lines a terminal would leave:
/// in a pipe, a file and without colour.
fn plain_output(out: &Out<'_>) -> bool {
    out.paint().style() != Style::Color || !std::io::stdout().is_terminal()
}

/// `1 step`, `3 steps`.
fn steps(count: usize) -> String {
    if count == 1 {
        "1 step".to_owned()
    } else {
        format!("{count} steps")
    }
}

/// `◆ title · summary`, the head of a plan and the end of its run.
fn headline(paint: Paint, title: &str, summary: &str) -> String {
    format!(
        "{} {} {} {}",
        paint.sign(Glyph::Title),
        paint.title(title, None),
        paint.sign(Glyph::Separator),
        paint.dim(summary)
    )
}
