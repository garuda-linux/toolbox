//! The system's state as a command reads it.

use toolbox_services::catalogs::Catalogs;
use toolbox_state::Snapshot;
use toolbox_system::{Sources, probe_snapshot};

pub fn snapshot(catalogs: &Catalogs) -> Snapshot {
    probed(&Sources::system().with_config_edits(catalogs.config_edits()))
}

/// The system without the toggle catalogs.
pub fn system() -> Snapshot {
    probed(&Sources::system())
}

/// A command says only that a part could not be read, so the log keeps why.
fn probed(sources: &Sources) -> Snapshot {
    let (snapshot, issues) = probe_snapshot(sources);
    for issue in &issues {
        if let Some(reason) = issue.error.reason() {
            tracing::warn!("could not read {}: {reason}", issue.probe.as_str());
        }
    }

    snapshot
}
