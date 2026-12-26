//! One helper process with its request, its answers on stdin and its events
//! on stdout. The process is reaped in [`Session::close`].

mod process;
mod request;
#[cfg(test)]
mod tests;
mod verdict;

use tokio::io::{AsyncBufReadExt as _, BufReader, Lines};
use tokio::net::UnixStream;
use tokio::process::{Child, ChildStdout};
use tokio::task::JoinHandle;
use toolbox_plan::protocol::{Answer, Event, Mode, Outcome, Request, decode};
use toolbox_plan::{RootAction, Step, StepId};
use tracing::Span;
use zeroize::Zeroizing;

use self::process::{forward_stderr, spawn};
use self::request::{Outgoing, lines_of, write};
use self::verdict::{Complaints, finish};
use super::handle::Reporter;
use super::{ApplyCommand, HelperFault, Launcher, Report, Run};

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Heard {
    Nothing,
    Some,
    /// `Event::Done` came: the helper ended the plan itself.
    Done,
}

pub(super) struct Session {
    child: Child,
    stdin: UnixStream,
    lines: Lines<BufReader<ChildStdout>>,
    words: Option<JoinHandle<String>>,
    steps: Vec<Step<RootAction>>,
    heard: Heard,
    steps_ok: bool,
    span: Option<Span>,
    /// The helper said `Done` or its output ended.
    ended: bool,
    /// A cancel or finish went to the helper, so no gate is passed after it.
    stopping: bool,
}

impl Session {
    /// Starts the helper with `request` and sends its secrets. `None` when
    /// it did not start, after the report.
    pub async fn start(
        request: &Request,
        run: &mut Run<'_>,
        launcher: &dyn Launcher,
    ) -> Option<Self> {
        // Checked before the helper starts: it would wait for a line that
        // never comes.
        if let Some(step) = missing_secret(request) {
            run.reporter.helper_failed(HelperFault::MissingSecret(step));
            return None;
        }

        let (mut child, stdin) = match spawn(launcher) {
            Ok(started) => started,
            Err(error) => {
                run.reporter
                    .helper_failed(HelperFault::Start(error.to_string()));
                return None;
            }
        };

        let Some(stdout) = child.stdout.take() else {
            run.reporter.helper_failed(HelperFault::NoPipes);
            return None;
        };

        let words = forward_stderr(&mut child);

        let mut session = Self {
            child,
            stdin,
            lines: BufReader::new(stdout).lines(),
            words,
            steps: request.steps.clone(),
            heard: Heard::Nothing,
            steps_ok: true,
            span: None,
            ended: false,
            stopping: false,
        };

        session.send_request(request, run, launcher).await;
        Some(session)
    }

    /// Sends `request` and heeds the commands that come meanwhile.
    async fn send_request(
        &mut self,
        request: &Request,
        run: &mut Run<'_>,
        launcher: &dyn Launcher,
    ) {
        let Some(mut outgoing) = Outgoing::new(request) else {
            return;
        };

        if let Some(size) = run.starting_size() {
            outgoing.push(&lines_of(size));
        }

        loop {
            tokio::select! {
                // A stop that is there already goes with the request.
                biased;
                Some(command) = run.commands.recv() => {
                    let answers = self.obey(command, run, launcher);
                    outgoing.push(&answers);
                }
                goes_on = outgoing.write(&mut self.stdin) => {
                    if !goes_on {
                        return;
                    }
                }
            }
        }
    }

    /// Reads the events of a root segment until its last step finished.
    /// `false` when a step failed or the helper ended first.
    pub(super) async fn segment(
        &mut self,
        last: StepId,
        run: &mut Run<'_>,
        launcher: &dyn Launcher,
    ) -> bool {
        loop {
            // Without `Done` the helper is gone, and the close reports that.
            if self.ended {
                return self.steps_ok && self.heard == Heard::Done;
            }

            let event = self.turn(run, launcher).await;
            if let Some(Event::Finished { step, outcome: _ }) = event
                && step == last
            {
                return self.steps_ok;
            }
        }
    }

    /// Answers the gate before `gate` with `Proceed`, once the helper says
    /// it waits there. `false` when the helper ends first, or a cancel or
    /// finish came, which the helper answers at the gate itself.
    pub(super) async fn proceed(
        &mut self,
        gate: StepId,
        run: &mut Run<'_>,
        launcher: &dyn Launcher,
    ) -> bool {
        loop {
            if self.ended {
                return false;
            }

            let event = self.turn(run, launcher).await;
            if let Some(Event::Waiting { step }) = event
                && step == gate
            {
                if self.stopping {
                    return false;
                }

                write(&mut self.stdin, &lines_of(Answer::Proceed { step: gate })).await;
                return true;
            }
        }
    }

