//! Collects diagnostic reports and uploads them, one collection at a time.
//!
//! A new collection cancels the one that runs. The programs and the HTTPS
//! request block, so both run on blocking threads and answer through a
//! [`DiagnosticsSink`].

#[cfg(test)]
mod tests;

use core::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

use tokio::runtime::Handle;
use tokio::sync::mpsc::{Sender, UnboundedReceiver, UnboundedSender, channel, unbounded_channel};
use toolbox_plan::VariantArray as _;
use toolbox_privatebin::Transport;
use toolbox_pty::cut_ansi;
use toolbox_state::diagnostics::{Collector, Outcome, Redacted, Selection, full_report, redact};
use toolbox_system::DiagnosticSource;

use crate::share::{ShareNote, ShareSink, Sharer};

#[derive(Debug)]
pub enum Request {
    Collect(Selection),
    Cancel,
    /// The text the confirm dialog showed.
    Upload(Arc<Redacted>),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DiagnosticsNote {
    Started(Selection),
    Collecting(Collector),
    Finished(Selection, Outcome),
    /// The collection panicked before it had an outcome.
    Stopped(Selection),
    /// The finished report as it may leave the machine. Comes right
    /// after its `Finished`.
    Shareable(Arc<Redacted>),
    Cancelled,
    Upload(ShareNote),
}

pub trait DiagnosticsSink: Send + Sync {
    fn note(&self, note: DiagnosticsNote);
}

#[derive(Clone, Debug)]
pub struct DiagnosticsHandle {
    commands: UnboundedSender<Request>,
}

struct Run {
    id: u64,
    cancel: Arc<AtomicBool>,
}

struct Done {
    id: u64,
    selection: Selection,
    ended: Ended,
}

enum Ended {
    /// The collection panicked.
    Stopped,
    Cancelled,
    Collected {
        outcome: Outcome,
        /// Only a report may leave the machine.
        shareable: Option<Arc<Redacted>>,
    },
}

struct Service {
    source: Arc<dyn DiagnosticSource>,
    sink: Arc<dyn DiagnosticsSink>,
    runtime: Handle,
    results: Sender<Done>,
    run: Option<Run>,
    last_id: u64,
    /// Refuses a second upload while one runs.
    sharer: Sharer,
}

struct Relay(Arc<dyn DiagnosticsSink>);

impl ShareSink for Relay {
    fn note(&self, note: ShareNote) {
        self.0.note(DiagnosticsNote::Upload(note));
    }
}

impl DiagnosticsHandle {
    /// Sending fails only after shutdown, when nobody listens anymore.
    pub fn send(&self, command: Request) {
        if self.commands.send(command).is_err() {
            tracing::debug!("the diagnostics service is gone");
        }
    }
}

impl Service {
    fn handle(&mut self, command: Request) {
        match command {
            Request::Collect(selection) => {
                if self.sharer.running() {
                    tracing::info!("no new report while the last one is uploaded");
                } else {
                    self.collect(selection);
                }
            }
            Request::Cancel => {
                if self.stop() {
                    tracing::info!("the diagnostics collection was cancelled");
                    self.sink.note(DiagnosticsNote::Cancelled);
                }
            }
            Request::Upload(text) => {
                if !self.sharer.share(text) {
                    tracing::warn!("a report was not uploaded, another upload runs");
                }
            }
        }
    }

