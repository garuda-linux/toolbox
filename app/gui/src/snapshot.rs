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
use toolbox_system::{Probe, ProbeError, ProbeIssue};

use crate::reader::{self, ReadError, ReaderHandle};
use crate::waking::Wake;

pub type Reading = Loadable<Probed, ReadError<Infallible>>;

pub type SnapshotHandle = ReaderHandle<Probed, Infallible>;

#[derive(Debug)]
pub struct Probed {
    pub snapshot: Arc<Snapshot>,
    /// A part the system lacks is no failure and not listed.
    pub failed: Vec<FailedRead>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FailedRead {
    pub probe: Probe,
    pub error: ProbeError,
}

#[must_use = "the handle is the only way to the service"]
pub fn spawn<P>(runtime: &Handle, wake: Wake, probe: P) -> SnapshotHandle
where
    P: Fn() -> (Snapshot, Vec<ProbeIssue>) + Send + Sync + 'static,
{
    let logged = Mutex::new(Vec::new());

    reader::spawn(runtime, wake, "the system's state", move || {
        let (snapshot, issues) = probe();
        let probed = probed(snapshot, &issues);

        warn_on_change(&logged, &probed.failed);
        probed
    })
}

fn probed(snapshot: Snapshot, issues: &[ProbeIssue]) -> Probed {
    for issue in issues {
        tracing::debug!("probe {}: {}", issue.probe.as_str(), issue.error);
    }

    Probed {
        snapshot: Arc::new(snapshot),
        failed: issues
            .iter()
            .filter(|issue| issue.error.is_failure())
            .map(|issue| FailedRead {
                probe: issue.probe,
                error: issue.error.clone(),
            })
            .collect(),
    }
}

/// Each read after a plan repeats a lasting failure, so the log names a
/// failure only when the set changes. Returns whether it logged.
fn warn_on_change(logged: &Mutex<Vec<FailedRead>>, failed: &[FailedRead]) -> bool {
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
