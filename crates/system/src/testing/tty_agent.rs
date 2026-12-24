//! A text agent that counts its starts and stops and runs nothing.

use core::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;

use rustix::process::Pid;

use crate::tty_agent::{AgentError, RunningAgent, TtyAgents};

#[derive(Debug, Default)]
pub struct FakeTtyAgents {
    /// The words of a refusal for every start, `None` to register.
    refused: Option<String>,
    started: Arc<AtomicUsize>,
    stopped: Arc<AtomicUsize>,
}

impl FakeTtyAgents {
    pub fn refusing(words: &str) -> Self {
        Self {
            refused: Some(words.to_owned()),
            ..Self::default()
        }
    }

    pub fn started(&self) -> usize {
        self.started.load(Ordering::SeqCst)
    }

    pub fn stopped(&self) -> usize {
        self.stopped.load(Ordering::SeqCst)
    }
}

struct Stops(Arc<AtomicUsize>);

impl Drop for Stops {
    fn drop(&mut self) {
        self.0.fetch_add(1, Ordering::SeqCst);
    }
}

impl TtyAgents for FakeTtyAgents {
    fn start(&self, _pid: Pid, _stopped: fn() -> bool) -> Result<RunningAgent, AgentError> {
        self.started.fetch_add(1, Ordering::SeqCst);

        self.refused.as_ref().map_or_else(
            || Ok(RunningAgent::new(Stops(Arc::clone(&self.stopped)))),
            |words| {
                Err(AgentError::NotRegistered {
                    words: words.clone(),
                })
            },
        )
    }
}
