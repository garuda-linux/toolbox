//! Reads for Home's merge dialog, off the frame. Only when the dialog
//! opens, as a root-only file asks for the password.

#[cfg(test)]
mod tests;

use core::convert::Infallible;
use core::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

use tokio::runtime::Handle;
use toolbox_gui_kit::Loadable;
use toolbox_plan::MergeCopy;
use toolbox_system::{ConfigFileSource, MergePair, read_pair};

use crate::lane::Lane;
use crate::reader::ReadError;
use crate::waking::Wake;

type Landed = Result<Vec<MergePair>, ReadError<Infallible>>;

pub struct MergeReads {
    lane: Lane<Landed>,
    source: Arc<dyn ConfigFileSource>,
}

#[derive(Debug, Default)]
pub struct Merges {
    reads: Option<MergeReads>,
    pairs: Loadable<Vec<MergePair>, ReadError<Infallible>>,
    /// The running read's, so a closed dialog or window leaves no password
    /// prompt.
    cancel: Arc<AtomicBool>,
}

impl core::fmt::Debug for MergeReads {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.debug_struct("MergeReads").finish_non_exhaustive()
    }
}

impl Drop for Merges {
    fn drop(&mut self) {
        self.stop();
    }
}

impl MergeReads {
    #[must_use = "nothing is read until the dialog opens"]
    pub fn new(runtime: Handle, wake: Wake, source: Arc<dyn ConfigFileSource>) -> Self {
        Self {
            lane: Lane::new(runtime, wake),
            source,
        }
    }
}

impl Merges {
    pub fn set_reads(&mut self, reads: MergeReads) {
        self.reads = Some(reads);
    }

    pub const fn pairs(&self) -> &Loadable<Vec<MergePair>, ReadError<Infallible>> {
        &self.pairs
    }

    /// For tests, which read nothing.
    #[cfg(any(test, feature = "testing"))]
    pub fn set_pairs(&mut self, pairs: Vec<MergePair>) {
        self.pairs = Loadable::Loaded(Arc::new(pairs));
    }

    pub fn read(&mut self, copies: Vec<MergeCopy>) {
        let Some(reads) = &self.reads else {
            return;
        };

        self.stop();
        self.cancel = Arc::default();
        self.pairs.start_loading();

        let source = Arc::clone(&reads.source);
        let cancel = Arc::clone(&self.cancel);
        reads.lane.blocking(
            (),
            move || {
                copies
                    .iter()
                    .map(|copy| read_pair(source.as_ref(), copy, &cancel))
                    .collect()
            },
            |result| {
                result.map_err(|error| {
                    tracing::warn!("the files to merge were not read: {error}");

                    ReadError::Stopped
                })
            },
        );
    }

    pub fn stop(&self) {
        self.cancel.store(true, Ordering::Relaxed);
    }

    pub fn take(&mut self) {
        let Some(landed) = self
            .reads
            .as_ref()
            .and_then(|reads| reads.lane.last_landed())
        else {
            return;
        };

        self.pairs.finish(landed);
    }
}
