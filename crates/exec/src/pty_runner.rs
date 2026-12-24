mod console;
mod program;
mod query;
mod shielded;
mod spawn;
mod stops;
#[cfg(test)]
mod tests;

use core::time::Duration;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, RecvTimeoutError};
use std::time::Instant;
use std::{io, thread};

pub use query::{QueryError, QueryKind};
pub use stops::Stops;
use toolbox_plan::procedure::{Builtin, Command, Program};
use toolbox_plan::protocol::{Answer, Event, Outcome, TerminalSize as WireSize};
use toolbox_plan::{Caller, ConfigText, SecretInput, StepId};
use toolbox_pty::{Chunk, DEFAULT_SIZE, Exit, Session, TerminalSize};
use zeroize::Zeroize as _;

use self::program::{Cancel, forward_rest, report};
use self::shielded::Shielded;
use crate::apply::{EventSink, Runner};
use crate::builtin::{self, SYSTEM_ROOT};
pub use crate::environment::Environment;
use crate::feed::feed;
use crate::report::captured;
use crate::{aur, check};

const POLL_INTERVAL: Duration = Duration::from_millis(50);

const LAST_OUTPUT: Duration = Duration::from_secs(2);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Guard {
    Cancellable,
    /// Runs to its end even after a cancel ([`Runner::run_always`]).
    Shielded,
}

/// A cancel outranks a finish, so neither undoes it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Ending {
    Running,
    /// [`Answer::Finish`] came: the running program ends on its own.
    Finishing,
    Cancelled,
}

#[derive(Debug)]
pub struct PtyRunner {
    answers: Receiver<Answer>,
    environment: Environment,
    size: TerminalSize,
    ending: Ending,
    guard: Guard,
    /// The cancel found the running program ended already.
    late: bool,
    /// The user's home for edits of their config files, `None` in the helper.
    home: Option<PathBuf>,
    /// Who started the helper, as the kernel names the peer of its stdin.
    caller: Option<Caller>,
    stops: Stops,
}

impl PtyRunner {
    #[must_use = "a runner does nothing until it runs steps"]
    pub fn new(answers: Receiver<Answer>, environment: Environment) -> Self {
        Self {
            answers,
            environment,
            size: DEFAULT_SIZE,
            ending: Ending::Running,
            guard: Guard::Cancellable,
            late: false,
            home: None,
            caller: None,
            stops: Stops::default(),
        }
    }

    /// Lets builtins edit config files below `home`. Only the app, running
    /// as the user, sets one.
    #[must_use = "builder methods return the changed runner"]
    pub fn with_home(mut self, home: PathBuf) -> Self {
        self.home = Some(home);
        self
    }

    /// The account whose built AUR packages the helper may install.
    #[must_use = "builder methods return the changed runner"]
    pub const fn for_caller(mut self, caller: Option<Caller>) -> Self {
        self.caller = caller;
        self
    }

    /// Finishes and cancels as `stops` counts signals. Programs run in a
    /// session of their own, so a signal for the helper never reaches them
    /// and the cleanup of a step still runs.
    #[must_use = "builder methods return the changed runner"]
    pub fn stop_on(mut self, stops: Stops) -> Self {
        self.stops = stops;
        self
    }

    /// What `ready` gives, asked again and again before the first step.
    /// `None` after a cancel or a finish, and then no step starts.
    pub fn wait_for<T>(&mut self, mut ready: impl FnMut() -> Option<T>) -> Option<T> {
        loop {
            if self.finish_requested() {
                return None;
            }

            let found = ready();
            if found.is_some() {
                return found;
            }

            thread::sleep(POLL_INTERVAL);
        }
    }

    fn cancel(&mut self, session: Option<&mut Session>) {
        if let Some(running) = session
            && self.stoppable()
        {
            if matches!(running.try_wait(), Ok(Some(_))) {
                self.late = true;
            } else {
                report(running.cancel(Instant::now()), "cancel");
            }
        }

        self.ending = Ending::Cancelled;
    }

