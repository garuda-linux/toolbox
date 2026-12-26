//! The task that writes every change of the queue, one after the other.

use std::path::Path;
use std::sync::Arc;

use crossbeam_channel::Receiver;
use parking_lot::Mutex;
use tokio::runtime::Handle;
use tokio::sync::watch;

use super::disk::Disk;
use super::{Kept, Locked, Numbered, TRY_EVERY};
use crate::queue::NotKeptError;
use crate::waking::{self, Wake};

pub(super) fn start(
    numbered: Numbered,
    path: &Path,
    runtime: &Handle,
    wake: Wake,
    disk: &Arc<Mutex<Disk>>,
) -> (watch::Sender<Numbered>, Receiver<NotKeptError>) {
    let (newest, mut latest) = watch::channel(numbered);
    latest.mark_unchanged();
    let (failed, told) = waking::channel(wake.clone());
    let path = path.to_path_buf();
    let disk = Arc::clone(disk);

    drop(runtime.spawn(async move {
        let mut waits = false;

        loop {
            let changed = latest.changed();
            let open = if waits {
                tokio::time::timeout(TRY_EVERY, changed)
                    .await
                    .map_or(true, |changed| changed.is_ok())
            } else {
                changed.await.is_ok()
            };

            if !open {
                return;
            }

            let (number, queued) = latest.borrow_and_update().clone();
            let target = path.clone();
            let disk = Arc::clone(&disk);
            let writing = move || {
                let mut disk = disk.lock();
                let kept = disk.keep(&target, number, &queued, Locked::Yield);
                (kept, disk.has_found())
            };

            match tokio::task::spawn_blocking(writing).await {
                Ok((kept, found)) => {
                    waits = matches!(kept, Ok(Kept::Waits));
                    if let Err(failure) = kept {
                        tracing::warn!("{failure}");
                        failed.send(failure);
                    }

                    if found {
                        wake.wake();
                    }
                }
                Err(_stopped) => {
                    tracing::warn!("the queue writer stopped");
                    failed.send(stopped(&path));
                    return;
                }
            }
        }
    }));

    (newest, told)
}

pub(super) fn stopped(path: &Path) -> NotKeptError {
    NotKeptError {
        path: path.to_path_buf(),
        error: std::io::Error::other("the queue writer stopped"),
    }
}
