//! What a run is, so the Console names it and not the queue.

#[cfg(test)]
mod tests;

use toolbox_plan::{Plan, PlannedAction, RootAction, UnitName, UnitOperation, UserAction};

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum RunName {
    Queue,
    /// A plan of a page without a name of its own.
    #[default]
    Changes,
    /// An editor on the copy of a config file of this name.
    Edit {
        file: String,
    },
    /// An operation on one unit.
    Unit {
        operation: UnitOperation,
        unit: UnitName,
    },
    Logs {
        unit: UnitName,
    },
    /// A test, such as ping, that changes nothing.
    Test,
}

impl RunName {
    /// The name of a plan that runs past the queue.
    pub fn of(plan: &Plan) -> Self {
        if !plan.is_empty() && plan.steps().iter().all(|step| is_test(&step.action)) {
            return Self::Test;
        }

        let [step] = plan.steps() else {
            return Self::Changes;
        };

        match &step.action {
            PlannedAction::User(UserAction::EditFile { editor: _, copy }) => Self::Edit {
                file: copy.file_name().to_owned(),
            },
            PlannedAction::Root(RootAction::ControlUnits { operation, units })
            | PlannedAction::User(UserAction::ControlUserUnits { operation, units }) => {
                let mut units = units.iter();
                match (units.next(), units.next()) {
                    (Some(unit), None) => Self::Unit {
                        operation: *operation,
                        unit: unit.clone(),
                    },
                    (_, _) => Self::Changes,
                }
            }
            PlannedAction::User(UserAction::UnitLogs { unit, scope: _ }) => {
                Self::Logs { unit: unit.clone() }
            }
            PlannedAction::User(_) | PlannedAction::Root(_) => Self::Changes,
        }
    }
}

const fn is_test(action: &PlannedAction) -> bool {
    matches!(
        action,
        PlannedAction::User(
            UserAction::Ping {
                host: _,
                count: _,
                timeout: _,
            } | UserAction::Traceroute {
                host: _,
                max_hops: _,
            } | UserAction::GarudaHealth
        )
    )
}
