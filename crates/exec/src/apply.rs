//! Runs the steps of a plan in order and reports each one. The helper runs
//! root steps with it, the app user steps. How a single command runs is the
//! [`Runner`]'s business, so the order of events is tested without root or
//! real programs.

mod accepting;
mod builtins;
mod download;
mod home;
mod name;
mod printed;
mod runner;
mod snapshot;
mod started;
mod swap;
mod targets;
#[cfg(test)]
mod tests;
mod watch;

use core::panic::AssertUnwindSafe;
use std::panic;

use toolbox_plan::procedure::Invocation;
use toolbox_plan::protocol::{Event, Failure, Leftover, Mode, Outcome};
use toolbox_plan::{Step, StepId};

pub use self::builtins::RunBuiltin;
use self::name::program_name;
pub use self::runner::{BuiltinRunner, EventSink, Procedure, Runner};
use self::swap::{Part, Unstopped};
use crate::report::failure;

pub fn apply<A>(
    mode: Mode,
    steps: &[Step<A>],
    runner: &mut dyn BuiltinRunner<A::Builtin>,
    sink: &mut dyn EventSink,
) -> bool
where
    A: Procedure,
{
    apply_gated(mode, steps, &[], runner, sink)
}

/// Like [`apply`], but first waits before each step named in `gates`, and
/// the run ends where the wait does.
pub fn apply_gated<A>(
    mode: Mode,
    steps: &[Step<A>],
    gates: &[StepId],
    runner: &mut dyn BuiltinRunner<A::Builtin>,
    sink: &mut dyn EventSink,
) -> bool
where
    A: Procedure,
{
    sink.send(Event::Accepted);

    let mut all_ok = true;

    for (at, step) in steps.iter().enumerate() {
        // Built once: a config file write carries its whole text.
        let procedure = step.action.procedure();
        let _step = span(step, &procedure).entered();
        let proceeds = !gates.contains(&step.id) || runner.wait_to_proceed(step.id, sink);
        let part = Part::of(steps, at);
        let runs = proceeds
            && (mode == Mode::DryRun || part == Part::Install || !runner.finish_requested());

        // Reported without a start, not left out: a plan whose rest is
        // missing would read as finished.
        let outcome = if runs {
            sink.send(Event::Started { step: step.id });

            match mode {
                Mode::DryRun => Outcome::Skipped,
                Mode::Run if part == Part::Outside => {
                    run_procedure(step.id, &procedure, runner, sink)
                }
                Mode::Run => run_procedure(step.id, &procedure, &mut Unstopped(runner), sink),
            }
        } else {
            Outcome::Cancelled
        };

        let ok = matches!(outcome, Outcome::Succeeded | Outcome::Skipped);

        sink.send(Event::Finished {
            step: step.id,
            outcome,
        });

        if !ok {
            all_ok = false;
            break;
        }
    }

    sink.send(Event::Done);
    all_ok
}

/// Never the arguments, which can hold a config file or a user's words.
/// Debug, so the helper's info-level stderr never shows it.
pub fn step_span<A>(step: &Step<A>) -> tracing::Span
where
    A: Procedure,
{
    span(step, &step.action.procedure())
}

fn span<A, B>(step: &Step<A>, procedure: &[Invocation<B>]) -> tracing::Span {
    tracing::debug_span!("step", index = %step.id, program = program_name(procedure))
}

/// After the first failure or cancel only [`Invocation::Always`] runs, and
/// each [`Invocation::Cleanup`] whose set-up succeeded. A failure alone
/// lets each [`Invocation::RunRegardless`] run too. The step reports
/// that first failure, or the always part's own one.
fn run_procedure<B>(
    step: StepId,
    procedure: &[Invocation<B>],
    runner: &mut dyn BuiltinRunner<B>,
    sink: &mut dyn EventSink,
) -> Outcome
where
    B: RunBuiltin,
{
    let mut result = Outcome::Skipped;
    let mut failed = None;
    let mut left = Vec::new();
    let mut succeeded = Vec::with_capacity(procedure.len());
    let mut done = false;
    let mut cancelled = false;

    for invocation in procedure {
        let failure_ends = !matches!(invocation, Invocation::RunRegardless(_));
        let over = done || cancelled || (failure_ends && failed.is_some());

        if !runs(invocation, &succeeded, over) {
            succeeded.push(false);
            continue;
        }

        let outcome = guarded(step, invocation, runner, sink);
        succeeded.push(outcome == Outcome::Succeeded);

        match outcome {
            Outcome::Succeeded => result = Outcome::Succeeded,
            Outcome::Skipped => {
                if matches!(invocation, Invocation::Builtin(builtin) if builtin.ends_step_when_skipped())
                {
                    done = true;

                    // What ran before it only checked.
                    result = Outcome::Skipped;
                }
            }
            Outcome::Failed {
                cause: _,
                cleanup_failed: _,
            }
            | Outcome::Cancelled => {
                if let Invocation::Cleanup {
                    command: _,
                    leftover,
                    undoes: _,
                } = invocation
                {
                    sink.send(Event::Output {
                        step,
                        data: format!("The cleanup failed too: {leftover}.\r\n"),
                    });
                    left.push(*leftover);
                }

                cancelled |= outcome == Outcome::Cancelled;
                failed = failed.or(Some(outcome));
            }
        }
    }

    with_leftovers(failed.unwrap_or(result), left)
}

