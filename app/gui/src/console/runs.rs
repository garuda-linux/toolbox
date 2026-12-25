//! What runs and how it ended: the names of the plans on their way and
//! of the one the Console shows.

use std::collections::BTreeMap;

use toolbox_core::features::console::ending::Ending;
use toolbox_core::features::console::run::RunName;
use toolbox_plan::protocol::Mode;
use toolbox_plan::{Plan, PlannedAction, StepId, UnitName, UnitOperation, UnitScope};

use super::{Console, Status, StepRow, StepState};
use crate::apply::{PlanId, Problem};
use crate::units::older_file::OlderFile;

#[derive(Debug, Default)]
struct Sent {
    name: RunName,
    changes_system: bool,
    /// Whose unit a run on one unit is about.
    scope: Option<UnitScope>,
    /// Every step that installs packages by name.
    installs: BTreeMap<StepId, PlannedAction>,
    /// The scope of a started unit whose older file systemd still uses.
    older_file: Option<UnitScope>,
}

#[derive(Debug, Default)]
pub(super) struct Runs {
    /// The id of the last plan sent, so the next one gets a new one.
    last: PlanId,
    /// Those that have not started, as two may be on their way at once.
    sent: BTreeMap<PlanId, Sent>,
    shown: Sent,
    shown_id: PlanId,
    /// The shown run was stopped before the step it had come to, as while
    /// its password dialog was open.
    pub(super) stopped_early: bool,
}

impl Runs {
    pub fn sent(&mut self, name: RunName, plan: &Plan) -> PlanId {
        let sent = Sent {
            name,
            changes_system: plan.changes_system(),
            scope: plan.steps().first().map(|step| match step.action {
                PlannedAction::Root(_) => UnitScope::System,
                PlannedAction::User(_) => UnitScope::User,
            }),
            installs: plan
                .steps()
                .iter()
                .filter(|step| step.action.installs().is_some())
                .map(|step| (step.id, step.action.clone()))
                .collect(),
            older_file: None,
        };

        self.last = self.last.next();
        self.sent.insert(self.last, sent);
        self.last
    }

    pub fn started(&mut self, id: PlanId) {
        self.stopped_early = false;
        self.shown_id = id;
        self.shown = self.sent.remove(&id).unwrap_or_else(|| Sent {
            changes_system: true,
            ..Sent::default()
        });
    }

    pub fn refused(&mut self, id: PlanId) {
        self.sent.remove(&id);
    }
}

impl Console {
    /// What runs, or ran last.
    pub const fn run_name(&self) -> &RunName {
        &self.runs.shown.name
    }

    pub const fn run_id(&self) -> PlanId {
        self.runs.shown_id
    }

    /// Whether the queue waits for a read of the system to learn what the
    /// run did. An editor on a copy leaves nothing to read.
    pub const fn changes_system(&self) -> bool {
        self.runs.shown.changes_system
    }

    /// A stop leaves the password dialog open, so a dialog closed after it is
    /// the end of the stop and no problem.
    pub(super) fn take_problem(&mut self, problem: Problem, stopped: bool) {
        if stopped && matches!(&problem, Problem::Refused(refusal) if refusal.not_authorized()) {
            self.runs.stopped_early = true;
        } else {
            self.problem = Some(problem);
        }
    }

    /// The run ended as it was stopped, not on a failed step.
    pub fn cancelled(&self) -> bool {
        self.status == Status::Failed
            && self
                .steps
                .iter()
                .any(|row| row.state == StepState::Cancelled)
    }

    /// The run was stopped in a step or before one, and none had failed.
    pub fn stopped(&self) -> bool {
        let failed = |row: &StepRow| matches!(row.state, StepState::Failed(_));

        self.status == Status::Failed
            && (self.runs.stopped_early || self.cancelled())
            && !self.steps.iter().any(failed)
    }

    /// The run was stopped before any step of it started.
    pub fn never_started(&self) -> bool {
        self.status == Status::Failed
            && self.runs.stopped_early
            && self.steps.iter().all(|row| row.state == StepState::NotRun)
    }

    /// The answer may come before the run starts or after it ended.
    pub fn set_older_file(&mut self, older: OlderFile) {
        let run = if older.run == self.runs.shown_id {
            Some(&mut self.runs.shown)
        } else {
            self.runs.sent.get_mut(&older.run)
        };

        if let Some(run) = run {
            run.older_file = Some(older.scope);
        }
    }

    /// The unit of the shown run while systemd still uses its older file.
    pub fn older_file(&self) -> Option<(&UnitName, UnitScope)> {
        let RunName::Unit { operation: _, unit } = self.run_name() else {
            return None;
        };

        let scope = self.runs.shown.older_file?;
        (self.status != Status::Idle).then_some((unit, scope))
    }

    /// The install the user stopped.
    pub fn cut_off(&self) -> Option<&PlannedAction> {
        self.steps
            .iter()
            .filter(|row| row.state == StepState::Cancelled)
            .find_map(|row| self.runs.shown.installs.get(&row.id))
    }

    pub fn any_succeeded(&self) -> bool {
        self.steps
            .iter()
            .any(|row| row.state == StepState::Succeeded)
    }

    /// The unit whose start failed and its scope, as its log says why.
    pub fn failed_unit(&self) -> Option<(&UnitName, UnitScope)> {
        let RunName::Unit { operation, unit } = self.run_name() else {
            return None;
        };

        let failed = |row: &StepRow| matches!(row.state, StepState::Failed(_));
        (*operation != UnitOperation::Stop && self.steps.iter().any(failed))
            .then_some((unit, self.runs.shown.scope?))
    }

    pub fn ending(&self, mode: Mode) -> Ending {
        let count = |wanted: StepState| self.steps.iter().filter(|row| row.state == wanted).count();
        Ending::of(mode, count(StepState::Succeeded), count(StepState::Skipped))
    }
}
