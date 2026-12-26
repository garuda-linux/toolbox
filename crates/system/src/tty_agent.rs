//! polkit's text agent for the command line. pkexec's own text prompt
//! cannot authenticate on polkit 127 and 128 (polkit-org/polkit#686), while
//! `pkttyagent` registered for the process that starts pkexec can.

#[cfg(test)]
mod tests;

use core::fmt;
use core::time::Duration;
use std::io::{self, Read as _};
use std::os::fd::AsFd;
use std::path::PathBuf;
use std::process::{Child, ChildStderr, Command, Stdio};
use std::sync::mpsc::{self, Receiver, SyncSender};
use std::thread::JoinHandle;
use std::time::Instant;

use rustix::event::{PollFd, PollFlags, Timespec, poll};
use rustix::io::retry_on_intr;
use rustix::process::{Pid, Signal, WaitId, WaitIdOptions, kill_process, waitid};

use crate::command::ends_with_us;

const PKTTYAGENT: &str = "/usr/bin/pkttyagent";

/// polkitd answers a registration within milliseconds, on a busy system
/// after more than 5 seconds. An agent that ends ends the wait at once.
const REGISTER_WAIT: Duration = Duration::from_secs(30);

/// How often the wait for a registration looks whether it is still wanted.
const LOOK_AGAIN: Duration = Duration::from_millis(100);

/// How long a stopped agent may take to end before it is killed, and one
/// that wrote to standard error before it counts as registered.
const STOP_WAIT: Duration = Duration::from_secs(1);

#[derive(Debug, thiserror::Error)]
pub enum AgentError {
    #[error("pkttyagent did not start")]
    NotStarted(#[source] io::Error),
    #[error("pkttyagent was not registered: {words}")]
    NotRegistered { words: String },
    #[error("pkttyagent was not registered within {0:?}")]
    TimedOut(Duration),
    #[error("the command was stopped before pkttyagent was registered")]
    Stopped,
}

/// Runs a text agent for a process. Tests answer from a fake.
pub trait TtyAgents: Send + Sync {
    /// Returns once polkit knows the agent. It runs until the answer is
    /// dropped. `stopped` ends the wait early.
    ///
    /// # Errors
    ///
    /// [`AgentError`] when the agent did not start, polkit refused it or
    /// `stopped` said so first.
    fn start(&self, pid: Pid, stopped: fn() -> bool) -> Result<RunningAgent, AgentError>;
}

/// Stops its agent when dropped.
pub struct RunningAgent {
    /// Reaped only by the drop, so it never names another process. `None`
    /// for a fake.
    pid: Option<Pid>,
    _stops_on_drop: Box<dyn Send>,
}

impl fmt::Debug for RunningAgent {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("RunningAgent").finish_non_exhaustive()
    }
}

impl RunningAgent {
    #[cfg(any(test, feature = "testing"))]
    pub fn new(stops_on_drop: impl Send + 'static) -> Self {
        Self {
            pid: None,
            _stops_on_drop: Box::new(stops_on_drop),
        }
    }

    /// Stops the agent with its question open, and returns once it rests, so
    /// the terminal keeps the modes of that question.
    pub fn pause(&self) {
        let Some(pid) = self.pid else {
            return;
        };

        // An agent that ended is as good, and stays for its reaper.
        let rests = WaitIdOptions::STOPPED | WaitIdOptions::EXITED | WaitIdOptions::NOWAIT;
        let paused = kill_process(pid, Signal::STOP)
            .and_then(|()| retry_on_intr(|| waitid(WaitId::Pid(pid), rests)));

        if let Err(error) = paused {
            tracing::warn!("pkttyagent did not stop: {error}");
        }
    }

    pub fn resume(&self) {
        if let Some(pid) = self.pid
            && let Err(error) = kill_process(pid, Signal::CONT)
        {
            tracing::warn!("pkttyagent did not go on: {error}");
        }
    }
}

#[derive(Clone, Debug)]
pub struct Pkttyagent {
    program: PathBuf,
    wait: Duration,
}

impl Default for Pkttyagent {
    fn default() -> Self {
        Self::new(PKTTYAGENT, REGISTER_WAIT)
    }
}

impl Pkttyagent {
    pub fn new(program: impl Into<PathBuf>, wait: Duration) -> Self {
        Self {
            program: program.into(),
            wait,
        }
    }
}

impl TtyAgents for Pkttyagent {
    fn start(&self, pid: Pid, stopped: fn() -> bool) -> Result<RunningAgent, AgentError> {
        let (told, heard) = mpsc::sync_channel(1);
        let (stop, dropped) = mpsc::sync_channel::<()>(1);
        let agent = self.clone();

        // The parent-death signal follows the thread that started the
        // agent, so that thread lives exactly as long as the agent.
        let thread = std::thread::Builder::new()
            .name("pkttyagent".to_owned())
            .spawn(move || agent.keep(pid, stopped, &told, &dropped))
            .map_err(AgentError::NotStarted)?;

        match heard.recv() {
            Ok(Ok(started)) => Ok(RunningAgent {
                pid: Some(started),
                _stops_on_drop: Box::new(Keeper {
                    stop: Some(stop),
                    thread: Some(thread),
                }),
            }),
            Ok(Err(error)) => {
                join(thread);
                Err(error)
            }
            Err(mpsc::RecvError) => Err(AgentError::NotStarted(io::Error::other(
                "the thread of pkttyagent ended early",
            ))),
        }
    }
}

