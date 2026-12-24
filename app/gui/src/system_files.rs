//! Tells when `/etc/passwd`, `/etc/group` or `/etc/default/grub` changed, so
//! an account or a boot option another program changes shows without a Read
//! again, like a unit does.

#[cfg(test)]
mod tests;

use core::time::Duration;
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use notify::RecommendedWatcher;
use tokio::runtime::Handle;
use tokio::sync::{mpsc, watch};
use toolbox_plan::GRUB_DEFAULTS;
use toolbox_plan::procedure::{GROUP, PASSWD};

use crate::file_watch;
use crate::spawn::spawn_logged;
use crate::waking::Wake;

/// useradd and userdel write both files in a row. One read after they
/// settle is enough.
const SETTLE: Duration = Duration::from_millis(300);

/// Files of the probed snapshot that other programs write too.
const FILES: [&str; 3] = [PASSWD, GROUP, GRUB_DEFAULTS];

/// Watches [`FILES`] below `root`. The receiver changes once per
/// burst of writes. It never does where the files cannot be watched.
pub fn spawn(runtime: &Handle, wake: Wake, root: &Path) -> watch::Receiver<()> {
    let (sender, receiver) = watch::channel(());
    let (signal, changes) = mpsc::channel(1);

    if let Some(watcher) = watcher(root, signal) {
        spawn_logged(
            runtime,
            "system files",
            tell(watcher, changes, sender, wake),
        );
    }

    receiver
}

/// `_watcher` is kept alive for as long as the task runs.
async fn tell(
    _watcher: RecommendedWatcher,
    mut changes: mpsc::Receiver<()>,
    sender: watch::Sender<()>,
    wake: Wake,
) {
    while changes.recv().await.is_some() {
        file_watch::settle(&mut changes, SETTLE).await;

        // An error means the app is gone.
        if sender.send(()).is_err() {
            return;
        }

        wake.wake();
    }
}

fn watcher(root: &Path, signal: mpsc::Sender<()>) -> Option<RecommendedWatcher> {
    let files = FILES.map(|file| root.join(file));
    let folders: BTreeSet<PathBuf> = files
        .iter()
        .filter_map(|file| file.parent())
        .map(Path::to_owned)
        .collect();

    file_watch::watch(
        folders,
        move |path| files.iter().any(|file| file == path),
        signal,
    )
}