    fn collect(&mut self, selection: Selection) {
        self.stop();
        self.last_id = self.last_id.wrapping_add(1);

        let id = self.last_id;
        let cancel = Arc::new(AtomicBool::new(false));
        let source = Arc::clone(&self.source);
        let sink = Arc::clone(&self.sink);
        let flag = Arc::clone(&cancel);

        tracing::info!("collecting diagnostics: {}", selection.as_str());
        self.sink.note(DiagnosticsNote::Started(selection));
        self.run = Some(Run { id, cancel });

        let work = self.runtime.spawn_blocking(move || {
            let Some(outcome) = run(selection, source.as_ref(), &flag, sink.as_ref()) else {
                return Ended::Cancelled;
            };

            let shareable = match &outcome {
                Outcome::Report(text) => Some(Arc::new(redact(&cut_ansi(text), &source.known()))),
                Outcome::Unavailable | Outcome::Refused(_) | Outcome::Failed(_) => None,
            };

            Ended::Collected { outcome, shareable }
        });

        // A panic in the blocking work ends as a stopped collection.
        let results = self.results.clone();

        self.runtime.spawn(async move {
            let ended = work.await.unwrap_or(Ended::Stopped);

            // The service ends with the app. Nobody waits then.
            results
                .send(Done {
                    id,
                    selection,
                    ended,
                })
                .await
                .ok();
        });
    }

    /// Cancels the running collection. Returns whether one ran.
    fn stop(&mut self) -> bool {
        self.run
            .take()
            .map(|run| run.cancel.store(true, Ordering::Relaxed))
            .is_some()
    }

    fn finish(&mut self, done: Done) {
        // A cancelled run's late result is not the page's business.
        if self.run.as_ref().is_none_or(|run| run.id != done.id) {
            return;
        }

        self.run = None;

        match done.ended {
            Ended::Stopped => self.sink.note(DiagnosticsNote::Stopped(done.selection)),
            Ended::Cancelled => self.sink.note(DiagnosticsNote::Cancelled),
            Ended::Collected { outcome, shareable } => {
                tracing::info!("diagnostics collected: {}", done.selection.as_str());
                self.sink
                    .note(DiagnosticsNote::Finished(done.selection, outcome));

                if let Some(shareable) = shareable {
                    self.sink.note(DiagnosticsNote::Shareable(shareable));
                }
            }
        }
    }
}

/// Starts the service on `runtime`. A panic in it is logged, the page
/// then hears nothing more.
pub fn spawn(
    runtime: &Handle,
    source: Arc<dyn DiagnosticSource>,
    transport: Arc<dyn Transport>,
    sink: Arc<dyn DiagnosticsSink>,
) -> DiagnosticsHandle {
    // toolbox-lint: allow(unbounded-channel) The frame sends one request for each click, and the service answers each at once.
    let (commands, receiver) = unbounded_channel();
    let task = runtime.spawn(serve(receiver, source, transport, sink, runtime.clone()));

    drop(runtime.spawn(async move {
        if let Err(error) = task.await
            && error.is_panic()
        {
            tracing::error!("the diagnostics service stopped after a panic: {error}");
        }
    }));

    DiagnosticsHandle { commands }
}

async fn serve(
    mut commands: UnboundedReceiver<Request>,
    source: Arc<dyn DiagnosticSource>,
    transport: Arc<dyn Transport>,
    sink: Arc<dyn DiagnosticsSink>,
    runtime: Handle,
) {
    let (results, mut finished) = channel(1);
    let sharer = Sharer::new(
        runtime.clone(),
        transport,
        Arc::new(Relay(Arc::clone(&sink))),
    );

    let mut service = Service {
        source,
        sink,
        runtime,
        results,
        run: None,
        last_id: 0,
        sharer,
    };

    loop {
        tokio::select! {
            command = commands.recv() => match command {
                Some(command) => service.handle(command),
                None => break,
            },
            Some(done) = finished.recv() => service.finish(done),
        }
    }

    service.stop();
}

/// `None` after a cancel.
fn run(
    selection: Selection,
    source: &dyn DiagnosticSource,
    cancel: &Arc<AtomicBool>,
    sink: &dyn DiagnosticsSink,
) -> Option<Outcome> {
    match selection {
        Selection::One(collector) => source.collect(collector, cancel),
        Selection::All => {
            let mut parts = Vec::new();

            for &collector in Collector::VARIANTS {
                if cancel.load(Ordering::Relaxed) {
                    return None;
                }

                sink.note(DiagnosticsNote::Collecting(collector));

                parts.push((collector, source.collect(collector, cancel)?));
            }

            Some(Outcome::Report(full_report(&parts)))
        }
    }
}
