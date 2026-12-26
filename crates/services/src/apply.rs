//! Carries out a plan.
//!
//! Root segments run through the helper, user segments in the app, one
//! after another. Keys typed into the Console, resizes and Cancel reach
//! whichever segment runs. Reports go to the app over a channel that
//! wakes the frame.

mod alone;
mod built;
mod gate;
mod handle;
mod inhibit;
pub mod launcher;
mod plan_id;
mod root;
mod session;
#[cfg(test)]
mod tests;
mod user;

use std::sync::Arc;

use tokio::runtime::Handle;
use tokio::sync::Mutex;
use tokio::sync::mpsc::{UnboundedReceiver, unbounded_channel};
use toolbox_core::features::console::{HelperFailure, StepKind};
use toolbox_plan::protocol::{Answer, Event, TerminalSize};
use toolbox_plan::{Area, Plan, Segment, StepId};
use toolbox_system::pkexec::Refusal;
use tracing::Instrument as _;
use zeroize::Zeroize as _;

use self::alone::{alone, next, was_cut};
pub use self::handle::ApplyHandle;
use self::handle::Reporter;
pub use self::inhibit::Inhibitor;
pub use self::launcher::{HelperLauncher, Launcher};
pub use self::plan_id::PlanId;
use crate::queue::Marked;
use crate::waking::{self, Wake};

const PANICKED: &str = "the apply service panicked";

#[derive(Debug)]
pub enum ApplyCommand {
    /// `id` comes back in the plan's reports, so its sender tells them
    /// from those of another plan.
    Run {
        id: PlanId,
        plan: Plan,
        marked: Marked,
    },
    /// Bytes for the running program, as the terminal encodes keys.
    Input(Vec<u8>),
    Resize(TerminalSize),
    Cancel,
    /// Lets the running step end and skips the rest: the command line's
    /// first Ctrl+C.
    Finish,
}

/// One step of a started plan, as its watchers list it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Listed {
    pub id: StepId,
    pub commands: Vec<String>,
    pub kind: StepKind,
    /// What the step does in a few words, for the command line.
    pub label: &'static str,
    pub area: Area,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Report {
    /// Every step with its command lines, for the step list and so a dry
    /// run's success can be checked against what was really sent.
    PlanStarted {
        plan: PlanId,
        steps: Vec<Listed>,
    },
    /// A step's progress or output, from the helper or the app.
    Step(Event),
    /// A problem outside any step: pkexec refused, the helper died, …
    Problem(Problem),
    PlanFinished {
        succeeded: bool,
    },
    /// Another plan or a command of the command line runs already. The new
    /// one, `plan`, is refused, never queued.
    Busy {
        plan: PlanId,
    },
    /// The command that made [`Self::Busy`] refuse a plan ended.
    OthersEnded,
    /// The program that ran the last plan ended before the plan did. Comes
    /// at most once, before any other report.
    CutOff,
    /// Cancel came while pkexec still asks for the password. pkexec is
    /// left alone, so the cancel takes effect once the dialog is answered.
    CancelWaits,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Problem {
    /// pkexec did not run the helper.
    Refused(Refusal),
    HelperFailed(HelperFault),
}

/// Why the helper or the user steps failed outside a step, with the
/// system's words where it has some.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum HelperFault {
    MissingSecret(StepId),
    Start(String),
    Pkexec(String),
    NoPipes,
    Lost(String),
    Ended(String),
    UserSteps(String),
}

impl HelperFault {
    pub const fn kind(&self) -> HelperFailure {
        match self {
            Self::MissingSecret(_) => HelperFailure::MissingSecret,
            Self::Start(_) => HelperFailure::Start,
            Self::Pkexec(_) => HelperFailure::Pkexec,
            Self::NoPipes => HelperFailure::NoPipes,
            Self::Lost(_) => HelperFailure::Lost,
            Self::Ended(_) => HelperFailure::Ended,
            Self::UserSteps(_) => HelperFailure::UserSteps,
        }
    }