    fn finish(&mut self) {
        if self.ending == Ending::Running {
            self.ending = Ending::Finishing;
        }
    }

    /// A cancel would still stop the running program.
    fn stoppable(&self) -> bool {
        self.ending != Ending::Cancelled && self.guard == Guard::Cancellable
    }

    fn applied_cancel(&self) -> Cancel {
        if self.ending != Ending::Cancelled || self.guard != Guard::Cancellable {
            Cancel::Absent
        } else if self.late {
            Cancel::Late
        } else {
            Cancel::Came
        }
    }

    /// The next answer within `timeout`, `None` when none came. A counted
    /// signal arrives as a finish or a cancel. A closed channel, an app that
    /// is gone, arrives as one finish: no further step starts as root
    /// without a UI, and the running one is not cut off, since a pacman
    /// commit stopped halfway leaves files without their hooks. A resize is
    /// kept for the next program and handed on for the running one.
    fn next_answer(&mut self, timeout: Duration) -> Option<Answer> {
        if self.ending != Ending::Cancelled && self.stops.cancelled() {
            tracing::info!("asked to stop now by a second signal");
            return Some(Answer::Cancel);
        }

        if self.ending == Ending::Running && self.stops.finishing() {
            tracing::info!("asked by a signal to stop after the running step");
            return Some(Answer::Finish);
        }

        let answer = match self.answers.recv_timeout(timeout) {
            Ok(answer) => answer,
            Err(RecvTimeoutError::Disconnected) if self.ending == Ending::Running => {
                tracing::warn!("the app is gone, stopping after the running step");
                Answer::Finish
            }
            Err(RecvTimeoutError::Timeout | RecvTimeoutError::Disconnected) => return None,
        };

        if let Answer::Resize { size } = answer {
            self.size = wire_size(size);
        }

        Some(answer)
    }

    /// Applies waiting answers.
    fn take_answers(&mut self, mut session: Option<&mut Session>) {
        while let Some(answer) = self.next_answer(Duration::ZERO) {
            match (answer, session.as_deref_mut()) {
                (Answer::Cancel, running) => {
                    let stops = running.is_some() && self.stoppable();

                    self.cancel(running);

                    if !stops {
                        return;
                    }
                }
                (Answer::Input { data }, Some(running)) => {
                    report(running.input(data), "answer");
                }
                (Answer::Resize { size: _ }, running) => {
                    if let Some(running) = running {
                        report(running.resize(self.size), "resize");
                    }
                }
                (Answer::Finish, _) => self.finish(),
                (Answer::Proceed { step: _ }, _) => {
                    tracing::warn!("ignoring a proceed that no gate waits for");
                }
                (Answer::Input { mut data }, None) => data.zeroize(),
            }
        }
    }

    fn pump(
        &mut self,
        step: StepId,
        session: &mut Session,
        sink: &mut dyn EventSink,
    ) -> io::Result<Exit> {
        let mut open = true;

        loop {
            if open {
                match session.output().recv_timeout(POLL_INTERVAL) {
                    Ok(Chunk::Text(data)) => sink.send(Event::Output { step, data }),
                    Ok(Chunk::Closed) | Err(RecvTimeoutError::Disconnected) => open = false,
                    Err(RecvTimeoutError::Timeout) => {}
                }
            } else {
                // A closed channel answers at once. A program that closed
                // its output and runs on would spin this loop.
                thread::sleep(POLL_INTERVAL);
            }

            self.take_answers(Some(session));

            if session.is_cancelled() {
                session.poll_cancel(Instant::now())?;
            }

            if let Some(exit) = session.try_wait()? {
                forward_rest(step, session, sink);
                return Ok(exit);
            }
        }
    }

    fn cancelled_before(&mut self) -> bool {
        self.take_answers(None);
        self.ending == Ending::Cancelled
    }
}

