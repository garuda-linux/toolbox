//! The AUR steps that need this runner's own state: the build as the user,
//! and the Console of a review. A child of the runner, so it reads its
//! answers, home and stop flag directly.

use core::sync::atomic::{AtomicBool, Ordering};
use std::path::Path;
use std::process::Command;
use std::sync::Arc;
use std::time::SystemTime;
use std::{io, thread};

use toolbox_plan::protocol::{Answer, Outcome};
use toolbox_plan::{BuildRun, PackageName, StepId};
use zeroize::{Zeroize as _, Zeroizing};

use super::{Ending, POLL_INTERVAL, PtyRunner};
use crate::apply::EventSink;
use crate::aur::build::BuildTools;
use crate::aur::review::Console;
use crate::capture::{CaptureError, Captured, Policy, capture};
use crate::report::failure;
use crate::{Environment, aur};

/// Input this long without a line break is no yes, so the wait ends with it.
const LINE_LIMIT: usize = 8;

impl PtyRunner {
    /// `makepkg` of an AUR build as the user. Only the app has a home to
    /// build in, so the helper fails here before anything starts.
    pub(super) fn build_aur(
        &mut self,
        step: StepId,
        BuildTools { makepkg, git }: BuildTools<'_>,
        base: &PackageName,
        run: &BuildRun,
        sink: &mut dyn EventSink,
    ) -> Outcome {
        if self.cancelled_before() {
            return Outcome::Cancelled;
        }
        let Some(home) = self.home.as_deref() else {
            return failure(
                step,
                sink,
                "an AUR build runs as the user, and this process has no home",
            );
        };

        let cancel = self.stops.cancel_flag();
        match aur::build::prepare(
            home,
            BuildTools { makepkg, git },
            base,
            run,
            SystemTime::now(),
            &cancel,
        ) {
            Ok(pty) => self.spawn_pty(step, &"makepkg", &pty, sink),
            Err(error) => failure(step, sink, error),
        }
    }
}

impl Console for PtyRunner {
    fn home(&self) -> Option<&Path> {
        self.home.as_deref()
    }

    fn stop(&self) -> Arc<AtomicBool> {
        self.stops.cancel_flag()
    }

    /// The capture runs on a thread of its own, so the answers are read
    /// while paru runs. paru runs in the user's environment, since it finds
    /// its config and cache through `HOME` and `XDG_*`.
    fn watched(
        &mut self,
        mut command: Command,
        policy: Policy<'static>,
    ) -> Result<Captured, CaptureError> {
        if self.cancelled_before() {
            return Err(CaptureError::Cancelled);
        }

        let stop = Arc::new(AtomicBool::new(false));
        let worker_stop = Arc::clone(&stop);
        let worker = thread::Builder::new()
            .name("review-capture".to_owned())
            .spawn(move || {
                capture(
                    &mut command,
                    Environment::Inherited,
                    &[],
                    &policy,
                    &worker_stop,
                )
            })
            .map_err(CaptureError::Failed)?;

        while !worker.is_finished() {
            match self.next_answer(POLL_INTERVAL) {
                Some(Answer::Cancel | Answer::Finish) => {
                    stop.store(true, Ordering::Relaxed);
                    self.cancel(None);
                }
                Some(Answer::Input { mut data }) => data.zeroize(),
                Some(Answer::Resize { size: _ } | Answer::Proceed { step: _ }) | None => {}
            }
        }

        worker.join().unwrap_or_else(|_| {
            Err(CaptureError::Failed(io::Error::other(
                "the capture of paru panicked",
            )))
        })
    }

    fn drain(&mut self) {
        self.take_answers(None);
    }

    /// Input is read here, since no program runs to take it. The line ends at
    /// the first line break, so a yes must be `y` and Enter, nothing else.
    fn line(&mut self) -> Option<Zeroizing<String>> {
        // Room for the longest char past the limit, so the buffer never grows
        // and leaves no unwiped copy behind.
        let mut typed = Zeroizing::new(String::with_capacity(LINE_LIMIT + 4));

        loop {
            if self.ending != Ending::Running {
                return None;
            }

            match self.next_answer(POLL_INTERVAL) {
                Some(Answer::Input { data }) => {
                    let data = Zeroizing::new(data);

                    for character in data.chars() {
                        if matches!(character, '\r' | '\n') {
                            return Some(typed);
                        }

                        typed.push(character);

                        if typed.len() > LINE_LIMIT {
                            return Some(typed);
                        }
                    }
                }
                Some(Answer::Cancel) => {
                    self.cancel(None);
                    return None;
                }
                Some(Answer::Finish) => self.finish(),
                Some(Answer::Proceed { step: _ }) => {
                    tracing::warn!("ignoring a proceed that no gate waits for");
                }
                Some(Answer::Resize { size: _ }) | None => {}
            }
        }
    }
}