    /// The `$detail` of the texts: the step that needs a password, the
    /// system's words, or nothing.
    pub fn detail(&self) -> String {
        match self {
            Self::MissingSecret(step) => step.to_string(),
            Self::Start(words)
            | Self::Pkexec(words)
            | Self::Lost(words)
            | Self::Ended(words)
            | Self::UserSteps(words) => words.clone(),
            Self::NoPipes => String::new(),
        }
    }
}

struct Run<'a> {
    commands: &'a mut UnboundedReceiver<ApplyCommand>,
    reporter: &'a Reporter,
    /// The Console's size, sent to every segment as it starts, since a
    /// new program would otherwise start at the pty's default size.
    size: &'a mut Option<TerminalSize>,
    /// A cancel or a finish came. The running step may still end well, but
    /// no segment behind it starts.
    stop_asked: bool,
}

impl Run<'_> {
    /// What a command means to the running segment. A second plan while
    /// one runs is refused, never queued. A resize is also kept for the
    /// next segment.
    fn answer_for(&mut self, command: ApplyCommand) -> Option<Answer> {
        match command {
            ApplyCommand::Input(mut bytes) => {
                let data = String::from_utf8_lossy(&bytes).into_owned();
                bytes.zeroize();

                Some(Answer::Input { data })
            }
            ApplyCommand::Resize(size) => {
                *self.size = Some(size);
                Some(Answer::Resize { size })
            }
            ApplyCommand::Cancel => {
                self.stop_asked = true;
                Some(Answer::Cancel)
            }
            ApplyCommand::Finish => {
                self.stop_asked = true;
                Some(Answer::Finish)
            }
            ApplyCommand::Run {
                id,
                plan: _,
                marked: _,
            } => {
                self.reporter.report(Report::Busy { plan: id });
                None
            }
        }
    }

    fn starting_size(&self) -> Option<Answer> {
        self.size.map(|size| Answer::Resize { size })
    }
}

#[must_use = "the handle is the only way to the service"]
pub fn spawn(runtime: &Handle, wake: Wake, launcher: Arc<dyn Launcher>) -> ApplyHandle {
    // toolbox-lint: allow(unbounded-channel) The frame sends keys, sizes and the terminal's replies, none of which may be lost.
    let (commands, command_queue) = unbounded_channel();
    let (reports, report_queue) = waking::channel(wake);
    let reporter = Reporter::new(reports);
    let gate = reporter.gate.clone();

    // The service holds the lock for its whole life, so the watch takes
    // the queue over only once a panic dropped it.
    let command_queue = Arc::new(Mutex::new(command_queue));
    let held = Arc::clone(&command_queue);
    let serving_reporter = reporter.clone();
    let serving = runtime.spawn(async move {
        serve(&mut *held.lock().await, launcher, serving_reporter).await;
    });

    // tokio keeps a task's panic in its handle. Without this watch the
    // window would wait for the end of a plan that never comes, this one
    // and every one sent later.
    drop(runtime.spawn(async move {
        if let Err(error) = serving.await
            && error.is_panic()
        {
            reporter.helper_failed(HelperFault::Lost(PANICKED.to_owned()));

            if reporter.end_running() {
                reporter.report(Report::PlanFinished { succeeded: false });
            }

            fail_every_run(&mut *command_queue.lock().await, &reporter).await;
        }
    }));
    ApplyHandle {
        commands,
        reports: report_queue,
        gate,
    }
}

async fn fail_every_run(commands: &mut UnboundedReceiver<ApplyCommand>, reporter: &Reporter) {
    while let Some(command) = commands.recv().await {
        if let ApplyCommand::Run {
            id,
            plan: _,
            marked: _,
        } = command
        {
            // The pages that wait for a plan learn its end only after its start.
            reporter.report(Report::PlanStarted {
                plan: id,
                steps: Vec::new(),
            });
            reporter.helper_failed(HelperFault::Lost(PANICKED.to_owned()));
            reporter.report(Report::PlanFinished { succeeded: false });
        }
    }
}

