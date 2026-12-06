//! How a running change reads in the terminal: a `Running` section with
//! each step, the program's output under it and a marked line for how the
//! step ended, problems as `error:` lines, and one closing line.

#[cfg(test)]
mod tests;

use core::time::Duration;
use std::collections::HashMap;
use std::time::Instant;

use toolbox_cli::output::{INDENT, Mark, Paint, Row, Style};
use toolbox_plan::StepId;
use toolbox_plan::protocol::{Event, Mode, Outcome};
use toolbox_services::apply::{Problem, Report};

use super::elapsed::elapsed;
use super::lines::Lines;
use super::said::{failed, refused};
use crate::out::failure_text;

/// Where the time of a step comes from, so the tests can set it.
pub type Clock = Box<dyn Fn() -> Instant>;

/// A failed step's program words: a hint how to see them, or with
/// `--verbose` the words.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Words {
    Hinted,
    Shown,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Printed {
    Nothing,
    /// Something is out, so the next section is set apart.
    Lines,
    /// The `Running` title is out and the last output ended its line.
    Running,
    /// A step's output ended mid-line.
    MidLine,
}

pub struct Show {
    paint: Paint,
    words: Words,
    /// Lines that wait for their mark start this far in, so their text
    /// lines up with the marked ones.
    room: &'static str,
    closing: &'static str,
    steps: Vec<(StepId, String)>,
    begun: HashMap<StepId, Instant>,
    started: Option<Instant>,
    /// The command's work before the plan started, which the closing
    /// time counts too.
    prepared: Duration,
    clock: Clock,
    printed: Printed,
    /// A step was cancelled or a signal came, so a run that did not
    /// finish was stopped.
    stopped: bool,
    /// The `error:` lines since the last [`Show::take_errors`], for standard
    /// error.
    errors: String,
    /// Output cut into the lines a terminal would leave, for a pipe, a file
    /// or a run without colour, and for the last lines of a failed step.
    lines: Lines,
    /// The output is shown as [`Lines`] cut it, not as it comes.
    plain: bool,
    /// The last lines of a failed step, for under the closing error.
    failed_lines: Vec<String>,
}

impl Show {
    pub fn new(style: Style, mode: Mode, clock: Clock) -> Self {
        let dry_run = mode.is_dry_run();
        Self {
            paint: Paint::new(style),
            words: Words::Hinted,
            room: if style == Style::Color { "  " } else { "" },
            closing: if dry_run {
                "Test mode, nothing was changed"
            } else {
                "Done"
            },
            steps: Vec::new(),
            begun: HashMap::new(),
            started: None,
            prepared: Duration::ZERO,
            clock,
            printed: Printed::Nothing,
            stopped: false,
            errors: String::new(),
            lines: Lines::default(),
            plain: false,
            failed_lines: Vec::new(),
        }
    }

    #[must_use = "the show is only of use once it reports"]
    pub const fn words(mut self, words: Words) -> Self {
        self.words = words;
        self
    }

    #[must_use = "the show is only of use once it reports"]
    pub const fn plain(mut self, plain: bool) -> Self {
        self.plain = plain;
        self
    }

    #[must_use = "the show is only of use once it reports"]
    pub const fn prepared(mut self, prepared: Duration) -> Self {
        self.prepared = prepared;
        self
    }

    /// The text `report` adds, maybe none.
    pub fn report(&mut self, report: &Report) -> String {
        match report {
            Report::PlanStarted { plan: _, steps } => {
                self.steps = steps
                    .iter()
                    .map(|listed| (listed.id, listed.commands.join(" ")))
                    .collect();
                self.started = Some((self.clock)());
                String::new()
            }
            Report::Step(Event::Started { step }) => {
                self.begun.insert(*step, (self.clock)());
                self.lines.clear();
                let counter = self.paint.dim(&self.counter(*step));
                let command = format!("{INDENT}{}{counter} {}", self.room, self.command(*step));
                self.step(&command)
            }
            Report::Step(Event::Output { step: _, data }) => self.output(data),
            Report::Step(Event::Finished { step, outcome }) => self.finished(*step, outcome),
            Report::Step(Event::Rejected { reason }) => {
                let text = self
                    .paint
                    .error(&format!("the helper refused the change: {reason}"));

                self.error(&text)
            }
            Report::Step(Event::Accepted | Event::Waiting { step: _ } | Event::Done)
            | Report::CancelWaits => String::new(),
            Report::Problem(problem) => self.problem(problem),
            Report::Busy { plan: _ } => {
                let text = self.paint.error("another change is still running");
                self.error(&text)
            }
            Report::PlanFinished { plan: _, succeeded } => self.rest() + &self.result(*succeeded),
        }
    }

    fn command(&self, step: StepId) -> &str {
        self.steps
            .iter()
            .find(|(id, _)| *id == step)
            .map_or("", |(_, command)| command.as_str())
    }

    /// `[2/5]`, where `step` stands in the plan.
    fn counter(&self, step: StepId) -> String {
        let number = self.steps.iter().position(|(id, _)| *id == step);
        let number = number.map_or(0, |index| index + 1);
        format!("[{number}/{}]", self.steps.len())
    }

    fn output(&mut self, data: &str) -> String {
        let mut text = self.title_once();
        let done = self.lines.push(data);
        let pieces: Vec<String> = if self.plain {
            done.into_iter().map(|line| line + "\n").collect()
        } else {
            data.split_inclusive('\n').map(str::to_owned).collect()
        };

        for piece in pieces {
            text.push_str(&self.piece(&piece));
        }

        text
    }

    /// The lines a step's output waits to end, as they stand: a question
    /// waits for an answer, and the next output goes on after it.
    pub fn idle(&mut self) -> String {
        if !self.plain {
            return String::new();
        }

        let shown = self.lines.pause();
        shown.iter().map(|piece| self.piece(piece)).collect()
    }

