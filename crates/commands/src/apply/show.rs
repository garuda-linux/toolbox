//! How a running change reads in the terminal: each step under a running
//! sign, the program's output behind a gutter, a sign for how the step
//! ended with its time, problems as `error:` lines, and one closing line.

#[cfg(test)]
mod tests;

mod cut;
mod end;

use core::time::Duration;
use std::collections::HashMap;
use std::time::Instant;

use toolbox_cli::output::{Glyph, Paint};
use toolbox_plan::protocol::{Event, Failure, Mode, Outcome};
use toolbox_plan::{Area, StepId};
use toolbox_services::apply::{Problem, Report};
use unicode_width::UnicodeWidthStr as _;

use self::cut::Cut;
use self::end::with_hint;
use super::elapsed::elapsed;
use super::gutter::Gutter;
use super::locked::Locked;
use super::said::{failed, refused};
use crate::out::failure_text;

/// The columns the gutter takes in front of a program's output.
pub const GUTTER_WIDTH: u16 = 3;

/// Where the time of a step comes from, so the tests can set it.
pub type Clock = Box<dyn Fn() -> Instant>;

/// A failed helper's own words: a hint how to see them, or with
/// `--verbose` the words.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Words {
    Hinted,
    Shown,
}

/// A step of the plan as the run shows it.
struct Step {
    id: StepId,
    label: &'static str,
    area: Area,
    ended: bool,
}

pub struct Show {
    paint: Paint,
    words: Words,
    /// The title of a run that finished.
    done: &'static str,
    steps: Vec<Step>,
    begun: HashMap<StepId, Instant>,
    succeeded: usize,
    /// The step that failed and why, for the error under the closing line.
    failure: Option<(&'static str, Failure)>,
    started: Option<Instant>,
    /// The command's work before the plan started, which the closing
    /// time counts too.
    prepared: Duration,
    clock: Clock,
    /// Something is out, so the run is set apart from the question.
    printed: bool,
    /// A step was cancelled or a signal came, so a run that did not
    /// finish was stopped.
    stopped: bool,
    /// An `error:` line was said, so the closing needs none of its own.
    said_error: bool,
    /// The lines since the last [`Show::take_errors`], for standard error.
    errors: String,
    /// The `error:` and `hint:` lines, held for under the closing line.
    held: String,
    /// `None` shows the output as it comes.
    cut: Option<Cut>,
    /// pacman said its database is locked in the running step, or in the
    /// step that failed, which a cleanup step after it does not forget.
    locked: Locked,
    gutter: Gutter,
    /// The terminal's columns, where the times of the steps end.
    width: Option<usize>,
}

impl Show {
    pub fn new(paint: Paint, mode: Mode, clock: Clock) -> Self {
        Self {
            paint,
            words: Words::Hinted,
            done: if mode.is_dry_run() {
                "Test mode, nothing was changed"
            } else {
                "Done"
            },
            steps: Vec::new(),
            begun: HashMap::new(),
            succeeded: 0,
            failure: None,
            started: None,
            prepared: Duration::ZERO,
            clock,
            printed: false,
            stopped: false,
            said_error: false,
            errors: String::new(),
            held: String::new(),
            cut: None,
            locked: Locked::default(),
            gutter: gutter(paint),
            width: None,
        }
    }

    #[must_use = "the show is only of use once it reports"]
    pub const fn words(mut self, words: Words) -> Self {
        self.words = words;
        self
    }

    #[must_use = "the show is only of use once it reports"]
    pub fn plain(mut self, plain: bool) -> Self {
        self.cut = plain.then(Cut::default);
        self
    }

    /// Keeps the last lines of plain output for under a failed step's
    /// error, when standard output is not the terminal.
    #[must_use = "the show is only of use once it reports"]
    pub fn copied(mut self, copied: bool) -> Self {
        self.cut = self.cut.map(|cut| cut.keeping(copied));
        self
    }