impl Pkttyagent {
    fn keep(
        &self,
        pid: Pid,
        stopped: fn() -> bool,
        told: &SyncSender<Result<Pid, AgentError>>,
        dropped: &Receiver<()>,
    ) {
        let started = Instant::now();
        let mut child = match self.spawn(pid) {
            Ok(child) => child,
            Err(error) => {
                told.send(Err(error)).ok();
                return;
            }
        };

        if let Err(error) = registered(&mut child, self.wait, stopped) {
            end(&mut child);

            told.send(Err(error)).ok();
            return;
        }

        tracing::info!(
            "pkttyagent registered for process {pid} in {:?}",
            started.elapsed()
        );
        told.send(Ok(Pid::from_child(&child))).ok();

        // Ends when the keeper drops its sender.
        dropped.recv().ok();
        end(&mut child);
    }

    fn spawn(&self, pid: Pid) -> Result<Child, AgentError> {
        let mut command = Command::new(&self.program);
        command
            // pkttyagent closes the descriptor once polkit has it. Its
            // standard output is unused, so it serves without passing a
            // descriptor by number.
            .args([
                "--process",
                &pid.to_string(),
                "--fallback",
                "--notify-fd",
                "1",
            ])
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());

        // A signal that ends the command line at once, such as a SIGTERM
        // during a read, must not leave the agent behind.
        ends_with_us(&mut command, keys_left_to_us);

        let child = command.spawn().map_err(AgentError::NotStarted)?;
        tracing::debug!("started {} for process {pid}", self.program.display());
        Ok(child)
    }
}

struct Keeper {
    stop: Option<SyncSender<()>>,
    thread: Option<JoinHandle<()>>,
}

impl Drop for Keeper {
    fn drop(&mut self) {
        drop(self.stop.take());

        if let Some(thread) = self.thread.take() {
            join(thread);
        }
    }
}

fn join(thread: JoinHandle<()>) {
    if thread.join().is_err() {
        tracing::error!("the thread of pkttyagent panicked");
    }
}

/// At Ctrl+Z the agent turns the echo on and never off again, so
/// [`RunningAgent::pause`] stops it instead.
fn keys_left_to_us() -> io::Result<()> {
    toolbox_pty::ignore_quit()?;
    toolbox_pty::block_ctrl_z()
}

/// Waits until the agent closes its standard output. It also closes when
/// the agent exits after a refusal, which first writes its reason to
/// standard error.
fn registered(child: &mut Child, wait: Duration, stopped: fn() -> bool) -> Result<(), AgentError> {
    let (Some(mut notify), Some(mut stderr)) = (child.stdout.take(), child.stderr.take()) else {
        return Err(AgentError::NotStarted(io::Error::other("no pipes")));
    };

    let started = Instant::now();
    while !ready(&notify, LOOK_AGAIN.min(wait)) {
        if stopped() {
            return Err(AgentError::Stopped);
        }
        if started.elapsed() >= wait {
            return Err(AgentError::TimedOut(wait));
        }
    }

    let mut rest = Vec::new();
    notify.read_to_end(&mut rest).inspect_err(unread).ok();

    // Words alone are no refusal, a registered agent may warn too. A
    // refused one ends a moment after its words.
    let closed = Instant::now();
    let mut exited = ended(child);
    while !exited && ready(&stderr, Duration::ZERO) && closed.elapsed() < STOP_WAIT {
        std::thread::sleep(LOOK_AGAIN);
        exited = ended(child);
    }

    if exited {
        return Err(AgentError::NotRegistered {
            words: words(&mut stderr),
        });
    }

    // Kept open: a closed reader would end the agent with SIGPIPE at its
    // next warning.
    child.stderr = Some(stderr);
    Ok(())
}

fn ended(child: &mut Child) -> bool {
    child.try_wait().ok().flatten().is_some()
}

fn ready(fd: &impl AsFd, wait: Duration) -> bool {
    let mut fds = [PollFd::new(fd, PollFlags::IN)];
    let timeout = Timespec::try_from(wait).ok();

    matches!(poll(&mut fds, timeout.as_ref()), Ok(ready) if ready > 0)
}

fn unread(error: &io::Error) {
    tracing::debug!("pkttyagent's output was not read to its end: {error}");
}

fn words(stderr: &mut ChildStderr) -> String {
    let mut words = String::new();
    stderr.read_to_string(&mut words).inspect_err(unread).ok();
    words.trim().to_owned()
}

/// SIGTERM, then SIGKILL after [`STOP_WAIT`]. Either way the agent is
/// reaped.
fn end(child: &mut Child) {
    let pid = Pid::from_child(child);
    if let Err(error) = kill_process(pid, Signal::TERM) {
        tracing::debug!("pkttyagent did not take SIGTERM: {error}");
    }

    let started = Instant::now();
    while started.elapsed() < STOP_WAIT {
        match child.try_wait() {
            Ok(Some(status)) => {
                tracing::debug!("pkttyagent ended: {status}");
                return;
            }
            Ok(None) => std::thread::sleep(Duration::from_millis(10)),
            Err(error) => {
                tracing::warn!("pkttyagent's end is unknown: {error}");
                return;
            }
        }
    }

    if let Err(error) = child.kill().and_then(|()| child.wait()) {
        tracing::warn!("pkttyagent's end is unknown: {error}");
    }
}
