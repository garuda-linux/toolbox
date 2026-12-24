#[cfg(test)]
mod tests;

use super::{PacmanLog, open_log, tail_text, unreadable};
use crate::error::ProbeError;

/// The history of one package shows what fits in this many of its newest.
const RECENT_BYTES: u64 = 4 * 1024 * 1024;

pub trait RecentLogSource: Send + Sync {
    /// # Errors
    ///
    /// [`ProbeError::Unavailable`] when the log is missing or not readable
    /// for the user, a failed [`ProbeError`] when reading it breaks off.
    fn recent(&self) -> Result<String, ProbeError>;
}

impl RecentLogSource for PacmanLog {
    fn recent(&self) -> Result<String, ProbeError> {
        let mut file = open_log(&self.path)?;

        tail_text(&mut file, RECENT_BYTES).map_err(|error| unreadable(&self.path, error))
    }
}
