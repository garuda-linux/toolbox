//! Runs a slow read of the system off the UI thread and hands the newest
//! result to the frame.
//!
//! It reads at start, on every request and, with a period, again once the
//! period has passed since the last read. Reads block, so they run on
//! tokio's blocking threads. Requests that pile up while a read runs
//! become one more read.

#[cfg(test)]
mod tests;

use core::convert::Infallible;
use core::error::Error;
use core::time::Duration;
use std::sync::Arc;

use tokio::runtime::Handle;
use tokio::sync::mpsc::{UnboundedReceiver, UnboundedSender, unbounded_channel};
use tokio::sync::watch;
use tokio::time::Instant;
use toolbox_gui_kit::Loadable;

use crate::spawn::spawn_logged;
use crate::waking::Wake;

#[derive(Debug)]
pub struct ReaderHandle<T, E> {
    requests: UnboundedSender<Request>,
    reading: watch::Receiver<Loadable<T, ReadError<E>>>,
}

/// A reader and its last reading, as the app keeps them. Without a reader
/// (tests that need none) nothing is ever loaded.
#[derive(Debug)]
pub struct Watched<T, E> {
    handle: Option<ReaderHandle<T, E>>,
    reading: Loadable<T, ReadError<E>>,
    /// Counts the readings taken, so a page tells a new reading from the
    /// one its rows were built from without comparing it.
    revision: u64,
}

#[derive(Debug, thiserror::Error)]
pub enum ReadError<E> {
    #[error("the read failed")]
    Failed(#[source] Arc<E>),
    /// The read panicked, which the log tells with its message.
    #[error("the read stopped")]
    Stopped,
}

/// Only the [`Arc`] is copied, so `E` needs no `Clone`.
impl<E> Clone for ReadError<E> {
    fn clone(&self) -> Self {
        match self {
            Self::Failed(error) => Self::Failed(Arc::clone(error)),
            Self::Stopped => Self::Stopped,
        }
    }
}

#[derive(Debug)]
enum Request {
    Read,
    Every(Option<Duration>),
}

impl<T, E> ReaderHandle<T, E> {
    pub fn refresh(&self) {
        self.send(Request::Read);
    }

    /// Reads again every `period` after the last read. `None` stops that.
    pub fn every(&self, period: Option<Duration>) {
        self.send(Request::Every(period));
    }

    fn send(&self, request: Request) {
        if self.requests.send(request).is_err() {
            tracing::debug!("a reader is gone");
        }
    }

    pub fn changed(&mut self) -> Option<Loadable<T, ReadError<E>>> {
        fresh(&mut self.reading)
    }
}

/// Without a reader, as a service in tests that need none.
impl<T, E> Default for Watched<T, E> {
    fn default() -> Self {
        Self::new(None)
    }
}

impl<T, E> Watched<T, E> {
    pub fn new(handle: Option<ReaderHandle<T, E>>) -> Self {
        Self {
            handle,
            reading: Loadable::default(),
            revision: 0,
        }
    }

    /// A reading without a reader, for a page test.
    #[cfg(any(test, feature = "testing"))]
    pub const fn loaded(reading: Loadable<T, ReadError<E>>) -> Self {
        Self {
            handle: None,
            reading,
            revision: 0,
        }
    }

    pub fn take(&mut self) {
        if let Some(reading) = self.handle.as_mut().and_then(ReaderHandle::changed) {
            self.reading = reading;
            self.revision = self.revision.wrapping_add(1);
        }
    }

    pub fn refresh(&self) {
        if let Some(handle) = &self.handle {
            handle.refresh();
        }
    }

    /// Reads again every `period`, or only when asked with `None`.
    pub fn every(&self, period: Option<Duration>) {
        if let Some(handle) = &self.handle {
            handle.every(period);
        }
    }

    pub const fn reading(&self) -> &Loadable<T, ReadError<E>> {
        &self.reading
    }

    /// The reading while a reader feeds it, `None` without one.
    pub const fn fed(&self) -> Option<&Loadable<T, ReadError<E>>> {
        match self.handle {
            Some(_) => Some(&self.reading),
            None => None,
        }
    }

