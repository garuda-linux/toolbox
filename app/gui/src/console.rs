mod mirror;
mod refusal;
mod runs;
mod size;
mod stop;
#[cfg(test)]
mod tests;

use mirror::MirrorWatch;
pub use refusal::ConsoleRefusal;
use runs::Runs;
use stop::Stop;
use toolbox_core::features::console::run::RunName;
use toolbox_core::features::console::{REVIEW_HISTORY_LINES, StepKind};
use toolbox_plan::protocol::{self, Failure};
use toolbox_plan::{PackageName, Plan, StepId, TargetList};
use toolbox_services::share::Upload;
use toolbox_state::diagnostics::{Known, Redacted, redact};
use toolbox_terminal::{Terminal, TerminalSize};

use crate::apply::{PlanId, Problem, Report};

/// The size before the Console first lays out its terminal.
const START_SIZE: TerminalSize = TerminalSize {
    columns: 100,
    rows: 30,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Status {
    Idle,
    Running,
    Succeeded,
    Failed,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StepState {
    Waiting,
    Running,
    Succeeded,
    Skipped,
    Cancelled,
    /// The run ended before the step started.
    NotRun,
    Failed(Failure),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StepRow {
    pub id: StepId,
    pub command: String,
    pub state: StepState,
    pub kind: StepKind,
}

/// Whether the terminal still holds all a review printed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Review {
    Whole,
    /// It printed more than the terminal keeps.
    Cut,
}

#[derive(Debug)]
pub struct Console {
    terminal: Terminal,
    steps: Vec<StepRow>,
    status: Status,
    problem: Option<Problem>,
    rejected: Option<String>,
    refusal: Option<ConsoleRefusal>,
    stop: Stop,
    /// The helper waits for another run, such as one whose window was killed.
    others_run: bool,
    review: Review,
    output: bool,
    share: Upload,
    mirror: MirrorWatch,
    runs: Runs,
    /// What a shared output must not name.
    known: Known,
    /// The end of the plan, held until the read of the system after it
    /// lands, so the run ends in the frame the queue learns what it did.
    settling: Option<Report>,
}

impl Console {
    pub fn new() -> Self {
        Self {
            terminal: Terminal::new(START_SIZE),
            steps: Vec::new(),
            status: Status::Idle,
            problem: None,
            rejected: None,
            refusal: None,
            stop: Stop::No,
            others_run: false,
            review: Review::Whole,
            runs: Runs::default(),
            output: false,
            share: Upload::default(),
            mirror: MirrorWatch::default(),
            known: Known::default(),
            settling: None,
        }
    }

    pub fn knowing(known: Known) -> Self {
        Self {
            known,
            ..Self::new()
        }
    }

    pub fn take(&mut self, report: Report) {
        match report {
            Report::PlanStarted { plan, steps } => {
                self.steps = steps
                    .into_iter()
                    .map(|listed| StepRow {
                        id: listed.id,
                        command: listed.commands.join(" · "),
                        state: StepState::Waiting,
                        kind: listed.kind,
                    })
                    .collect();
                self.wipe();
                self.status = Status::Running;
                self.mirror.started(plan);
                self.runs.started(plan);
            }
            Report::Step(event) => {
                if self.stop == Stop::AfterDialog {
                    self.stop = Stop::Asked;
                }

                self.others_run = matches!(event, protocol::Event::OthersRun);
                self.take_event(event);
            }
            Report::Problem(problem) => {
                let stopped = core::mem::replace(&mut self.stop, Stop::No) == Stop::AfterDialog;
                self.take_problem(problem, stopped);
            }
            Report::PlanFinished { succeeded } => {
                for row in &mut self.steps {
                    if row.state == StepState::Waiting {
                        row.state = StepState::NotRun;
                    }
                }

                self.refusal = None;
                self.stop = Stop::No;
                self.status = if succeeded {
                    Status::Succeeded
                } else {
                    Status::Failed
                };
            }
            // A notice beside the run: the running plan keeps its status.
            Report::Busy { plan } => {
                self.refusal = Some(ConsoleRefusal::Busy);
                self.mirror.refused(plan);
                self.runs.refused(plan);
            }
            Report::OthersEnded => self.refusal = None,
            Report::CutOff => self.refusal = Some(ConsoleRefusal::CutOff),
            Report::CancelWaits => self.stop = Stop::AfterDialog,
        }
    }

    fn take_event(&mut self, event: protocol::Event) {
        let (step, state) = match event {
            protocol::Event::Started { step } => (step, StepState::Running),
            protocol::Event::Finished { step, outcome } => {
                let failed = matches!(
                    outcome,
                    protocol::Outcome::Failed {
                        cause: _,
                        cleanup_failed: _
                    }
                );

                self.mirror.finished(step, !failed);
                self.terminal.leave_alternate_screen();
                (step, finished(&outcome))
            }
            protocol::Event::Output { step, data } => {
                self.output |= !data.is_empty();
                self.mirror.output(step, &data);
                self.terminal.feed_str(&data);
                if self.review_waits() && self.terminal.history_is_full() {
                    self.review = Review::Cut;
                }

                return;
            }
            protocol::Event::Rejected { reason } => {
                self.rejected = Some(reason);
                return;
            }
            protocol::Event::Accepted
            | protocol::Event::OthersRun
            | protocol::Event::Waiting { step: _ }
            | protocol::Event::Done => return,
        };

        if let Some(row) = self.steps.iter_mut().find(|row| row.id == step) {
            row.state = if row.state == StepState::Waiting && state == StepState::Cancelled {
                self.runs.stopped_early = true;
                StepState::NotRun
            } else {
                state
            };
            if state == StepState::Running && row.kind == StepKind::Review {
                self.terminal.keep_history(REVIEW_HISTORY_LINES);
            }
        }
    }

    /// `plan` goes to the apply service under the returned id, so its
    /// install steps are known once it starts.
    pub fn plan_sent(&mut self, plan: &Plan, name: RunName) -> PlanId {
        let id = self.runs.sent(name, plan);
        self.mirror.sent(id, plan);
        id
    }

    /// A plan of a page that was not sent. The Console tells it as it
    /// tells the service's refusal.
    pub const fn set_refusal(&mut self, refusal: Option<ConsoleRefusal>) {
        self.refusal = refusal;
    }

    /// The packages of a failed install whose mirror lacked a file, for
    /// the offer to update the system first and try again.
    pub const fn mirror_retry(&self) -> Option<&TargetList<PackageName>> {
        self.mirror.offer()
    }

    pub const fn terminal_mut(&mut self) -> &mut Terminal {
        &mut self.terminal
    }

    pub fn steps(&self) -> &[StepRow] {
        &self.steps
    }

    pub const fn status(&self) -> Status {
        self.status
    }

    pub const fn problem(&self) -> Option<&Problem> {
        self.problem.as_ref()
    }

    /// The helper's reason for refusing the plan, as it wrote it.
    pub fn rejected(&self) -> Option<&str> {
        self.rejected.as_deref()
    }

    pub const fn has_output(&self) -> bool {
        self.output
    }

    /// The terminal's text as it is copied and shared: without the
    /// characters that hide or reorder text. The zero-width joiner stays,
    /// as emoji are built with it.
    pub fn output_text(&self) -> String {
        self.terminal
            .to_plain_text()
            .chars()
            .filter(|character| {
                matches!(character, '\n' | '\t' | '\u{200d}')
                    || !toolbox_text::is_hidden(*character)
            })
            .collect()
    }

    /// The output as it may leave the machine.
    pub fn shareable_output(&self) -> Redacted {
        redact(&self.output_text(), &self.known)
    }

    /// Not while a plan runs, whose programs still write to it. The last
    /// upload's link stays until it is hidden.
    pub fn clear_output(&mut self) {
        if self.status == Status::Running {
            return;
        }

        self.wipe();
        self.steps.clear();
        self.status = Status::Idle;
        self.mirror.clear();
    }

    /// Drops the output and the notices of the last run.
    fn wipe(&mut self) {
        self.terminal = Terminal::new(self.terminal.size());
        self.output = false;
        self.review = Review::Whole;
        self.problem = None;
        self.rejected = None;
        self.refusal = None;
        self.stop = Stop::No;
        self.others_run = false;

        // A running upload keeps its row, so its link still has a place
        // to arrive.
        if !self.share.running() {
            self.share.clear();
        }
    }

    pub const fn share(&self) -> &Upload {
        &self.share
    }

    pub const fn share_mut(&mut self) -> &mut Upload {
        &mut self.share
    }

    /// A running step is the review of a build, which waits for `y` and Enter.
    pub fn review_waits(&self) -> bool {
        self.running()
            && self
                .steps
                .iter()
                .any(|step| step.state == StepState::Running && step.kind == StepKind::Review)
    }

    /// A review printed more than the terminal keeps, so its start may be
    /// gone. It stays until the output is wiped.
    pub fn review_cut(&self) -> bool {
        self.review == Review::Cut
    }

    /// Buttons that would start a plan wait while this holds.
    pub fn running(&self) -> bool {
        self.status == Status::Running
    }

    /// Holds `end`, the plan's finished report, until [`Console::settled`].
    pub fn settle(&mut self, end: Report) {
        self.settling = Some(end);
    }

    /// The plan ended and waits for the read after it, so it has nothing
    /// left to stop.
    pub const fn settling(&self) -> bool {
        self.settling.is_some()
    }

    pub const fn settled(&mut self) -> Option<Report> {
        self.settling.take()
    }

    pub const fn refusal(&self) -> Option<ConsoleRefusal> {
        self.refusal
    }

    pub const fn others_run(&self) -> bool {
        self.others_run && matches!(self.status, Status::Running)
    }
}

impl Default for Console {
    fn default() -> Self {
        Self::new()
    }
}

const fn finished(outcome: &protocol::Outcome) -> StepState {
    match outcome {
        protocol::Outcome::Succeeded => StepState::Succeeded,
        protocol::Outcome::Skipped => StepState::Skipped,
        protocol::Outcome::Cancelled => StepState::Cancelled,
        protocol::Outcome::Failed {
            cause,
            cleanup_failed: _,
        } => StepState::Failed(*cause),
    }
}
