//! The system units that stopped with an error, for the check on Home.

#[cfg(test)]
mod tests;

use std::collections::BTreeSet;
use std::path::Path;

use tokio::runtime::Handle;
use toolbox_plan::{UnitName, UnitScope};

use super::lister::{forgetting, loaded};
use super::{ListUnitsRow, SYSTEMD_DESTINATION};
use crate::bus::CallError;
use crate::error::{ProbeError, SourceError, Subject};
use crate::names;

/// What `sd_booted(3)` looks at.
const BOOTED: &str = "/run/systemd/system";

/// systemd's active state of a unit that stopped with an error.
const FAILED: &str = "failed";

/// Answers which system units stopped with an error.
pub trait FailedUnitSource: Send + Sync {
    /// Units of the whole system in the `failed` state, sorted by name.
    /// Blocks until systemd answers.
    ///
    /// # Errors
    ///
    /// [`ProbeError::Unavailable`] where systemd does not run the system.
    /// Where it does, every missing answer is a failure, as services may
    /// have failed unseen.
    fn failed_units(&self) -> Result<Vec<UnitName>, ProbeError>;
}

/// [`FailedUnitSource`] from systemd's manager on the system bus.
#[derive(Clone, Debug)]
pub struct FailedUnits {
    runtime: Handle,
}

impl FailedUnits {
    pub const fn new(runtime: Handle) -> Self {
        Self { runtime }
    }
}

impl FailedUnitSource for FailedUnits {
    fn failed_units(&self) -> Result<Vec<UnitName>, ProbeError> {
        failed_below(Path::new(BOOTED), || {
            self.runtime
                .block_on(forgetting(UnitScope::System, loaded(UnitScope::System)))
        })
    }
}

/// The failed units among those `ask` gets, when the folder `booted` says
/// that systemd runs.
fn failed_below(
    booted: &Path,
    ask: impl FnOnce() -> Result<Vec<ListUnitsRow>, CallError>,
) -> Result<Vec<UnitName>, ProbeError> {
    if !booted.is_dir() {
        return Err(ProbeError::Unavailable);
    }

    let units = ask().map_err(|error| SourceError::Bus {
        what: Subject::Data(SYSTEMD_DESTINATION.to_owned()),
        error,
    })?;

    let failed: BTreeSet<UnitName> = names::valid(
        units
            .iter()
            .filter(|row| row.3 == FAILED)
            .map(|row| row.0.as_str()),
    );

    Ok(failed.into_iter().collect())
}