impl Runner for PtyRunner {
    fn run(&mut self, step: StepId, command: &Command, sink: &mut dyn EventSink) -> Outcome {
        if self.cancelled_before() {
            return Outcome::Cancelled;
        }

        self.execute(step, command, sink)
    }

    fn run_always(&mut self, step: StepId, command: &Command, sink: &mut dyn EventSink) -> Outcome {
        self.take_answers(None);
        Shielded::new(self).execute(step, command, sink)
    }

    /// See [`query::run`]. The stop flag ends it, an [`Answer::Cancel`]
    /// is only read once it returned.
    fn query(&mut self, command: &Command, kind: QueryKind) -> Result<Vec<String>, QueryError> {
        let cancel = self.stops.cancel_flag();

        let program = crate::located::program(command.program(), self.environment);
        query::run(program, command, kind, self.environment, &cancel)
    }

    fn builtin(&mut self, step: StepId, builtin: &Builtin, sink: &mut dyn EventSink) -> Outcome {
        if let Builtin::ReviewAur { bases } = builtin {
            let paru = crate::located::program(Program::Paru, Environment::Inherited);
            let git = crate::located::program(Program::Git, Environment::Clean);
            return aur::review::run(self, (paru.as_path(), git.as_path()), step, bases, sink);
        }

        let Builtin::BuildAur { base, run } = builtin else {
            return builtin::execute(
                Path::new(SYSTEM_ROOT),
                self.home.as_deref(),
                step,
                builtin,
                sink,
            );
        };

        let makepkg = crate::located::program(Program::Makepkg, self.environment);
        let git = crate::located::program(Program::Git, Environment::Clean);
        self.build_aur(step, (makepkg.as_path(), git.as_path()), (base, run), sink)
    }

    fn feed(
        &mut self,
        step: StepId,
        command: &Command,
        input: &SecretInput,
        sink: &mut dyn EventSink,
    ) -> Outcome {
        if self.cancelled_before() {
            return Outcome::Cancelled;
        }

        feed(step, command, self.environment, input, sink)
    }

    /// See [`check::check`]. The stop flag ends it as it ends a query.
    fn check(
        &mut self,
        step: StepId,
        command: &Command,
        text: &ConfigText,
        sink: &mut dyn EventSink,
    ) -> Outcome {
        if self.cancelled_before() {
            return Outcome::Cancelled;
        }

        let cancel = self.stops.cancel_flag();
        let checked = check::check(command, self.environment, text, &cancel);

        captured(
            step,
            (command, check::CHECK_DEADLINE),
            checked,
            str::to_owned,
            sink,
        )
    }

    fn caller(&self) -> Option<Caller> {
        self.caller
    }

    /// Keystrokes and secrets are dropped here: no program is running that
    /// could take them.
    fn wait_to_proceed(&mut self, step: StepId, sink: &mut dyn EventSink) -> bool {
        // Answers that came before the gate are stale, so none is kept for it.
        self.take_answers(None);
        sink.send(Event::Waiting { step });

        loop {
            if self.ending != Ending::Running {
                return false;
            }

            match self.next_answer(POLL_INTERVAL) {
                Some(Answer::Proceed { step: answered }) if answered == step => return true,
                Some(Answer::Proceed { step: _ }) => {
                    tracing::warn!("ignoring a proceed that does not match the gate");
                }
                Some(Answer::Cancel) => self.cancel(None),
                Some(Answer::Finish) => self.finish(),
                Some(Answer::Input { mut data }) => data.zeroize(),
                Some(Answer::Resize { size: _ }) | None => {}
            }
        }
    }

    fn finish_requested(&mut self) -> bool {
        self.take_answers(None);
        self.ending != Ending::Running
    }
}

/// The size a program's terminal gets for one the app sent.
const fn wire_size(size: WireSize) -> TerminalSize {
    TerminalSize {
        columns: size.columns,
        rows: size.rows,
    }
}
