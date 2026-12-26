//! The Services page's clicks: a unit's boot and mask state, which wait in
//! the queue, and a new list. A control and the journal run at once, unless
//! the unit refuses the control now. Also the lists that came in.

#[cfg(test)]
mod tests;

use toolbox_core::ChangeSet;
use toolbox_core::features::PlanEnd;
use toolbox_core::features::services::{
    self, UnitNow, UnitWish, WishRefusal, plan_control, plan_logs,
};
use toolbox_plan::{Plan, UnitName, UnitOperation, UnitScope};
use toolbox_services::queue::clicked::on_copy;
use toolbox_state::Snapshot;
use toolbox_state::services::UnitInfo;

use super::{Units, UnitsHandle, UnitsProblem};
use crate::command::{AppCommand, ServiceCommand};
use crate::page::PageId;
use crate::page_service::{Answer, Handled, Owner, PageService, PlanOwner, Run};
use crate::refused::AnySlot;

impl PageService for Units {
    fn refusal_slot(&mut self) -> Option<(PageId, &mut dyn AnySlot)> {
        Some((PageId::Services, &mut self.problem))
    }

    /// The lists that came in since the last frame. The Network page
    /// shows the system's services too.
    fn take(&mut self, page: PageId, _snapshot: &Snapshot) -> Vec<AppCommand> {
        if let Some(handle) = &self.handle {
            let on_page = matches!(page, PageId::Services | PageId::Network);
            handle.show(on_page || self.searched);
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
        let AppCommand::Service(service) = command else {
            return Handled::Passed;
        };

        let (scope, unit, wish) = match service {
            ServiceCommand::Enable { scope, unit, on } => (scope, unit, UnitWish::AtBoot(*on)),
            ServiceCommand::Mask { scope, unit, on } => (scope, unit, UnitWish::Masked(*on)),
            ServiceCommand::Refresh(scope) => {
                self.refresh(*scope);
                return Handled::taken();
            }
            ServiceCommand::Control {
                scope,
                unit,
                operation,
            } => return self.control(*scope, unit, *operation),
            ServiceCommand::Logs { scope, unit } => {
                return self.run_now(plan_logs(*scope, unit.clone()));
            }
        };

        let Some(now) = self
            .listed(*scope, unit)
            .map(|listed| UnitNow::of(listed, *scope))
        else {
            self.problem
                .refuse(UnitsProblem::NotListed(unit.clone()), command.clone());
            return Handled::taken();
        };

        let (edit, queued) = on_copy(changes, |changes| {
            services::queue(changes, now, wish, snapshot)
        });

        match queued {
            Ok(()) => {
                self.set_problem(None);
                Handled::edit(edit)
            }
            Err(refusal) => {
                let problem = match refusal {
                    WishRefusal::Unit(refusal) => UnitsProblem::Refused(refusal),
                    WishRefusal::Package(refused) => UnitsProblem::Package(refused),
                };

                self.problem.refuse(problem, command.clone());
                Handled::taken()
            }
        }
    }
}

impl PlanOwner for Units {
    /// App tells [`Units::run_started`] instead, which needs the plan's id.
    fn plan_started(&mut self) -> Vec<AppCommand> {
        Vec::new()
    }

    fn plan_refused(&mut self) -> Vec<AppCommand> {
        self.set_problem(Some(UnitsProblem::Busy));
        Vec::new()
    }
}

impl Units {
    fn listed(&self, scope: UnitScope, unit: &UnitName) -> Option<&UnitInfo> {
        self.get(scope)
            .latest()?
            .iter()
            .find(|listed| listed.name == *unit)
    }

    /// A control runs at once, past the queue, so the mask systemd has now
    /// judges it, as on the command line.
    fn control(&mut self, scope: UnitScope, unit: &UnitName, operation: UnitOperation) -> Handled {
        let refusal = self.listed(scope, unit).and_then(|listed| {
            let mask = listed.file_state.mask();
            services::control_refusal(operation, listed.active, mask, listed.reload)
        });

        if let Some(refusal) = refusal {
            self.set_problem(Some(UnitsProblem::Refused(refusal)));
            return Handled::taken();
        }

        let handled = self.run_now(plan_control(operation, scope, unit.clone()));
        self.starting = matches!(operation, UnitOperation::Start | UnitOperation::Restart)
            .then(|| (scope, unit.clone()));

        handled
    }

    fn run_now(&mut self, plan: Plan) -> Handled {
        self.set_problem(None);
        self.starting = None;
        Handled::answer(Answer::Run(Run::in_console(plan, Owner::Units)))
    }
}
