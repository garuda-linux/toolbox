//! A change from the command line: the plan's steps, the question, then
//! the same apply service the window's Console uses, its output streamed
//! to the terminal.

#[cfg(test)]
mod tests;

mod alone;
mod attempt;
mod elapsed;
mod ended;
mod events;
mod follow;
mod gate;
mod gutter;
mod locked;
mod look;
mod planned;
mod resize;
mod said;
mod show;
mod typing;
mod unfinished;

use core::sync::atomic::AtomicBool;
use std::sync::Arc;

use crossbeam_channel::Receiver;
use tokio::runtime::Handle;
use toolbox_cli::Exit;
use toolbox_cli::args::Confirm;
use toolbox_cli::confirm::{Asking, Prompt, Typed, consent};
use toolbox_cli::output::{Glyph, Paint};
use toolbox_plan::{Plan, PlannedAction, RootAction, StepId, UserAction};
use toolbox_services::apply::{ApplyHandle, Launcher};

pub use self::alone::{hold_run, lock_or_stop, say_waiting};
use self::attempt::Attempt;
pub use self::ended::Ended;
pub use self::events::{
    done as done_line, error as error_line, plan_line, warning as warning_line,
};
use self::gate::Gate;
pub use self::planned::{
    Branch, DRY_RUN_HINT, cannot_ask, glyphs, planned, question, say_nothing, tree_of,
};
use self::planned::{planned_out, unasked_risk};
use self::unfinished::{cut_off, unfinished};
use super::interrupt::{self, Stopper};
use crate::out::Out;
use crate::terminal::{AsBefore, foreground_tty};

/// A plan, and what its question wants typed in place of `y`. A change that
/// went over a queue gets it from [`Notes`](crate::notes::Notes), so no
/// command forgets the question.
#[derive(Debug)]
#[must_use = "a plan does nothing until it is run"]
pub struct ToRun {
    pub plan: Plan,
    pub typed: Option<Typed>,
}

impl From<Plan> for ToRun {
    /// A plan that no queue made, whose question a `y` answers.
    fn from(plan: Plan) -> Self {
        Self { plan, typed: None }
    }
}

struct Running {
    service: ApplyHandle,
    gate: Gate,
    /// Ctrl+C at a step's password question stopped the run. The question
    /// reads the key itself, so no signal comes.
    stopped: AtomicBool,
    /// The steps a first Ctrl+C stops at once.
    at_once: Vec<StepId>,
    /// Ready when the terminal was resized, never off a terminal.
    resized: Receiver<()>,
}

#[expect(
    clippy::too_many_arguments,
    reason = "the ports and the terminal, each a seam the tests use"
)]
pub fn carry_out(
    to_run: impl Into<ToRun>,
    confirm: Confirm,
    runtime: &Handle,
    launcher: Arc<dyn Launcher>,
    prompt: &mut dyn Prompt,
    out: &mut Out<'_>,
) -> Exit {
    let to_run: ToRun = to_run.into();
    let alone = !confirm.dry_run && to_run.plan.changes_system();
    let _lock = match alone.then(|| hold_run(runtime, out.settings())).transpose() {
        Ok(lock) => lock,
        Err(exit) => return exit,
    };

    let planned = to_run.plan.clone();
    let ended = carry_out_steps(to_run, confirm, runtime, launcher, prompt, out, || {});

    // Under `--json` the events name each step that did not end well.
    if !confirm.json
        && let Some(left) = unfinished(&planned, &ended)
    {
        super::out::warn(out.settings(), &left);
    }

    ended.exit
}

/// [`carry_out`], also naming the steps that succeeded, so the queue
/// settles what ran. `agreed` is called once nothing but the run is left to
/// do, never for a dry run asked for or a no.
#[expect(
    clippy::too_many_arguments,
    reason = "the ports and the terminal, each a seam the tests use"
)]
pub fn carry_out_steps(
    to_run: impl Into<ToRun>,
    confirm: Confirm,
    runtime: &Handle,
    launcher: Arc<dyn Launcher>,
    prompt: &mut dyn Prompt,
    out: &mut Out<'_>,
    agreed: impl FnOnce(),
) -> Ended {
    let ToRun { plan, typed } = to_run.into();
    let typed = typed.as_ref();

    if let Some(risk) = unasked_risk(confirm, typed, plan.steps().len()) {
        super::out::warn(out.settings(), risk);
    }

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

    // A stop kills sudo at its question, which leaves the terminal raw.
    let terminal = foreground_tty().and_then(AsBefore::of);

    let agentless = launcher.prepare().err();
    if let Some(terminal) = &terminal {
        terminal.drop_typed_ahead();
    }

    let fallback = (prompt.is_terminal() && agentless.is_none() && !split_build(&plan))
        .then(|| launcher.fallback())
        .flatten();

    let first = Attempt {
        runtime,
        launcher,
        quiet: fallback.is_some() || agentless.is_some(),
        json: confirm.json,
        prepared,
        paint,
    };

    agreed();
    let ended = attempt::run(&plan, &first, (fallback, agentless), stopper, out);

    if let Some(left) = cut_off(&plan, &ended) {
        super::out::warn(out.settings(), &left);
    }

    ended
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

/// Whether the plan has steps of the split AUR path, which never fall back
/// to sudo.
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

fn steps(count: usize) -> String {
    toolbox_text::counted(count, "step", "steps")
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
