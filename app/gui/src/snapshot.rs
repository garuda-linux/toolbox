//! The system's state, read at start, after every plan and when the window
//! comes back to the front, through a [`reader`](crate::reader).

#[cfg(test)]
mod tests;

use core::convert::Infallible;
use std::sync::Arc;

use parking_lot::Mutex;
use tokio::runtime::Handle;
use toolbox_gui_kit::Loadable;
use toolbox_state::Snapshot;
use toolbox_system::ProbeIssue;

use crate::reader::{self, ReadError, ReaderHandle};
use crate::waking::Wake;

pub type Reading = Loadable<Probed, ReadError<Infallible>>;

pub type SnapshotHandle = ReaderHandle<Probed, Infallible>;

/// Where the read of the system stands.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SnapshotRead {
    Idle,
    /// A read runs, for a Read again that spins meanwhile.
    Running,
    /// A read failed before any came in, so nothing waits for one.
    FirstFailed,
}

impl SnapshotRead {
    pub fn of(reading: &Reading) -> Self {
        if reading.is_loading() {
            Self::Running
        } else if reading.get().is_none() && reading.error().is_some() {
            Self::FirstFailed
        } else {
            Self::Idle
        }
    }
}

#[derive(Debug)]
pub struct Probed {
    pub snapshot: Arc<Snapshot>,
    /// A part the system lacks is no failure and not listed.
    pub failed: Vec<ProbeIssue>,
}

#[must_use = "the handle is the only way to the service"]
pub fn spawn<P>(runtime: &Handle, wake: Wake, probe: P) -> SnapshotHandle
where
    P: Fn() -> (Snapshot, Vec<ProbeIssue>) + Send + Sync + 'static,
{
    let logged = Mutex::new(Vec::new());

    reader::spawn(runtime, wake, "the system's state", move || {
        let (snapshot, issues) = probe();
        let probed = probed(snapshot, issues);

        warn_on_change(&logged, &probed.failed);
        probed
    })
}

fn probed(snapshot: Snapshot, issues: Vec<ProbeIssue>) -> Probed {
    for issue in &issues {
        tracing::debug!("probe {}: {}", issue.probe.as_str(), issue.error);
    }

    Probed {
        snapshot: Arc::new(snapshot),
        failed: issues
            .into_iter()
            .filter(|issue| issue.error.is_failure())
            .collect(),
    }
}

/// Each read after a plan repeats a lasting failure, so the log names a
/// failure only when the set changes. Returns whether it logged.
fn warn_on_change(logged: &Mutex<Vec<ProbeIssue>>, failed: &[ProbeIssue]) -> bool {
    let mut last = logged.lock();

    if last.as_slice() == failed {
        return false;
    }

    for read in failed {
        let reason = read.error.reason().unwrap_or_default();
        tracing::warn!("could not read {}: {reason}", read.probe.as_str());
    }

    *last = failed.to_vec();
    true
}