async fn serve(
    commands: &mut UnboundedReceiver<ApplyCommand>,
    launcher: Arc<dyn Launcher>,
    reporter: Reporter,
) {
    let mut size = None;
    let mut refused = None;

    if was_cut(launcher.run_lock()).await {
        reporter.report(Report::CutOff);
    }

    while let Some(command) = next(commands, &mut refused, &reporter).await {
        match command {
            ApplyCommand::Run {
                id,
                plan,
                mut marked,
            } => {
                let alone = match alone(&plan, launcher.as_ref()).await {
                    Ok(alone) => alone,
                    Err(runs) => {
                        refused = Some(runs);

                        reporter.report(Report::Busy { plan: id });
                        continue;
                    }
                };

                let mut run = Run {
                    commands: &mut *commands,
                    reporter: &reporter,
                    size: &mut size,
                    stop_asked: false,
                };

                // Only the number of steps: a plan may hold whole config
                // files.
                let span = tracing::info_span!("apply", steps = plan.steps().len());
                let succeeded = run_plan(id, plan, &mut marked, &mut run, &launcher)
                    .instrument(span)
                    .await;

                // The window may end with this report.
                let lock = alone.end().await;
                reporter.report(Report::PlanFinished { succeeded });

                // The next run reads what this one leaves in the queue.
                marked.settled().await;
                drop(lock);
            }
            ApplyCommand::Resize(new) => size = Some(new),
            ApplyCommand::Input(mut bytes) => bytes.zeroize(),
            ApplyCommand::Cancel | ApplyCommand::Finish => {
                tracing::debug!("no plan runs, so cancel and finish do nothing");
            }
        }
    }
}

/// The steps of `plan` as its watchers list them.
pub fn listed(plan: &Plan) -> Vec<Listed> {
    plan.steps()
        .iter()
        .map(|step| Listed {
            id: step.id,
            commands: step.action.commands(),
            kind: StepKind::of(&step.action),
            label: step.action.label(),
            area: step.action.area(),
        })
        .collect()
}

async fn run_plan(
    id: PlanId,
    plan: Plan,
    marked: &mut Marked,
    run: &mut Run<'_>,
    launcher: &Arc<dyn Launcher>,
) -> bool {
    tracing::info!("the plan started");
    run.reporter.report(Report::PlanStarted {
        plan: id,
        steps: listed(&plan),
    });

    marked.written().await;

    // Taken after the start, so a page that waits on the plan is told its
    // end even when the hold panics.
    let _hold = if plan.changes_system() {
        Some(launcher.inhibitor().hold(launcher.mode()).await)
    } else {
        None
    };

    let installed = built::runs(&plan);
    let segments = plan.into_segments();
    let request = root::request(&segments, launcher.mode());
    let mut session = None;
    let mut succeeded = true;

    let mut rest = segments.into_iter().peekable();
    while let Some(segment) = rest.next() {
        succeeded = match segment {
            Segment::Root(steps) => {
                root::run(&steps, &request, &mut session, run, launcher.as_ref()).await
            }
            Segment::User(steps) => user::run(steps, run, launcher).await,
        };

        // A step that ended well after a cancel or a finish is still the
        // last one: the helper gets its cancel at the gate when it closes.
        if run.stop_asked && rest.peek().is_some() {
            succeeded = false;
        }

        if !succeeded {
            tracing::info!("the plan stopped early");
            break;
        }
    }

    if let Some(open) = session {
        succeeded &= open.close(!succeeded, run, launcher.as_ref()).await;
    }

    if succeeded {
        built::remove(installed, launcher).await;

        tracing::info!("the plan finished");
    }

    succeeded
}
