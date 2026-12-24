//! Files other programs write, watched by their folders.

use core::time::Duration;
use std::path::{Path, PathBuf};

use notify::{RecommendedWatcher, RecursiveMode, Watcher as _};
use tokio::sync::mpsc::{Receiver, Sender};

/// Sends `signal` after each write of a file `wanted` names. The folders are
/// watched, not the files: shadow and most editors put a new file in the
/// place of the old one. A folder that cannot be watched, as on a system
/// without GRUB, leaves the others watched. `None` when none can be.
pub fn watch(
    folders: impl IntoIterator<Item = PathBuf>,
    wanted: impl Fn(&Path) -> bool + Send + 'static,
    signal: Sender<()>,
) -> Option<RecommendedWatcher> {
    let handler = move |event: notify::Result<notify::Event>| {
        // Reads are skipped, or the app's own read would start the next.
        if let Ok(event) = event
            && !event.kind.is_access()
            && event.paths.iter().any(|path| wanted(path))
        {
            // A full channel means a read is due anyway.
            signal.try_send(()).ok();
        }
    };

    let mut watcher = notify::recommended_watcher(handler)
        .inspect_err(|error| tracing::info!("cannot watch files: {error}"))
        .ok()?;

    let mut any = false;
    for folder in folders {
        match watcher.watch(&folder, RecursiveMode::NonRecursive) {
            Ok(()) => any = true,
            Err(error) => tracing::info!("cannot watch {}: {error}", folder.display()),
        }
    }

    any.then_some(watcher)
}

/// Waits until a burst of writes is over and drops its signals.
pub async fn settle(changes: &mut Receiver<()>, wait: Duration) {
    tokio::time::sleep(wait).await;
    while changes.try_recv().is_ok() {}
}
