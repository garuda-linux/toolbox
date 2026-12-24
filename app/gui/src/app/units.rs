//! What the app does with a click on the Services page: control a unit at
//! once and show its journal. Its service takes the other clicks.

use toolbox_core::features::services::{plan_control, plan_logs};
use toolbox_plan::{Plan, UnitOperation};

use super::App;
use crate::apply::PlanId;
use crate::command::ServiceCommand;
use crate::units::UnitsProblem;

impl App {
    pub(super) fn run_service(&mut self, command: ServiceCommand) {
        match command {
            ServiceCommand::Control {
                scope,
                unit,
                operation,
            } => {
                let run = self.run_for_services(plan_control(operation, scope, unit.clone()));
                let starts = matches!(operation, UnitOperation::Start | UnitOperation::Restart);

                if starts && let Some(run) = run {
                    self.services.units.ask_file(run, scope, unit);
                }
            }
            ServiceCommand::Logs { scope, unit } => {
                self.run_for_services(plan_logs(scope, unit));
            }
            // The service takes these, see `hand_to_services`.
            ServiceCommand::Enable {
                scope: _,
                unit: _,
                on: _,
            }
            | ServiceCommand::Mask {
                scope: _,
                unit: _,
                on: _,
            }
            | ServiceCommand::Refresh(_) => {}
        }
    }

    /// The page says when the Console refused the run.
    fn run_for_services(&mut self, plan: Plan) -> Option<PlanId> {
        let run = self.run_at_once(plan);
        let problem = run.is_none().then_some(UnitsProblem::Busy);

        self.services.units.set_problem(problem);
        run
    }
}
