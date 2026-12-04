mod mirror;
#[cfg(test)]
mod tests;

use mirror::MirrorWatch;
use toolbox_core::features::console::ending::Ending;
use toolbox_core::features::console::{REVIEW_HISTORY_LINES, StepKind};
use toolbox_plan::protocol::{self, Failure, Mode};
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

/// Why a plan was not run. The run's own failures are a [`Problem`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ConsoleRefusal {
    /// Another plan runs.
    Busy,
}

#[derive(Debug)]
pub struct Console {
    terminal: Terminal,
    steps: Vec<StepRow>,
    status: Status,
    problem: Option<Problem>,
    rejected: Option<String>,
    refusal: Option<ConsoleRefusal>,
    cancel_waits: bool,
    review: Review,
    output: bool,
    share: Upload,
    mirror: MirrorWatch,
    /// The id of the last plan sent, so the next one gets a new one.
    sent: PlanId,
    /// What a shared output must not name.
    known: Known,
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
            cancel_waits: false,
            review: Review::Whole,
            sent: PlanId::default(),
            output: false,
            share: Upload::default(),
            mirror: MirrorWatch::default(),
            known: Known::default(),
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
                        command: listed.commands.join(" "),
                        state: StepState::Waiting,
                        kind: listed.kind,
                    })
                    .collect();
                self.wipe_output();
                self.status = Status::Running;
                self.problem = None;
                self.rejected = None;
                self.refusal = None;
                self.cancel_waits = false;
                self.mirror.started(plan);
            }
            Report::Step(event) => {
                self.cancel_waits = false;
                self.take_event(event);
            }
            Report::Problem(problem) => {
                self.cancel_waits = false;
                self.problem = Some(problem);
            }
            Report::PlanFinished { plan: _, succeeded } => {
                self.refusal = None;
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
            }
            Report::CancelWaits => self.cancel_waits = true,
        }
    }

    /// Returns the size to tell the program when it changed, so the program and
    /// the drawn grid always agree.
    pub fn resize(&mut self, fitting: TerminalSize) -> Option<protocol::TerminalSize> {
        let size = toolbox_pty::clamped(fitting);

        if size == self.terminal.size() {
            return None;
        }

        self.terminal.resize(size);
        Some((size.columns, size.rows).into())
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
            | protocol::Event::Waiting { step: _ }
            | protocol::Event::Done => return,
        };

        if let Some(row) = self.steps.iter_mut().find(|row| row.id == step) {
            row.state = state;
            if state == StepState::Running && row.kind == StepKind::Review {
                self.terminal.keep_history(REVIEW_HISTORY_LINES);
            }
        }
    }

    /// `plan` goes to the apply service under the returned id, so its
    /// install steps are known once it starts.
    pub fn plan_sent(&mut self, plan: &Plan) -> PlanId {
        self.sent = self.sent.next();
        self.mirror.sent(self.sent, plan);
        self.sent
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

    pub fn ending(&self, mode: Mode) -> Ending {
        let count = |wanted: StepState| self.steps.iter().filter(|row| row.state == wanted).count();
        Ending::of(mode, count(StepState::Succeeded), count(StepState::Skipped))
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

    /// Returns whether it did: not while a plan runs, whose programs still write to it.
    /// The last upload's link stays until it is hidden.
    pub fn clear_output(&mut self) -> bool {
        if self.status == Status::Running {
            return false;
        }

        self.wipe_output();
        self.steps.clear();
        self.status = Status::Idle;
        self.problem = None;
        self.rejected = None;
        self.refusal = None;
        self.cancel_waits = false;
        self.mirror.clear();
        true
    }

    fn wipe_output(&mut self) {
        self.terminal = Terminal::new(self.terminal.size());
        self.output = false;
        self.review = Review::Whole;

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

    pub const fn refusal(&self) -> Option<ConsoleRefusal> {
        self.refusal
    }

    pub const fn cancel_waits(&self) -> bool {
        self.cancel_waits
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
