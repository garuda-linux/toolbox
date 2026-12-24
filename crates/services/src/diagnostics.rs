//! What the Diagnostics page keeps between frames: the last report in its
//! plain and coloured forms and the upload.
//!
//! The service answers on its own threads, so its notes come through a
//! channel that wakes the frame.

pub mod page;
pub mod service;
#[cfg(test)]
mod tests;
pub mod view;

use std::sync::Arc;

use crossbeam_channel::Receiver;
use toolbox_https::Clock;
use toolbox_privatebin::{RequestError, Transport};
use toolbox_pty::{Run, styled_lines};
use toolbox_state::diagnostics::Selection;
use toolbox_system::DiagnosticSource;

use self::page::{Changed, Page, State};
use self::service::{DiagnosticsHandle, DiagnosticsNote, DiagnosticsSink, Request};
use crate::waking::{self, Wake, Waking};

/// The paste server's answer in a dry run: the upload goes nowhere and
/// the page still shows a link.
const DRY_RUN_ANSWER: &str = r#"{"status":0,"id":"dryrun0000000000","deletetoken":"dryrun"}"#;

pub struct DiagnosticsLink {
    handle: DiagnosticsHandle,
    notes: Receiver<DiagnosticsNote>,
    /// Stamps a finished report. A fixed one keeps snapshots stable.
    clock: Arc<dyn Clock>,
}

/// Stands in for the paste server in a dry run and its self-test.
#[derive(Clone, Copy, Debug)]
pub struct DryRunTransport;

struct Sink(Waking<DiagnosticsNote>);

#[derive(Default)]
pub struct Diagnostics {
    page: Page,
    /// The report's lines with their colours, parsed once per report.
    lines: Vec<Vec<Run>>,
    /// Goes up with every new `lines`, which may land where the last ones
    /// were with as many lines.
    revision: u64,
    /// `None` in tests that need no service: nothing is collected.
    link: Option<DiagnosticsLink>,
}

impl core::fmt::Debug for DiagnosticsLink {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.debug_struct("DiagnosticsLink").finish_non_exhaustive()
    }
}

impl core::fmt::Debug for Diagnostics {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.debug_struct("Diagnostics")
            .field("state", &self.page.state)
            .field("upload", &self.page.share)
            .finish_non_exhaustive()
    }
}

impl Transport for DryRunTransport {
    fn post(&self, _url: &str, _body: &str) -> Result<String, RequestError> {
        Ok(DRY_RUN_ANSWER.to_owned())
    }
}

impl DiagnosticsSink for Sink {
    fn note(&self, note: DiagnosticsNote) {
        self.0.send(note);
    }
}

impl Diagnostics {
    pub fn new(link: Option<DiagnosticsLink>) -> Self {
        Self {
            link,
            ..Self::default()
        }
    }

    pub const fn page(&self) -> &Page {
        &self.page
    }

    pub fn lines(&self) -> &[Vec<Run>] {
        &self.lines
    }

    pub const fn revision(&self) -> u64 {
        self.revision
    }

    /// Starts `selection`, which cancels a collection that runs. Refused
    /// while an upload runs: its link belongs to the report shown.
    pub fn collect(&self, selection: Selection) {
        self.send(Request::Collect(selection));
    }

    pub fn cancel(&self) {
        self.send(Request::Cancel);
    }

    /// Uploads the redacted report the question showed, not before it is
    /// ready, without a service or while an upload runs.
    pub fn upload(&mut self) {
        let Some(text) = self
            .page
            .shareable
            .as_ref()
            .map(|ready| ready.text().to_owned())
        else {
            return;
        };

        if self.link.is_none() || text.is_empty() || self.page.share.running() {
            return;
        }

        self.page.share.start();
        self.send(Request::Upload(text));
    }

    pub fn clear_upload(&mut self) {
        self.page.share.clear();
    }

    /// Takes the notes that came since the last frame. Returns what they
    /// changed, in order.
    pub fn take(&mut self) -> Vec<Changed> {
        let Some(link) = self.link.as_ref() else {
            return Vec::new();
        };

        link.notes
            .try_iter()
            .map(|note| {
                let changed = self.page.apply(note);
                if changed == (Changed::Report { ready: true }) {
                    self.page.collected = Some(link.clock.now());
                }

                if matches!(changed, Changed::Report { ready: _ }) {
                    self.lines = if self.page.state == State::Report {
                        styled_lines(&self.page.raw)
                    } else {
                        Vec::new()
                    };
                    self.revision = self.revision.wrapping_add(1);
                }

                changed
            })
            .collect()
    }

    fn send(&self, request: Request) {
        if let Some(link) = &self.link {
            link.handle.send(request);
        }
    }
}

#[cfg(any(test, feature = "testing"))]
impl Diagnostics {
    /// The state a page test shows, without a service.
    pub fn showing(page: Page) -> Self {
        Self {
            lines: styled_lines(&page.raw),
            revision: 0,
            page,
            link: None,
        }
    }
}

/// Starts the service on `runtime`. Each note calls `wake`.
#[must_use = "the link is the only way to the service"]
pub fn spawn(
    runtime: &tokio::runtime::Handle,
    wake: Wake,
    source: Arc<dyn DiagnosticSource>,
    transport: Arc<dyn Transport>,
    clock: Arc<dyn Clock>,
) -> DiagnosticsLink {
    let (sender, notes) = waking::channel(wake);
    let sink = Arc::new(Sink(sender));

    DiagnosticsLink {
        handle: service::spawn(runtime, source, transport, sink),
        notes,
        clock,
    }
}