    fn piece(&mut self, piece: &str) -> String {
        let start = if self.printed == Printed::MidLine {
            String::new()
        } else {
            format!("{INDENT}{}{INDENT}", self.room)
        };

        self.printed = if piece.ends_with('\n') {
            Printed::Running
        } else {
            Printed::MidLine
        };

        format!("{start}{piece}")
    }

    fn finished(&mut self, step: StepId, outcome: &Outcome) -> String {
        format!("{}{}", self.rest(), self.ended(step, outcome))
    }

    /// The lines the running step left, also after the helper ended.
    fn rest(&mut self) -> String {
        let rest = self.lines.rest();
        if !self.plain {
            // Already on the terminal, kept for the last lines only.
            return String::new();
        }

        rest.iter()
            .map(|line| self.piece(&format!("{line}\n")))
            .collect()
    }

    fn ended(&mut self, step: StepId, outcome: &Outcome) -> String {
        let command = self.command(step).to_owned();
        let (mark, text) = match outcome {
            Outcome::Skipped => return String::new(),
            Outcome::Succeeded => (Mark::On, format!("{command} done")),
            Outcome::Failed {
                cause: _,
                cleanup_failed: _,
            } => {
                if self.words == Words::Hinted {
                    self.failed_lines = self.lines.last().map(str::to_owned).collect();
                }

                (Mark::Problem, format!("{command} failed"))
            }
            Outcome::Cancelled => {
                self.stopped = true;
                (Mark::Off, format!("{command} was cancelled"))
            }
        };

        let mut line = marked(self.paint, mark, &text);
        if let Some(begun) = self.begun.remove(&step) {
            let took = (self.clock)().saturating_duration_since(begun);
            line.push(' ');
            line.push_str(&self.paint.dim(&format!("({})", elapsed(took))));
        }

        self.step(&line)
    }

    fn problem(&mut self, problem: &Problem) -> String {
        let text = match problem {
            Problem::Refused(refusal) => {
                let (said, hint) = refused(*refusal);
                let error = self.paint.error(&format!("not carried out: {said}"));
                format!("{error}\n{}", self.paint.hint(hint))
            }
            Problem::HelperFailed(fault) => {
                let text = failure_text(
                    self.paint,
                    failed(fault.kind()),
                    &fault.detail(),
                    self.words == Words::Shown,
                );

                text.trim_end_matches('\n').to_owned()
            }
        };

        format!("{}{}", self.rest(), self.error(&text))
    }

    fn result(&mut self, succeeded: bool) -> String {
        let total = self
            .started
            .take()
            .map(|start| elapsed(self.prepared + (self.clock)().saturating_duration_since(start)));

        let (text, error) = if succeeded {
            (self.paint.title(self.closing, total.as_deref()), false)
        } else if self.stopped {
            (self.paint.title("Cancelled", total.as_deref()), false)
        } else {
            let mut lines = vec![self.paint.error("the change did not finish")];
            lines.extend(
                self.failed_lines
                    .drain(..)
                    .map(|line| format!("{INDENT}{line}")),
            );
            (lines.join("\n"), true)
        };

        let apart = if self.printed == Printed::Nothing {
            ""
        } else {
            "\n"
        };

        let text = format!("{apart}{text}");
        if error {
            self.error(&text)
        } else {
            self.line(&text)
        }
    }

    pub fn take_errors(&mut self) -> String {
        core::mem::take(&mut self.errors)
    }

    /// A signal stops the run, also one whose last step still ends well.
    pub const fn stop(&mut self) {
        self.stopped = true;
    }

    pub fn note(&mut self, text: &str) -> String {
        let text = self.paint.warning(text);
        self.error(&text)
    }

    /// `Running`, the first time a step shows.
    fn title_once(&mut self) -> String {
        if matches!(self.printed, Printed::Running | Printed::MidLine) {
            return String::new();
        }

        let apart = self.apart();
        self.printed = Printed::Running;
        format!("{apart}{}\n\n", self.paint.title("Running", None))
    }

    fn step(&mut self, text: &str) -> String {
        let title = self.title_once();
        format!("{title}{}", self.close(text))
    }

    /// `text` on a line of its own for standard error. Standard output gets
    /// the end of a line its last output left open.
    fn error(&mut self, text: &str) -> String {
        let apart = self.apart();
        self.errors.push_str(apart);
        self.errors.push_str(text);
        self.errors.push('\n');

        if self.printed == Printed::MidLine {
            self.printed = Printed::Running;
            "\n".to_owned()
        } else {
            String::new()
        }
    }

    /// `text` on a line of its own, set apart from what came before the run.
    fn line(&mut self, text: &str) -> String {
        let apart = self.apart();
        format!("{apart}{}", self.close(text))
    }

    /// One blank line before the first thing the run prints, so it stands
    /// apart from the plan above it.
    const fn apart(&mut self) -> &'static str {
        if !matches!(self.printed, Printed::Nothing) {
            return "";
        }

        self.printed = Printed::Lines;
        "\n"
    }

    /// `text` on a line of its own, after any output that ended mid-line.
    fn close(&mut self, text: &str) -> String {
        let start = if self.printed == Printed::MidLine {
            self.printed = Printed::Running;
            "\n"
        } else {
            ""
        };

        format!("{start}{text}\n")
    }
}

/// `text` behind `mark` as a list draws it, the mark only on a terminal.
fn marked(paint: Paint, mark: Mark, text: &str) -> String {
    // A list of one row keeps the look of every list, without a copy of
    // its colours here.
    let list = paint.list("", None, &[], &[Row::new(mark, [text])]);
    list.lines().last().unwrap_or_default().to_owned()
}
