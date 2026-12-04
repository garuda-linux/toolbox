//! A Console without a terminal or a thread: paru runs captured here, and
//! the answers are read only when the review asks for a line. The review's
//! own rules need nothing more, the [`crate::PtyRunner`] keeps its tests for
//! a cancel while paru runs.

use core::sync::atomic::{AtomicBool, Ordering};
use core::time::Duration;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Arc;
use std::sync::mpsc::{Receiver, RecvTimeoutError};

use toolbox_plan::protocol::Answer;
use zeroize::Zeroizing;

use crate::Environment;
use crate::aur::review::Console;
use crate::capture::{CaptureError, Captured, Policy, capture};

/// How often a wait for a line looks at the stop flag.
const POLL: Duration = Duration::from_millis(10);

pub struct Scripted {
    pub home: PathBuf,
    pub stop: Arc<AtomicBool>,
    pub answers: Receiver<Answer>,
}

impl Console for Scripted {
    fn home(&self) -> Option<&Path> {
        Some(&self.home)
    }

    fn stop(&self) -> Arc<AtomicBool> {
        Arc::clone(&self.stop)
    }

    fn watched(
        &mut self,
        mut command: Command,
        policy: Policy<'static>,
    ) -> Result<Captured, CaptureError> {
        capture(
            &mut command,
            Environment::Inherited,
            &[],
            &policy,
            &self.stop,
        )
    }

    fn drain(&mut self) {
        while self.answers.try_recv().is_ok() {}
    }

    fn line(&mut self) -> Option<Zeroizing<String>> {
        let mut typed = String::new();

        loop {
            if self.stop.load(Ordering::Relaxed) {
                return None;
            }

            match self.answers.recv_timeout(POLL) {
                Ok(Answer::Input { data }) => {
                    typed.push_str(&data);

                    if let Some(end) = typed.find(['\r', '\n']) {
                        typed.truncate(end);
                        return Some(Zeroizing::new(typed));
                    }
                }
                Ok(Answer::Cancel | Answer::Finish) | Err(RecvTimeoutError::Disconnected) => {
                    return None;
                }
                Ok(Answer::Resize { size: _ } | Answer::Proceed { step: _ })
                | Err(RecvTimeoutError::Timeout) => {}
            }
        }
    }
}
