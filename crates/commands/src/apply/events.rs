//! A change as JSON Lines for `--json`, one object per line: `plan`, then
//! `started`, `output` and `finished` for each step, `error` for a problem
//! and `done` at the end. A `warning` for a note may come anywhere, even
//! before `plan`. The names are part of the interface, as the exit codes
//! are. Each line starts with `"schema": 1`, the version of these names.

#[cfg(test)]
mod tests;

use std::collections::HashMap;
use std::time::Instant;

use serde::Serialize;
use toolbox_cli::output::json_line;
use toolbox_plan::protocol::{Event, Outcome};
use toolbox_plan::{Plan, PlannedAction, RemoteAction, RootAction, StepId, UserAction};
use toolbox_pty::Screen;
use toolbox_services::apply::{Listed, Problem, Report};

use super::locked::Locked;
use super::said::{LOCK_HINT, OTHERS_RUN, failed, refused};
use super::show::Clock;

#[derive(Serialize)]
#[serde(tag = "event", rename_all = "kebab-case")]
enum Line<'a> {
    Plan {
        steps: Vec<Planned<'a>>,
    },
    Started {
        step: usize,
        of: usize,
        command: &'a [String],
    },
    Output {
        step: usize,
        line: &'a str,
    },
    Finished {
        step: usize,
        outcome: Ended,
        seconds: f64,
    },
    Error {
        message: &'a str,
        #[serde(skip_serializing_if = "Option::is_none")]
        detail: Option<&'a str>,
        #[serde(skip_serializing_if = "Option::is_none")]
        hint: Option<&'a str>,
    },
    /// A note beside the run, such as the sudo fallback.
    Warning {
        message: &'a str,
    },
    Done {
        ok: bool,
    },
}

#[derive(Serialize)]
struct Planned<'a> {
    step: usize,
    command: &'a [String],
}

#[derive(Clone, Copy, Serialize)]
#[serde(rename_all = "kebab-case")]
enum Ended {
    Done,
    Failed,
    Cancelled,
    /// A dry run of the helper, or nothing to do for the step.
    Skipped,
}

pub(super) struct Events {
    /// The plan's steps in their order, each with its command lines.
    steps: Vec<Listed>,
    begun: HashMap<StepId, Instant>,
    clock: Clock,
    /// Output of the running step, cut into lines without escapes.
    lines: Screen,
    running: Option<StepId>,
    /// pacman said in the running step, or in the one that failed, that its
    /// database is locked.
    locked: Locked,
    /// A step was cancelled or a signal stopped the run, which ends as
    /// cancelled, not as a change that did not finish.
    stopped: bool,
}

impl Events {
    pub fn new(clock: Clock) -> Self {
        Self {
            steps: Vec::new(),
            begun: HashMap::new(),
            clock,
            lines: Screen::default(),
            running: None,
            locked: Locked::default(),
            stopped: false,
        }
    }

    pub fn report(&mut self, report: &Report) -> String {
        match report {
            Report::PlanStarted { plan: _, steps } => {
                self.steps.clone_from(steps);
                String::new()
            }
            Report::Step(Event::Started { step }) => {
                self.begun.insert(*step, (self.clock)());
                self.lines = Screen::default();
                self.running = Some(*step);
                self.locked.forget();
                json_line(&Line::Started {
                    step: self.number(*step),
                    of: self.steps.len(),
                    command: self.command(*step),
                })
            }
            Report::Step(Event::Output { step, data }) => self.output(*step, data),
            Report::Step(Event::Finished { step, outcome }) => self.finished(*step, outcome),
            Report::Step(Event::Rejected { reason }) => {
                error("the helper refused the change", Some(reason))
            }
            Report::Step(Event::OthersRun) => warning(OTHERS_RUN),
            Report::Step(Event::Accepted | Event::Waiting { step: _ } | Event::Done)
            | Report::OthersEnded
            | Report::CutOff
            | Report::CancelWaits => String::new(),
            Report::Problem(Problem::Refused(refusal)) => {
                let (said, hint) = refused(*refusal);
                error_with(&format!("not carried out: {said}"), Some(hint), None)
            }
            Report::Problem(Problem::HelperFailed(fault)) => {
                let said = error(failed(fault.kind()), Some(&fault.detail()));
                format!("{}{said}", self.rest())
            }
            Report::Busy { plan: _ } => error("another change is still running", None),
            Report::PlanFinished { succeeded } => {
                format!("{}{}", self.rest(), self.done(*succeeded))
            }
        }
    }

    /// A signal came. A run whose steps all end well is done all the same.
    pub const fn stop(&mut self) {
        self.stopped = true;
    }

    /// `done`, after the `error` line text mode's `the change did not
    /// finish` stands for.
    fn done(&self, succeeded: bool) -> String {
        if succeeded || self.stopped {
            return done(succeeded);
        }

        format!(
            "{}{}",
            error_with(
                "the change did not finish",
                self.locked.seen().then_some(LOCK_HINT),
                None
            ),
            done(false)
        )
    }

