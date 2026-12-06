//! pkexec's own text prompt cannot authenticate on polkit 127 and 128
//! (polkit-org/polkit#686), so in the foreground of its terminal the
//! command line runs `pkttyagent` for its own process before its first
//! pkexec. A job in the background would fight the shell for the terminal,
//! so there standard input must be the terminal, as for pkexec's own
//! prompt. An
//! agent of a parent shell does not cover pkexec's caller. With
//! `--fallback` a desktop agent of the session still asks first. The agent
//! ends with the command.

#[cfg(test)]
mod tests;

use std::io::IsTerminal as _;

use parking_lot::Mutex;
use toolbox_system::{Pkttyagent, RunningAgent, TtyAgents};

static AGENT: Agent = Agent::new();

pub struct Agent {
    slot: Mutex<Slot>,
}

enum Slot {
    Untried,
    Running(#[expect(dead_code, reason = "held until the command ends")] RunningAgent),
    /// pkexec asks on its own, as without this agent.
    Missing,
}

impl Agent {
    const fn new() -> Self {
        Self {
            slot: Mutex::new(Slot::Untried),
        }
    }

    /// Starts the agent once a command, and only where `has_tty` says a
    /// password can be typed. Blocks until polkit has it.
    fn ensure(&self, agents: &dyn TtyAgents, has_tty: impl FnOnce() -> bool) {
        let mut slot = self.slot.lock();
        if !matches!(*slot, Slot::Untried) || !has_tty() {
            return;
        }

        *slot = match agents.start(rustix::process::getpid()) {
            Ok(running) => Slot::Running(running),
            Err(error) => {
                tracing::warn!("pkexec asks without a text agent: {error}");
                Slot::Missing
            }
        };
    }

    fn stop(&self) {
        *self.slot.lock() = Slot::Untried;
    }
}

/// Ends the agent when the command ends, on an error or a counted signal
/// too. A signal that ends the process at once reaches the agent as its
/// parent-death signal.
pub struct StopAtEnd;

impl Drop for StopAtEnd {
    fn drop(&mut self) {
        AGENT.stop();
    }
}

/// Before a pkexec of the command line. In the foreground of the
/// controlling terminal standard input may be a file.
pub fn ensure() {
    AGENT.ensure(&Pkttyagent::default(), || {
        in_foreground() || std::io::stdin().is_terminal()
    });
}

fn in_foreground() -> bool {
    super::terminal::tty()
        .and_then(|tty| rustix::termios::tcgetpgrp(&tty).ok())
        .is_some_and(|group| group == rustix::process::getpgrp())
}