    #[must_use = "the show is only of use once it reports"]
    pub const fn prepared(mut self, prepared: Duration) -> Self {
        self.prepared = prepared;
        self
    }

    /// The terminal's columns, `None` in a pipe.
    #[must_use = "the show is only of use once it reports"]
    pub const fn width(mut self, width: Option<usize>) -> Self {
        self.width = width;
        self
    }

    pub const fn resize(&mut self, columns: usize) {
        self.width = Some(columns);
    }

    /// The text `report` adds, maybe none.
    pub fn report(&mut self, report: &Report) -> String {
        match report {
            Report::PlanStarted { plan: _, steps } => {
                self.steps = steps
                    .iter()
                    .map(|step| Step {
                        id: step.id,
                        label: step.label,
                        area: step.area,
                        ended: false,
                    })
                    .collect();
                self.started = Some((self.clock)());
                String::new()
            }
            Report::Step(Event::Started { step }) => self.step_started(*step),
            Report::Step(Event::Output { step: _, data }) => self.output(data),
            Report::Step(Event::Finished { step, outcome }) => {
                [self.rest(), self.ended(*step, outcome)].concat()
            }
            Report::Step(Event::Rejected { reason }) => {
                let text = self
                    .paint
                    .error(&format!("the helper refused the change: {reason}"));

                self.error(&text)
            }
            Report::Step(Event::OthersRun) => self.others_run(),
            Report::Step(Event::Accepted | Event::Waiting { step: _ } | Event::Done)
            | Report::OthersEnded
            | Report::CutOff
            | Report::CancelWaits => String::new(),
            Report::Problem(problem) => self.problem(problem),
            Report::Busy { plan: _ } => {
                let text = self.paint.error("another change is still running");
                self.error(&text)
            }
            Report::PlanFinished { succeeded } => [self.rest(), self.result(*succeeded)].concat(),
        }
    }

    fn label(&self, step: StepId) -> &'static str {
        self.steps
            .iter()
            .find(|planned| planned.id == step)
            .map_or("", |planned| planned.label)
    }

    fn step_started(&mut self, step: StepId) -> String {
        self.begun.insert(step, (self.clock)());
        if self.failure.is_none() {
            self.locked.forget();
        }

        if let Some(cut) = &mut self.cut {
            cut.forget();
        }

        let sign = match self.steps.iter().find(|planned| planned.id == step) {
            Some(planned) => self.paint.running(planned.area),
            None => self.paint.sign(Glyph::Running),
        };

        let mut line = format!("{sign} {}", self.label(step));
        if self.steps.len() > 1 {
            let place = self.steps.iter().position(|planned| planned.id == step);
            let place = place.map_or(0, |index| index + 1);
            line.push_str("  ");
            line.push_str(&self.paint.dim(&format!("{place}/{}", self.steps.len())));
        }

        self.line(&line)
    }

    fn output(&mut self, data: &str) -> String {
        self.locked.feed(data);
        if let Some(cut) = &mut self.cut {
            return fed_lines(&mut self.gutter, &cut.feed(data));
        }

        self.gutter.fit(self.width);
        self.gutter.feed(data)
    }

    /// The lines a step's output waits to end, as they stand: a question
    /// waits for an answer, and the next output goes on after it.
    pub fn idle(&mut self) -> String {
        let Some(cut) = &mut self.cut else {
            return String::new();
        };

        let shown = cut.pause();
        shown.iter().map(|piece| self.gutter.feed(piece)).collect()
    }

    /// The lines the running step left, also after the helper ended.
    fn rest(&mut self) -> String {
        match &mut self.cut {
            Some(cut) => fed_lines(&mut self.gutter, &cut.end()),
            None => String::new(),
        }
    }