    /// Where `step` stands in the plan, from 1.
    fn number(&self, step: StepId) -> usize {
        let index = self.steps.iter().position(|listed| listed.id == step);
        index.map_or(0, |index| index + 1)
    }

    fn command(&self, step: StepId) -> &[String] {
        self.steps
            .iter()
            .find(|listed| listed.id == step)
            .map_or(&[], |listed| listed.commands.as_slice())
    }

    /// One `output` line for each line `data` completes. The rest waits
    /// for its line break, or for the step's end.
    fn output(&mut self, step: StepId, data: &str) -> String {
        self.locked.feed(data);
        let number = self.number(step);

        self.lines
            .feed(data)
            .iter()
            .map(|line| json_line(&Line::Output { step: number, line }))
            .collect()
    }

    /// An `output` line for each line the running step left, also when
    /// the helper ended before the step did.
    fn rest(&mut self) -> String {
        let Some(step) = self.running.take() else {
            return String::new();
        };

        let number = self.number(step);
        self.lines
            .end()
            .iter()
            .map(|line| json_line(&Line::Output { step: number, line }))
            .collect()
    }

    fn finished(&mut self, step: StepId, outcome: &Outcome) -> String {
        let number = self.number(step);
        let mut text = self.rest();

        let seconds = self.begun.remove(&step).map_or(0.0_f64, |begun| {
            let took = (self.clock)().saturating_duration_since(begun);
            (took.as_secs_f64() * 1_000.0_f64).round() / 1_000.0_f64
        });

        let outcome = match outcome {
            Outcome::Succeeded => Ended::Done,
            Outcome::Failed {
                cause: _,
                cleanup_failed: _,
            } => Ended::Failed,
            Outcome::Cancelled => {
                self.stopped = true;
                Ended::Cancelled
            }
            Outcome::Skipped => Ended::Skipped,
        };

        text.push_str(&json_line(&Line::Finished {
            step: number,
            outcome,
            seconds,
        }));
        text
    }
}

/// The `plan` line, the steps numbered from 1.
pub fn planned(plan: &Plan) -> String {
    let commands: Vec<Vec<String>> = plan
        .steps()
        .iter()
        .map(|step| step.action.command_lines())
        .collect();

    plan_line(&commands)
}

pub fn plan_line(commands: &[Vec<String>]) -> String {
    let steps = commands
        .iter()
        .enumerate()
        .map(|(index, command)| Planned {
            step: index + 1,
            command,
        })
        .collect();

    json_line(&Line::Plan { steps })
}

/// An `error` line. A second line of `text` is its hint, as the texts of
/// the commands carry it.
pub fn error(text: &str, detail: Option<&str>) -> String {
    let (message, hint) = text
        .split_once('\n')
        .map_or((text, None), |(message, hint)| (message, Some(hint)));

    error_with(message, hint, detail)
}

/// An `error` line with its hint and the program's own words apart.
fn error_with(message: &str, hint: Option<&str>, detail: Option<&str>) -> String {
    json_line(&Line::Error {
        message,
        detail: detail.filter(|detail| !detail.trim().is_empty()),
        hint,
    })
}

/// A `warning` line for a note the change goes on after.
pub fn warning(message: &str) -> String {
    json_line(&Line::Warning { message })
}

pub fn done(ok: bool) -> String {
    json_line(&Line::Done { ok })
}

/// What a change that would do nothing prints: a plan without steps that
/// ended well.
pub fn nothing() -> String {
    format!("{}{}", planned(&Plan::new([])), done(true))
}

/// A step that wants answers typed while it runs: paru's questions, the AUR
/// review, an editor, or a repair script of garuda-update, which asks "Are
/// you sure?" itself. Only the keyring one runs without a question. JSON
/// Lines leave nobody to type them.
pub(super) const fn needs_typing(action: &PlannedAction) -> bool {
    matches!(
        action,
        PlannedAction::User(
            UserAction::UpgradeAur
                | UserAction::InstallAur { packages: _ }
                | UserAction::ReviewAur { bases: _ }
                | UserAction::EditFile { editor: _, copy: _ }
        ) | PlannedAction::Root(RootAction::GarudaUpdateRemote {
            action: RemoteAction::Fix
                | RemoteAction::FullFix
                | RemoteAction::ResetAudio
                | RemoteAction::ResetSnapper
                | RemoteAction::Reinstall,
            questions: _,
        })
    )
}

/// Whether `report` ends the plan.
pub(super) const fn finishes(report: &Report) -> bool {
    matches!(report, Report::PlanFinished { succeeded: _ })
}

/// The steps that take a stop as a cancel: the AUR review cancels its
/// capture and its question, as no build should start after a Ctrl+C.
pub(super) fn at_once(plan: &Plan) -> Vec<StepId> {
    plan.steps()
        .iter()
        .filter(|step| {
            matches!(
                step.action,
                PlannedAction::User(UserAction::ReviewAur { bases: _ })
            )
        })
        .map(|step| step.id)
        .collect()
}
