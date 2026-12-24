//! Ctrl+C on the command line, counted instead of ending the process. In
//! a change the first press lets the running step end and skips the rest,
//! the second stops it now. The command line waits for the helper either
//! way, so a step's cleanup is never cut off. While no step runs the first
//! press ends the change. Ctrl+\, SIGTERM and SIGHUP count as Ctrl+C does,
//! so a closed terminal or a `kill` stops a change as cleanly.
//! A question before a change stops on a counted signal too.

#[cfg(test)]
mod tests;

use core::ops::RangeInclusive;
use core::sync::atomic::{AtomicU8, Ordering};
use core::time::Duration;
use std::sync::{Arc, OnceLock};

use crossbeam_channel::{Receiver, Sender, TrySendError};
use strum::VariantArray as _;
use tokio::runtime::Handle;
use tokio::signal::unix::{SignalKind, signal};
use toolbox_cli::Exit;
pub use toolbox_cli::confirm::Signal;
use toolbox_cli::confirm::{Asking, CONTINUE, Prompt, Typed, consent};
use toolbox_services::apply::ApplyCommand;

use crate::out::{Out, say_error};

/// The error of a question without a terminal, which `--yes` answers.
pub const NO_TERMINAL: &str = "no terminal to ask on\npass --yes to carry it out";

/// How often a wait looks for a signal.
pub const LOOK_AGAIN: Duration = Duration::from_millis(100);

/// The presses of this process, once [`listen`] took the signals over.
static PRESSES: OnceLock<Arc<Presses>> = OnceLock::new();

/// What a question of [`asked`] waits for.
#[derive(Clone, Copy, Debug)]
pub enum Ask<'a> {
    /// `y` or `yes` after this question.
    Question(&'a str),
    /// The name typed out, for a change with its risk named.
    Typed(&'a Typed),
}

/// What the first press does to the running step.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ending {
    AfterTheStep,
    /// The step takes the press as a cancel, as the review of an AUR build
    /// does.
    AtOnce,
    /// No step runs, such as at the password question, so nothing starts.
    NothingRuns,
}

impl Ask<'static> {
    /// `Continue? [y/N]`, for a question that shows no plan.
    pub const CONTINUE: Self = Self::Question(CONTINUE);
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

        // Released after `first` is set, so whoever reads the count reads
        // the first signal too.
        self.count
            .try_update(Ordering::Release, Ordering::Relaxed, |count| {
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
        self.count.load(Ordering::Acquire)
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
        self.signalled().map_or(Exit::Declined, Signal::exit)
    }

    /// The first signal, once one came since the start of the run.
    pub fn signalled(&self) -> Option<Signal> {
        (self.presses.count() != self.start).then(|| self.presses.first())
    }
}

/// The first signal [`listen`] counted in this process, if one came.
pub fn heard() -> Option<Signal> {
    PRESSES
        .get()
        .filter(|presses| presses.count() > 0)
        .map(|presses| presses.first())
}

pub const fn command(press: u8) -> Option<ApplyCommand> {
    match press {
        1 => Some(ApplyCommand::Finish),
        2 => Some(ApplyCommand::Cancel),
        _ => None,
    }
}

/// What the next press does, whichever signal it was. A `kill -HUP` may
/// come while the terminal is still there to read it.
pub const fn note(press: u8, ending: Ending) -> Option<&'static str> {
    match (press, ending) {
        (1, Ending::AfterTheStep) => {
            Some("stopping after this step, press Ctrl+C again to stop it now")
        }
        (1, Ending::AtOnce) => Some("stopping now, this step cannot finish first"),
        (2, Ending::AfterTheStep | Ending::AtOnce) => {
            Some("stopping now, the step's cleanup still runs")
        }
        _ => None,
    }
}

/// The presses of this process. The first call takes Ctrl+C, Ctrl+\, SIGTERM
/// and SIGHUP over for good: their default would end the command line in the
/// middle of a change, or before a question's cleanup ran.
pub fn listen(runtime: &Handle) -> Arc<Presses> {
    let presses = PRESSES.get_or_init(|| {
        let presses = Arc::new(Presses::default());

        // Registered here, not in the task, so a Ctrl+C right after the
        // question is already caught.
        let _runtime = runtime.enter();
        for &kind in Signal::VARIANTS {
            match signal(signal_kind(kind)) {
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

const fn signal_kind(signal: Signal) -> SignalKind {
    match signal {
        Signal::Interrupt => SignalKind::interrupt(),
        Signal::Terminate => SignalKind::terminate(),
        Signal::HangUp => SignalKind::hangup(),
        Signal::Quit => SignalKind::quit(),
    }
}

/// [`consent`] with the signals counted from before the question, so one
/// at it ends the command with the signal's code, as in a change.
pub fn asked(
    prompt: &mut dyn Prompt,
    asking: Asking,
    ask: Ask<'_>,
    runtime: &Handle,
    out: &mut Out<'_>,
) -> Option<Exit> {
    let stopper = Stopper::new(listen(runtime));
    let (question, typed) = match ask {
        Ask::Question(question) => (question, None),
        Ask::Typed(typed) => ("", Some(typed)),
    };

    let consent = consent(prompt, asking, question, typed);
    let exit = stopper
        .signalled()
        .map(Signal::exit)
        .or_else(|| consent.exit());

    if exit == Some(Exit::NeedsYes) {
        let text = if typed.is_some() {
            "no terminal to ask on\ntype the name in a terminal"
        } else {
            NO_TERMINAL
        };

        say_error(out, text);
    }

    exit
}
