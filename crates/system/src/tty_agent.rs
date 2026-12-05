//! polkit's text agent for the command line. pkexec's own text prompt
//! cannot authenticate on polkit 127 and 128 (polkit-org/polkit#686), while
//! `pkttyagent` registered for the process that starts pkexec can.

#[cfg(test)]
mod tests;

use core::fmt;
use core::time::Duration;
use std::io::{self, Read as _};
use std::os::fd::AsFd;
use std::os::unix::process::CommandExt as _;
use std::path::PathBuf;
use std::process::{Child, ChildStderr, Command, Stdio};
use std::sync::mpsc::{self, Receiver, Sender};
use std::thread::JoinHandle;
use std::time::Instant;

use rustix::event::{PollFd, PollFlags, Timespec, poll};
use rustix::process::{Pid, Signal};

pub const PKTTYAGENT: &str = "/usr/bin/pkttyagent";

/// polkitd answers a registration within milliseconds. A slower one is
/// treated as broken, so a command never hangs before its password.
const REGISTER_WAIT: Duration = Duration::from_secs(5);

/// How long a stopped agent may take to end before it is killed.
const STOP_WAIT: Duration = Duration::from_secs(1);

#[derive(Debug, thiserror::Error)]
pub enum AgentError {
    #[error("pkttyagent did not start")]
    NotStarted(#[source] io::Error),
    #[error("pkttyagent was not registered: {words}")]
    NotRegistered { words: String },
    #[error("pkttyagent was not registered within {0:?}")]
    TimedOut(Duration),
}

/// Runs a text agent for a process. Tests answer from a fake.
pub trait TtyAgents: Send + Sync {
    /// Returns once polkit knows the agent. It runs until the answer is
    /// dropped.
    ///
    /// # Errors
    ///
    /// [`AgentError`] when the agent did not start or polkit refused it.
    fn start(&self, pid: Pid) -> Result<RunningAgent, AgentError>;
}

/// Stops its agent when dropped.
pub struct RunningAgent {
    _stops_on_drop: Box<dyn Send>,
}

impl fmt::Debug for RunningAgent {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("RunningAgent").finish_non_exhaustive()
    }
}

impl RunningAgent {
    pub fn new(stops_on_drop: impl Send + 'static) -> Self {
        Self {
            _stops_on_drop: Box::new(stops_on_drop),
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
    fn start(&self, pid: Pid) -> Result<RunningAgent, AgentError> {
        let (told, heard) = mpsc::channel();
        let (stop, stopped) = mpsc::channel::<()>();
        let agent = self.clone();

        // The parent-death signal follows the thread that started the
        // agent, so that thread lives exactly as long as the agent.
        let thread = std::thread::Builder::new()
            .name("pkttyagent".to_owned())
            .spawn(move || agent.keep(pid, &told, &stopped))
            .map_err(AgentError::NotStarted)?;

        match heard.recv() {
            Ok(Ok(())) => Ok(RunningAgent::new(Keeper {
                stop: Some(stop),
                thread: Some(thread),
            })),
            Ok(Err(error)) => {
                thread.join().ok();
                Err(error)
            }
            Err(mpsc::RecvError) => Err(AgentError::NotStarted(io::Error::other(
                "the thread of pkttyagent ended early",
            ))),
        }
    }
}

impl Pkttyagent {
    fn keep(&self, pid: Pid, told: &Sender<Result<(), AgentError>>, stopped: &Receiver<()>) {
        let started = Instant::now();
        let mut child = match self.spawn(pid) {
            Ok(child) => child,
            Err(error) => {
                told.send(Err(error)).ok();
                return;
            }
        };

        let registered = registered(&mut child, self.wait);
        if let Err(error) = registered {
            end(&mut child);
            told.send(Err(error)).ok();
            return;
        }

        tracing::info!(
            "pkttyagent registered for process {pid} in {:?}",
            started.elapsed()
        );
        told.send(Ok(())).ok();

        // Ends when the keeper drops its sender.
        stopped.recv().ok();
        end(&mut child);
    }

    fn spawn(&self, pid: Pid) -> Result<Child, AgentError> {
        let parent = rustix::process::getpid();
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

        #[expect(
            unsafe_code,
            reason = "pre_exec runs in the child between fork and exec"
        )]
        // SAFETY: only async-signal-safe syscalls run between fork and
        // exec, and they touch no memory of the parent.
        unsafe {
            command.pre_exec(move || {
                // A signal that ends the command line at once, such as a
                // SIGTERM during a read, must not leave the agent behind.
                rustix::process::set_parent_process_death_signal(Some(Signal::TERM))?;
                if rustix::process::getppid() != Some(parent) {
                    return Err(io::Error::other("the command line already ended"));
                }

                Ok(())
            });
        }

        let child = command.spawn().map_err(AgentError::NotStarted)?;
        tracing::debug!("started {} for process {pid}", self.program.display());
        Ok(child)
    }
}

struct Keeper {
    stop: Option<Sender<()>>,
    thread: Option<JoinHandle<()>>,
}

impl Drop for Keeper {
    fn drop(&mut self) {
        drop(self.stop.take());
        if let Some(thread) = self.thread.take() {
            thread.join().ok();
        }
    }
}

/// Waits until the agent closes its standard output. It also closes when
/// the agent exits after a refusal, which first writes its reason to
/// standard error.
fn registered(child: &mut Child, wait: Duration) -> Result<(), AgentError> {
    let (Some(mut notify), Some(mut stderr)) = (child.stdout.take(), child.stderr.take()) else {
        return Err(AgentError::NotStarted(io::Error::other("no pipes")));
    };

    if !ready(&notify, Some(wait)) {
        return Err(AgentError::TimedOut(wait));
    }

    let mut rest = Vec::new();
    notify.read_to_end(&mut rest).ok();

    let exited = child.try_wait().ok().flatten().is_some();
    if exited || ready(&stderr, Some(Duration::ZERO)) {
        return Err(AgentError::NotRegistered {
            words: words(&mut stderr),
        });
    }

    // Kept open: a closed reader would end the agent with SIGPIPE at its
    // next warning.
    child.stderr = Some(stderr);
    Ok(())
}

fn ready(fd: &impl AsFd, wait: Option<Duration>) -> bool {
    let mut fds = [PollFd::new(fd, PollFlags::IN)];
    let timeout = wait.and_then(|wait| Timespec::try_from(wait).ok());

    matches!(poll(&mut fds, timeout.as_ref()), Ok(ready) if ready > 0)
}

fn words(stderr: &mut ChildStderr) -> String {
    let mut words = String::new();
    stderr.read_to_string(&mut words).ok();
    words.trim().to_owned()
}

/// SIGTERM, then SIGKILL after [`STOP_WAIT`]. Either way the agent is
/// reaped.
fn end(child: &mut Child) {
    let pid = Pid::from_child(child);
    if let Err(error) = rustix::process::kill_process(pid, Signal::TERM) {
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

    child.kill().ok();
    child.wait().ok();
}