/// `succeeded` holds one entry per invocation before this one. `over` is
/// set by a failure, a cancel, or a check that found the work done.
fn runs<B>(invocation: &Invocation<B>, succeeded: &[bool], over: bool) -> bool {
    match invocation {
        Invocation::Always(_) => true,
        Invocation::Cleanup {
            command: _,
            leftover: _,
            undoes,
        } => succeeded.get(*undoes).copied().unwrap_or(false),
        Invocation::Run(_)
        | Invocation::RunRegardless(_)
        | Invocation::RunAccepting {
            command: _,
            accepted: _,
        }
        | Invocation::RunUnlessPrinted {
            command: _,
            failure: _,
        }
        | Invocation::RunWithTargetsFrom { query: _, run: _ }
        | Invocation::RunWithUnmetFrom { test: _, run: _ }
        | Invocation::RunWithOrphansFrom { query: _, run: _ }
        | Invocation::RunUnlessItRemovesProtected { preview: _, run: _ }
        | Invocation::DownloadBeforeRemoval { preview: _, run: _ }
        | Invocation::Builtin(_)
        | Invocation::WatchStart(_)
        | Invocation::Feed {
            command: _,
            input: _,
        } => !over,
    }
}

/// A step whose cleanup failed reports it as failed with what was left,
/// also after a cancel: the next repair refuses until it is gone.
fn with_leftovers(outcome: Outcome, left: Vec<Leftover>) -> Outcome {
    if left.is_empty() {
        return outcome;
    }

    match outcome {
        Outcome::Failed {
            cause,
            mut cleanup_failed,
        } => {
            cleanup_failed.extend(left);
            Outcome::Failed {
                cause,
                cleanup_failed,
            }
        }
        Outcome::Succeeded | Outcome::Skipped | Outcome::Cancelled => Outcome::Failed {
            cause: Failure::Unknown,
            cleanup_failed: left,
        },
    }
}

/// Runs `invocation` and turns a panic into a failed outcome, so a bug in
/// one command still leaves the step's [`Invocation::Always`] part and the
/// final [`Event::Done`] to come. A panicking cleanup fails alone, the
/// cleanups after it still run.
fn guarded<B>(
    step: StepId,
    invocation: &Invocation<B>,
    runner: &mut dyn BuiltinRunner<B>,
    sink: &mut dyn EventSink,
) -> Outcome
where
    B: RunBuiltin,
{
    // What a panic left half done in the runner or the sink is not relied
    // on: after it only cleanup commands start, each from scratch.
    // toolbox-lint: allow(catch-unwind) The cleanup steps after a bug must still run.
    let caught = panic::catch_unwind(AssertUnwindSafe(|| {
        run_once(step, invocation, &mut *runner, &mut *sink)
    }));

    caught.unwrap_or_else(|_panic| {
        failure(
            step,
            sink,
            "this step stopped unexpectedly, which is an error in Garuda Toolbox itself",
        )
    })
}

fn run_once<B>(
    step: StepId,
    invocation: &Invocation<B>,
    runner: &mut dyn BuiltinRunner<B>,
    sink: &mut dyn EventSink,
) -> Outcome
where
    B: RunBuiltin,
{
    match invocation {
        Invocation::Always(command)
        | Invocation::Cleanup {
            command,
            leftover: _,
            undoes: _,
        } => runner.run_always(step, command, sink),
        Invocation::Run(command) | Invocation::RunRegardless(command) => {
            runner.run(step, command, sink)
        }
        Invocation::RunAccepting { command, accepted } => {
            accepting::run(step, command, *accepted, runner, sink)
        }
        Invocation::RunUnlessPrinted { command, failure } => {
            printed::run(step, command, *failure, runner, sink)
        }
        Invocation::RunWithTargetsFrom { query, run } => {
            targets::repeated(step, query, run, runner, sink)
        }
        Invocation::RunWithOrphansFrom { query, run } => {
            targets::orphans(step, query, run, runner, sink)
        }
        Invocation::RunWithUnmetFrom { test, run } => targets::unmet(step, test, run, runner, sink),
        Invocation::RunUnlessItRemovesProtected { preview, run } => {
            targets::unless_protected(step, preview, run, runner, sink)
        }
        Invocation::DownloadBeforeRemoval { preview, run } => {
            targets::before_removal(step, preview, run, runner, sink)
        }
        Invocation::Builtin(builtin) => builtin.run(step, runner, sink),
        Invocation::WatchStart(show) => started::watch(step, show, runner, sink),
        Invocation::Feed {
            command,
            input: Some(input),
        } => runner.feed(step, command, input, sink),
        Invocation::Feed {
            command,
            input: None,
        } => failure(
            step,
            sink,
            format!("the secret for {} did not arrive", command.program().name()),
        ),
    }
}