    fn ended(&mut self, step: StepId, outcome: &Outcome) -> String {
        if let Some(planned) = self.steps.iter_mut().find(|planned| planned.id == step) {
            planned.ended = true;
        }

        let label = self.label(step);
        let (glyph, text) = match outcome {
            Outcome::Skipped => {
                let line = self.aside(label, "skipped");
                return self.line(&line);
            }
            Outcome::Succeeded => {
                self.succeeded += 1;
                (Glyph::Done, label.to_owned())
            }
            Outcome::Failed {
                cause,
                cleanup_failed: _,
            } => {
                self.failure = Some((label, *cause));
                (Glyph::Failed, format!("{label} failed"))
            }
            Outcome::Cancelled => {
                self.stopped = true;
                (Glyph::Cancelled, format!("{label} cancelled"))
            }
        };

        let Some(begun) = self.begun.remove(&step) else {
            let line = if matches!(outcome, Outcome::Cancelled) {
                self.aside(label, "not run")
            } else {
                format!("{} {text}", self.paint.sign(glyph))
            };

            return self.line(&line);
        };

        let took = elapsed((self.clock)().saturating_duration_since(begun));
        let line = self.timed(glyph, &text, &took);
        self.line(&line)
    }

    /// `glyph` and `text`, then `took` at the right edge of the terminal.
    fn timed(&self, glyph: Glyph, text: &str, took: &str) -> String {
        let used = "x ".width() + text.width() + took.width();
        let room = self
            .width
            .map_or(2, |width| width.saturating_sub(used).max(2));

        let sign = self.paint.sign(glyph);
        format!("{sign} {text}{:room$}{}", "", self.paint.dim(took))
    }

    /// `○ label  word` for a step that changed nothing.
    fn aside(&self, label: &str, word: &str) -> String {
        let sign = self.paint.sign(Glyph::NotRun);
        format!("{sign} {label}  {}", self.paint.dim(word))
    }

    fn problem(&mut self, problem: &Problem) -> String {
        let text = match problem {
            Problem::Refused(refusal) => {
                let (said, hint) = refused(*refusal);
                let error = self.paint.error(&format!("not carried out: {said}"));
                with_hint(error, &self.paint.hint(hint))
            }
            Problem::HelperFailed(fault) => {
                let text = failure_text(
                    self.paint,
                    failed(fault.kind()),
                    Some(&fault.detail()),
                    self.words == Words::Shown,
                );

                text.trim_end_matches('\n').to_owned()
            }
        };

        [self.rest(), self.error(&text)].concat()
    }

    pub fn take_errors(&mut self) -> String {
        core::mem::take(&mut self.errors)
    }

    /// A signal came. A run whose steps all end well is done all the same.
    pub const fn stop(&mut self) {
        self.stopped = true;
    }

    /// Holds `text` for under the closing line.
    fn error(&mut self, text: &str) -> String {
        if !text.is_empty() {
            self.said_error = true;
            self.held.push_str(text);
            self.held.push('\n');
        }

        String::new()
    }

    /// The stream ended without the plan's end: the lines the step left and
    /// the errors held so far, so none is lost.
    pub fn end(&mut self) -> String {
        let rest = self.rest();
        let held = core::mem::take(&mut self.held);
        self.errors.push_str(&held);
        [rest, self.gutter.close()].concat()
    }

    /// `text` on a line of its own, set apart from what came before the run.
    fn line(&mut self, text: &str) -> String {
        let apart = self.apart();
        format!("{apart}{}{text}\n", self.gutter.close())
    }

    /// One blank line before the first thing the run prints, so it stands
    /// apart from the question above it.
    const fn apart(&mut self) -> &'static str {
        if self.printed {
            return "";
        }

        self.printed = true;
        "\n"
    }
}

fn gutter(paint: Paint) -> Gutter {
    let prefix = format!("{}  ", paint.sign(Glyph::Gutter));
    Gutter::new(prefix, usize::from(GUTTER_WIDTH), paint.glyph(Glyph::Cut))
}

/// Whole `lines` behind the gutter.
fn fed_lines(gutter: &mut Gutter, lines: &[String]) -> String {
    lines
        .iter()
        .map(|line| gutter.feed(&format!("{line}\n")))
        .collect()
}
