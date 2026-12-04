//! The Services page's clicks that need no Console: a unit's boot and
//! mask state, which wait in the queue, and a new list. A control and the
//! journal run at once, which App does. Also the lists that came in.

#[cfg(test)]
mod tests;

use toolbox_core::ChangeSet;
use toolbox_core::features::PlanEnd;
use toolbox_core::features::services::{self, UnitWish};
use toolbox_plan::UnitScope;
use toolbox_state::Snapshot;

use super::{Units, UnitsHandle};
use crate::command::{AppCommand, ServiceCommand};
use crate::page::PageId;
use crate::page_service::{Handled, PageService, dismissed};
use crate::refused::queue;

impl PageService for Units {
    fn dismiss_refusal(&mut self, page: PageId) -> bool {
        dismissed(page, PageId::Services, || self.set_problem(None))
    }

    /// The lists that came in since the last frame. The Network page
    /// shows the system's services too.
    fn take(&mut self, page: PageId, _snapshot: &Snapshot) -> Vec<AppCommand> {
        if matches!(page, PageId::Services | PageId::Network) {
            self.open();
        }

        if let Some(lists) = self.handle.as_mut().and_then(UnitsHandle::changed) {
            self.lists = lists;
        }

        Vec::new()
    }

    /// systemd's signals report the change too, this covers a bus that
    /// dropped them.
    fn plan_finished(&mut self, _end: PlanEnd) -> Vec<AppCommand> {
        self.refresh(UnitScope::System);
        self.refresh(UnitScope::User);
        Vec::new()
    }

    fn handle(
        &mut self,
        command: &AppCommand,
        changes: &ChangeSet,
        snapshot: &Snapshot,
    ) -> Handled {
        let AppCommand::Service(command) = command else {
            return Handled::Passed;
        };

        let (scope, unit, wish) = match command {
            ServiceCommand::Enable { scope, unit, on } => (scope, unit, UnitWish::AtBoot(*on)),
            ServiceCommand::Mask { scope, unit, on } => (scope, unit, UnitWish::Masked(*on)),
            ServiceCommand::Refresh(scope) => {
                self.refresh(*scope);
                return Handled::taken();
            }
            ServiceCommand::Control {
                scope: _,
                unit: _,
                operation: _,
            }
            | ServiceCommand::Logs { scope: _, unit: _ } => return Handled::Passed,
        };

        queue(changes, |changes| {
            services::queue(changes, *scope, unit.clone(), wish, snapshot);
        })
    }
}