    /// Ends the helper and waits for the process. With `early`, the helper
    /// gets a cancel first, unless it already ended. `true` when the helper
    /// said `Done`, every step ended well and it exited with 0.
    pub(super) async fn close(
        mut self,
        early: bool,
        run: &mut Run<'_>,
        launcher: &dyn Launcher,
    ) -> bool {
        // A cancel or finish sent before ends the helper on its own.
        if early && !self.ended && !self.stopping {
            self.stopping = true;

            write(&mut self.stdin, &lines_of(Answer::Cancel)).await;
        }

        while !self.ended {
            self.turn(run, launcher).await;
        }

        let Self {
            mut child,
            stdin,
            lines: _,
            words,
            steps: _,
            heard,
            steps_ok,
            span: _,
            ended: _,
            stopping: _,
        } = self;

        // The helper cancels when its stdin closes, so it stays open until
        // stdout ended.
        drop(stdin);
        let complaints = Complaints { launcher, words };
        finish(&mut child, steps_ok, heard, complaints, run.reporter).await
    }

    /// Handles the helper's next line or the next command. `None` when that
    /// was no event.
    async fn turn(&mut self, run: &mut Run<'_>, launcher: &dyn Launcher) -> Option<Event> {
        tokio::select! {
            line = self.lines.next_line() => {
                let Some(line) = readable(line) else {
                    self.ended = true;
                    return None;
                };

                self.heed(&line, run.reporter).await
            }
            Some(command) = run.commands.recv() => {
                let answers = self.obey(command, run, launcher);
                write(&mut self.stdin, &answers).await;
                None
            }
        }
    }

    /// What `command` means for this session, as the lines the helper gets.
    fn obey(
        &mut self,
        command: ApplyCommand,
        run: &mut Run<'_>,
        launcher: &dyn Launcher,
    ) -> Zeroizing<Vec<u8>> {
        let asking = waits_for_dialog(self.heard, launcher);
        let (cancels, finishes) = (
            matches!(command, ApplyCommand::Cancel),
            matches!(command, ApplyCommand::Finish),
        );

        self.stopping |= cancels || finishes;

        if asking && cancels {
            run.reporter.report(Report::CancelWaits);
        }

        // pkexec runs as the user until the password is right. After that the
        // helper finds the finish, so it starts no step.
        if asking
            && finishes
            && let Err(error) = self.child.start_kill()
        {
            tracing::debug!("the password question stays: {error}");
        }

        run.answer_for(command).map(lines_of).unwrap_or_default()
    }

    async fn heed(&mut self, line: &str, reporter: &Reporter) -> Option<Event> {
        let event = match decode::<Event>(line) {
            Ok(event) => event,
            Err(error) => {
                tracing::warn!("unreadable line from the helper: {error}");
                self.heard = self.heard.max(Heard::Some);
                return None;
            }
        };

        // The Console shows no gate, the session alone waits for it.
        if !matches!(event, Event::Waiting { step: _ }) {
            reporter.step(event.clone()).await;
        }

        self.span = step_span(self.span.take(), &event, &self.steps);
        self.steps_ok &= !step_failed(&event);
        if matches!(event, Event::Done) {
            self.heard = Heard::Done;
            self.ended = true;
        } else {
            self.heard = self.heard.max(Heard::Some);
        }

        Some(event)
    }
}

/// The span of the step the helper runs now. Its steps run in another
/// process, so the span opens and closes on its events, which times each
/// step in the app's log.
fn step_span(open: Option<Span>, event: &Event, steps: &[Step<RootAction>]) -> Option<Span> {
    match event {
        Event::Started { step } => steps
            .iter()
            .find(|candidate| candidate.id == *step)
            .map(toolbox_exec::step_span),
        Event::Finished {
            step: _,
            outcome: _,
        }
        | Event::Done => None,
        Event::Accepted
        | Event::OthersRun
        | Event::Rejected { reason: _ }
        | Event::Output { step: _, data: _ }
        | Event::Waiting { step: _ } => open,
    }
}

/// Whether `event` ends a step badly: a refused plan, or a step that
/// neither succeeded nor was skipped.
const fn step_failed(event: &Event) -> bool {
    match event {
        Event::Finished { step: _, outcome } => {
            !matches!(outcome, Outcome::Succeeded | Outcome::Skipped)
        }
        Event::Rejected { reason: _ } => true,
        Event::Accepted
        | Event::OthersRun
        | Event::Waiting { step: _ }
        | Event::Started { step: _ }
        | Event::Output { step: _, data: _ }
        | Event::Done => false,
    }
}

/// The next line of the helper's output, `None` at its end or when it
/// cannot be read. While too much output is unread it waits, and so does
/// the read of the helper's pipe.
fn readable(line: std::io::Result<Option<String>>) -> Option<String> {
    line.inspect_err(|error| tracing::warn!("helper output cannot be read: {error}"))
        .ok()
        .flatten()
}

/// Whether pkexec may still show its dialog: it runs and the helper
/// behind it has not spoken yet.
fn waits_for_dialog(heard: Heard, launcher: &dyn Launcher) -> bool {
    heard == Heard::Nothing && launcher.mode() == Mode::Run
}

fn missing_secret(request: &Request) -> Option<StepId> {
    let needed = request.secret_steps();

    request
        .steps
        .iter()
        .find(|step| needed.contains(&step.id) && step.action.secret().is_none())
        .map(|step| step.id)
}