    /// Changes with every reading taken.
    pub const fn revision(&self) -> u64 {
        self.revision
    }

    pub fn latest(&self) -> Option<&T> {
        self.reading.get()
    }

    /// Whether a reader feeds it and its answer has not been taken yet.
    #[cfg(any(test, feature = "testing"))]
    pub const fn awaits(&self) -> bool {
        self.handle.is_some()
            && matches!(
                self.reading,
                Loadable::NotLoaded | Loadable::Loading { previous: _ }
            )
    }
}

/// The value `receiver` holds, once per change. An error means the task
/// that sends ended, and the last value stays.
pub fn fresh<T>(receiver: &mut watch::Receiver<T>) -> Option<T>
where
    T: Clone,
{
    receiver
        .has_changed()
        .unwrap_or(false)
        .then(|| receiver.borrow_and_update().clone())
}

/// Starts the reader and its first read. `what` names it in the log.
#[must_use = "the handle is the only way to the reader"]
pub fn spawn<T, R>(
    runtime: &Handle,
    wake: Wake,
    what: &'static str,
    read: R,
) -> ReaderHandle<T, Infallible>
where
    T: Send + Sync + 'static,
    R: Fn() -> T + Send + Sync + 'static,
{
    spawn_fallible(runtime, wake, what, move || Ok::<T, Infallible>(read()))
}

/// [`spawn`] for a read that can fail. The reading then keeps the last
/// value beside the error.
#[must_use = "the handle is the only way to the reader"]
pub fn spawn_fallible<T, E, R>(
    runtime: &Handle,
    wake: Wake,
    what: &'static str,
    read: R,
) -> ReaderHandle<T, E>
where
    T: Send + Sync + 'static,
    E: Error + Send + Sync + 'static,
    R: Fn() -> Result<T, E> + Send + Sync + 'static,
{
    // toolbox-lint: allow(unbounded-channel) The frame sends, and the reader takes all that waits at once after each read.
    let (requests, queue) = unbounded_channel();
    let (sender, reading) = watch::channel(Loadable::default());
    let handle = ReaderHandle { requests, reading };

    handle.refresh();
    spawn_logged(
        runtime,
        what,
        serve(queue, Arc::new(read), sender, wake, what),
    );
    handle
}

async fn serve<T, E, R>(
    mut requests: UnboundedReceiver<Request>,
    read: Arc<R>,
    outlet: watch::Sender<Loadable<T, ReadError<E>>>,
    wake: Wake,
    what: &'static str,
) where
    T: Send + Sync + 'static,
    E: Error + Send + Sync + 'static,
    R: Fn() -> Result<T, E> + Send + Sync + 'static,
{
    let mut period = None;
    let mut next: Option<Instant> = None;
    let mut batch = Vec::new();

    loop {
        // Every request waiting comes at once, so a burst asks for one read.
        let due = tokio::select! {
            received = requests.recv_many(&mut batch, usize::MAX) => {
                if received == 0 {
                    return;
                }

                let mut due = false;
                for request in &batch {
                    match request {
                        Request::Read => due = true,
                        Request::Every(new_period) => {
                            period = *new_period;
                            next = period.map(|every| Instant::now() + every);
                        }
                    }
                }

                batch.clear();

                due
            },
            () = sleep_until(next) => true,
        };

        if !due {
            continue;
        }

        outlet.send_modify(Loadable::start_loading);
        wake.wake();

        let run = Arc::clone(&read);

        // Its close line says how long the read took.
        let span = tracing::debug_span!("read", what);
        let result = match tokio::task::spawn_blocking(move || span.in_scope(|| run())).await {
            Ok(answer) => answer.map_err(|error| ReadError::Failed(Arc::new(error))),
            Err(error) => {
                tracing::error!("reading {what} stopped: {error}");
                Err(ReadError::Stopped)
            }
        };

        outlet.send_modify(|reading| reading.finish(result));
        wake.wake();
        next = period.map(|every| Instant::now() + every);
    }
}

/// Never wakes without a deadline.
async fn sleep_until(deadline: Option<Instant>) {
    match deadline {
        Some(deadline) => tokio::time::sleep_until(deadline).await,
        None => core::future::pending().await,
    }
}
