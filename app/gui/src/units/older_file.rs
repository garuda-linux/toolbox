//! Whether systemd still uses an older file of the unit a click starts,
//! asked beside the run, which never waits for the answer.

use std::fmt;
use std::sync::Arc;

use tokio::runtime::Handle;
use toolbox_plan::{UnitName, UnitScope};
use toolbox_system::systemd::UnitLister;

use crate::apply::PlanId;
use crate::lane::Lane;
use crate::waking::Wake;

/// The file of the unit that the plan `run` starts changed since systemd
/// read it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct OlderFile {
    pub run: PlanId,
    pub scope: UnitScope,
}

pub(super) struct UnitFiles {
    lister: Arc<dyn UnitLister>,
    asked: Lane<Option<OlderFile>>,
}

impl fmt::Debug for UnitFiles {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("UnitFiles").finish_non_exhaustive()
    }
}

impl UnitFiles {
    pub(super) fn new(runtime: Handle, wake: Wake, lister: Arc<dyn UnitLister>) -> Self {
        Self {
            lister,
            asked: Lane::new(runtime, wake),
        }
    }

    pub(super) fn ask(&self, run: PlanId, scope: UnitScope, unit: UnitName) {
        let changed = self.lister.changed_on_disk(scope, unit);
        self.asked.future((), changed, move |changed| {
            changed.unwrap_or(false).then_some(OlderFile { run, scope })
        });
    }

    pub(super) fn older(&self) -> Option<OlderFile> {
        self.asked.last_landed().flatten()
    }
}
