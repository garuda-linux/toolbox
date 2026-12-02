//! Ctrl+C on the command line, counted instead of ending the process. In
//! a change the first press lets the running step end and skips the rest,
//! the second stops it now. The command line waits for the helper either
//! way, so a step's cleanup is never cut off. SIGTERM and SIGHUP count as
//! Ctrl+C does, so a closed terminal or a `kill` stops a change as cleanly.

#[cfg(test)]
mod tests;

use core::ops::RangeInclusive;
use core::sync::atomic::{AtomicU8, Ordering};
use std::sync::{Arc, OnceLock};

use crossbeam_channel::{Receiver, Sender, TrySendError};
use strum::VariantArray as _;
use tokio::runtime::Handle;
use tokio::signal::unix::{SignalKind, signal};
use toolbox_cli::Exit;
use toolbox_services::apply::ApplyCommand;

#[derive(Clone, Copy, Debug, PartialEq, Eq, strum::VariantArray)]
pub enum Signal {
    Interrupt,
    Terminate,
    HangUp,
}

#[derive(Debug)]
pub struct Presses {
    count: AtomicU8,
    /// The first signal that came, which names the exit code.
    first: OnceLock<Signal>,
    /// One wake per signal for a waiting [`Stopper`]. One slot is enough,
    /// as the count, not the wake, says how many came.
    wake: Sender<()>,
    woken: Receiver<()>,
}

#[derive(Debug)]
pub struct Stopper {
    presses: Arc<Presses>,
    start: u8,
    seen: u8,
}

impl Signal {
    /// The code a shell reports for a command this signal ended: 128 and
    /// the signal's number.
    pub const fn exit(self) -> Exit {
        match self {
            Self::Interrupt => Exit::Interrupted,
            Self::Terminate => Exit::Terminated,
            Self::HangUp => Exit::HungUp,
        }
    }

    const fn kind(self) -> SignalKind {
        match self {
            Self::Interrupt => SignalKind::interrupt(),
            Self::Terminate => SignalKind::terminate(),
            Self::HangUp => SignalKind::hangup(),
        }
    }
}

impl Default for Presses {
    fn default() -> Self {
        let (wake, woken) = crossbeam_channel::bounded(1);
        Self {
            count: AtomicU8::default(),
            first: OnceLock::new(),
            wake,
            woken,
        }
    }
}

impl Presses {
    #[cfg(test)]
    pub fn press(&self) {
        self.signal(Signal::Interrupt);
    }

    pub fn signal(&self, signal: Signal) {
        self.first.set(signal).ok();

        self.count
            .try_update(Ordering::Relaxed, Ordering::Relaxed, |count| {
                Some(count.saturating_add(1))
            })
            .ok();

        match self.wake.try_send(()) {
            Ok(()) | Err(TrySendError::Full(())) => {}
            Err(TrySendError::Disconnected(())) => {
                tracing::debug!("no stopper waits for the signal");
            }
        }
    }

    fn count(&self) -> u8 {
        self.count.load(Ordering::Relaxed)
    }

    fn first(&self) -> Signal {
        self.first.get().copied().unwrap_or(Signal::Interrupt)
    }
}

impl Stopper {
    pub fn new(presses: Arc<Presses>) -> Self {
        let start = presses.count();
        Self {
            presses,
            start,
            seen: 0,
        }
    }

    /// Ready after a signal. A wake may be left from an earlier run, so
    /// [`Stopper::take`] says whether one of this run came.
    pub fn woken(&self) -> &Receiver<()> {
        &self.presses.woken
    }

    /// The numbers of the presses since the last call, counted from the
    /// start of the run.
    pub fn take(&mut self) -> RangeInclusive<u8> {
        let now = self.presses.count().saturating_sub(self.start);
        let new = self.seen.saturating_add(1)..=now;
        self.seen = now;
        new
    }

    pub fn exit(&self) -> Exit {
        if self.presses.count() == self.start {
            Exit::Declined
        } else {
            self.presses.first().exit()
        }
    }
}

pub const fn command(press: u8) -> Option<ApplyCommand> {
    match press {
        1 => Some(ApplyCommand::Finish),
        2 => Some(ApplyCommand::Cancel),
        _ => None,
    }
}

pub const fn note(press: u8) -> Option<&'static str> {
    match press {
        1 => Some("stopping after this step, press Ctrl+C again to stop it now"),
        2 => Some("stopping now, the step's cleanup still runs"),
        _ => None,
    }
}

/// The presses of this process. The first call takes Ctrl+C, SIGTERM and
/// SIGHUP over for good: their default would end the command line in the
/// middle of a change.
pub fn listen(runtime: &Handle) -> Arc<Presses> {
    static PRESSES: OnceLock<Arc<Presses>> = OnceLock::new();

    let presses = PRESSES.get_or_init(|| {
        let presses = Arc::new(Presses::default());

        // Registered here, not in the task, so a Ctrl+C right after the
        // question is already caught.
        let _runtime = runtime.enter();
        for &kind in Signal::VARIANTS {
            match signal(kind.kind()) {
                Ok(mut signals) => {
                    let counted = Arc::clone(&presses);
                    drop(runtime.spawn(async move {
                        while signals.recv().await.is_some() {
                            counted.signal(kind);
                        }
                    }));
                }
                Err(error) => tracing::warn!("{kind:?} will end the command at once: {error}"),
            }
        }

        presses
    });

    Arc::clone(presses)
}
