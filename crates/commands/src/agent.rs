//! In the foreground of its terminal the command line runs `pkttyagent` for
//! its own process before its first pkexec, see `toolbox_system::tty_agent`.
//! In the background the agent's first read of the terminal stops the whole
//! process group with SIGTTIN, also when no password is needed, so a
//! background job runs without it. An agent of a parent shell does not cover
//! pkexec's caller. With `--fallback` a desktop agent of the session still
//! asks first. The agent ends with the command.

#[cfg(test)]
mod tests;

use std::fs::File;
use std::sync::{Arc, OnceLock};

use parking_lot::Mutex;
use tokio::runtime::Handle;
use toolbox_system::{AgentError, Pkttyagent, RunningAgent, TtyAgents};

use crate::terminal::{AsBefore, foreground_tty};
use crate::{interrupt, suspend};

static AGENT: Agent = Agent::new();

pub struct Agent {
    slot: Mutex<Slot>,
    /// Watches Ctrl+Z while the agent asks.
    runtime: OnceLock<Handle>,
}

enum Slot {
    Untried,
    Running {
        agent: RunningAgent,
        /// After the agent, whose end may leave the terminal without echo.
        #[expect(dead_code, reason = "held until the agent ended")]
        terminal: Option<AsBefore>,
    },
    /// Only a desktop agent can ask, pkexec never does on its own.
    Failed(Arc<AgentError>),
}

impl Agent {
    const fn new() -> Self {
        Self {
            slot: Mutex::new(Slot::Untried),
            runtime: OnceLock::new(),
        }
    }

    /// Starts the agent once a command, and only where `own_terminal` gives one
    /// a password can be typed in. Blocks until polkit has it.
    fn ensure(
        &self,
        agents: &dyn TtyAgents,
        own_terminal: impl FnOnce() -> Option<File>,
    ) -> Result<(), Arc<AgentError>> {
        let mut slot = self.slot.lock();
        if matches!(*slot, Slot::Untried)
            && let Some(tty) = own_terminal()
        {
            // The agent turns the echo on at Ctrl+C. Where both ignore the
            // signal the question would stay and show the password.
            if let Err(error) = toolbox_pty::heed_interrupt() {
                tracing::warn!("Ctrl+C may not end the password question: {error}");
            }

            self.watch(&tty);
            let terminal = AsBefore::of(tty);
            *slot = match agents.start(rustix::process::getpid(), || interrupt::heard().is_some()) {
                Ok(agent) => Slot::Running { agent, terminal },
                Err(error) => {
                    tracing::warn!("no text agent runs for pkexec: {error}");
                    Slot::Failed(Arc::new(error))
                }
            };
        }

        match &*slot {
            Slot::Untried
            | Slot::Running {
                agent: _,
                terminal: _,
            } => Ok(()),
            Slot::Failed(error) => Err(Arc::clone(error)),
        }
    }

    fn watch(&self, tty: &File) {
        let Some(runtime) = self.runtime.get() else {
            return;
        };

        if let Err(error) = tty.try_clone().and_then(|tty| suspend::watch(runtime, tty)) {
            tracing::warn!("a password typed after Ctrl+Z and fg would show: {error}");
        }
    }

    /// Tells the agent. The slot is held while it starts or ends, when no
    /// question is open.
    fn tell(&self, message: fn(&RunningAgent)) {
        if let Some(slot) = self.slot.try_lock()
            && let Slot::Running { agent, terminal: _ } = &*slot
        {
            message(agent);
        }
    }

    fn stop(&self) {
        *self.slot.lock() = Slot::Untried;
    }
}

/// Ends the agent when the command ends, on an error or a counted signal
/// too. A signal that ends the process at once reaches the agent as its
/// parent-death signal.
struct StopAtEnd;

impl Drop for StopAtEnd {
    fn drop(&mut self) {
        AGENT.stop();
    }
}

/// Runs the command `run`, whose text agent watches its terminal on `runtime`
/// and ends with it.
pub fn ended_after<T>(runtime: &Handle, run: impl FnOnce() -> T) -> T {
    let _agent = StopAtEnd;
    AGENT.runtime.get_or_init(|| runtime.clone());

    run()
}

/// Stops the agent at its question, before the command itself stops.
pub fn pause() {
    AGENT.tell(RunningAgent::pause);
}

pub fn resume() {
    AGENT.tell(RunningAgent::resume);
}

/// Before a pkexec of the command line. In the foreground of the
/// controlling terminal standard input may be a file.
///
/// # Errors
///
/// Why the agent does not run, though a password could be typed.
pub fn ensure() -> Result<(), Arc<AgentError>> {
    AGENT.ensure(&Pkttyagent::default(), foreground_tty)
}
