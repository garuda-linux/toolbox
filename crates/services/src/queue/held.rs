//! The queue's file while `queue apply` runs in a terminal. The window
//! tries the lock off the frame until the run ends, then reads the file
//! the run settled.

#[cfg(test)]
mod tests;

use core::time::Duration;
use std::path::{Path, PathBuf};

use crossbeam_channel::Receiver;
use tokio::runtime::Handle;
use toolbox_core::{ChangeSet, RestoreError};
use toolbox_state::Snapshot;

use super::file::{applied_elsewhere, read};
use crate::waking::{self, Wake};

/// A run of `queue apply` takes minutes, so a second until the window
/// takes the queue back goes unseen, and the try costs two system calls.
const TRY_EVERY: Duration = Duration::from_secs(1);

/// The file a command holds, and the read of it once the command ended.
#[derive(Debug)]
pub(super) struct Held {
    path: PathBuf,
    runtime: Handle,
    wake: Wake,
    freed: Receiver<(ChangeSet, Vec<RestoreError>)>,
}

impl Held {
    pub(super) fn watch(path: PathBuf, runtime: &Handle, wake: Wake) -> Self {
        let (told, freed) = waking::channel(wake.clone());
        let watched = path.clone();

        drop(runtime.spawn(async move {
            let mut ticks = tokio::time::interval(TRY_EVERY);
            loop {
                ticks.tick().await;
                let tried_path = watched.clone();
                let tried = tokio::task::spawn_blocking(move || read_when_free(&tried_path)).await;

                match tried {
                    Ok(Some(restored)) => {
                        told.send(restored);
                        return;
                    }
                    Ok(None) => {}
                    Err(_stopped) => {
                        tracing::warn!("the watch of the held queue stopped");
                        return;
                    }
                }
            }
        }));

        Self {
            path,
            runtime: runtime.clone(),
            wake,
            freed,
        }
    }

    /// The file as the ended run left it, once.
    pub(super) fn freed(&self) -> Option<(ChangeSet, Vec<RestoreError>)> {
        self.freed.try_recv().ok()
    }

    pub(super) fn path(&self) -> &Path {
        &self.path
    }

    pub(super) fn into_parts(self) -> (PathBuf, Handle, Wake) {
        (self.path, self.runtime, self.wake)
    }
}

/// Read before the system is known, as at start. The guards check the
/// changes against the next snapshot.
fn read_when_free(path: &Path) -> Option<(ChangeSet, Vec<RestoreError>)> {
    (!applied_elsewhere(path)).then(|| read(path, &Snapshot::default()))
}
