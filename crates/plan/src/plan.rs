//! An ordered list of actions and how it splits between the app and the
//! helper.

#[cfg(test)]
mod tests;

use std::fmt;

use serde::{Deserialize, Serialize};

use crate::procedure::Invocation;
use crate::{Area, PackageName, Questions, RootAction, TargetList, Upgrader, UserAction};

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct StepId(u32);

impl StepId {
    pub const fn new(value: u32) -> Self {
        Self(value)
    }
}

impl fmt::Display for StepId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.fmt(f)
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Step<A> {
    pub id: StepId,
    pub action: A,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PlannedAction {
    Root(RootAction),
    User(UserAction),
}

impl PlannedAction {
    /// Which part of the system the step changes.
    pub const fn area(&self) -> Area {
        match self {
            Self::Root(action) => action.area(),
            Self::User(action) => action.area(),
        }
    }

    /// What the step does in a few words, for the command line.
    pub const fn label(&self) -> &'static str {
        match self {
            Self::Root(action) => action.label(),
            Self::User(action) => action.label(),
        }
    }

    /// The packages the step installs by name. Pacman lists each as
    /// installed before its install script ran, so a cancelled step can
    /// leave their setup incomplete. An upgrade names none, as only the
    /// run shows them.
    pub const fn installs(&self) -> Option<&TargetList<PackageName>> {
        match self {
            Self::Root(
                RootAction::InstallPackages { packages }
                | RootAction::InstallDependencies { packages }
                | RootAction::InstallBuilt {
                    run: _,
                    packages,
                    reason: _,
                },
            )
            | Self::User(UserAction::InstallAur { packages }) => Some(packages),
            Self::Root(_) | Self::User(_) => None,
        }
    }

    /// The command that installs the packages of [`Self::installs`] once
    /// more, with their install scripts, for a terminal.
    pub fn reinstall_command(&self) -> Option<String> {
        let packages = self.installs()?;
        let program = match self {
            Self::Root(
                RootAction::InstallPackages { packages: _ }
                | RootAction::InstallDependencies { packages: _ },
            ) => "sudo pacman",
            Self::Root(_) | Self::User(_) => "paru",
        };

        Some(
            [program, "-S"]
                .into_iter()
                .chain(packages.iter().map(PackageName::as_str))
                .collect::<Vec<_>>()
                .join(" "),
        )
    }

    /// The step's command lines as `queue show` prints them: the text of
    /// each part of the procedure the runner executes, in order.
    pub fn command_lines(&self) -> Vec<String> {
        match self {
            Self::Root(action) => action.procedure().iter().map(ToString::to_string).collect(),
            Self::User(action) => action.procedure().iter().map(ToString::to_string).collect(),
        }
    }

    /// The commands of the step's procedure in order, without the notes
    /// `command_lines` adds after `#`: the Console shows these.
    pub fn commands(&self) -> Vec<String> {
        match self {
            Self::Root(action) => action.procedure().iter().map(Invocation::command).collect(),
            Self::User(action) => action.procedure().iter().map(Invocation::command).collect(),
        }
    }
}

/// A run of steps that execute in the same place: one helper run for root
/// steps, the app's runner for user steps.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Segment {
    Root(Vec<Step<RootAction>>),
    User(Vec<Step<UserAction>>),
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Plan {
    steps: Vec<Step<PlannedAction>>,
}

impl Plan {
    #[must_use = "a plan does nothing until it is run"]
    pub fn new(actions: impl IntoIterator<Item = PlannedAction>) -> Self {
        let steps = (1_u32..)
            .zip(actions)
            .map(|(id, action)| Step {
                id: StepId(id),
                action,
            })
            .collect();

        Self { steps }
    }

    #[must_use = "a plan does nothing until it is run"]
    pub fn root(action: RootAction) -> Self {
        Self::new([PlannedAction::Root(action)])
    }

    #[must_use = "a plan does nothing until it is run"]
    pub fn user(action: UserAction) -> Self {
        Self::new([PlannedAction::User(action)])
    }

    /// The plan for a caller nobody answers: garuda-update answers pacman's
    /// questions itself, also inside a repair script.
    #[must_use = "a plan does nothing until it is run"]
    pub fn unattended(mut self) -> Self {
        for step in &mut self.steps {
            match &mut step.action {
                PlannedAction::Root(RootAction::UpgradeSystem { upgrader })
                    if *upgrader == Upgrader::GarudaUpdate =>
                {
                    *upgrader = Upgrader::GarudaUpdateUnattended;
                }
                PlannedAction::Root(RootAction::GarudaUpdateRemote {
                    action: _,
                    questions,
                }) => *questions = Questions::Answered,
                PlannedAction::Root(_) | PlannedAction::User(_) => {}
            }
        }

        self
    }

    pub fn steps(&self) -> &[Step<PlannedAction>] {
        &self.steps
    }

    /// Whether a step may leave the system half changed, so nothing else
    /// may change it meanwhile and no shutdown may cut in.
    pub fn changes_system(&self) -> bool {
        self.steps.iter().any(|step| match &step.action {
            PlannedAction::Root(_) => true,
            PlannedAction::User(action) => action.changes_system(),
        })
    }

    pub const fn is_empty(&self) -> bool {
        self.steps.is_empty()
    }

    /// The plan without the steps in `done`, the others keeping their ids,
    /// so a second try reports under the same numbers.
    #[must_use = "a plan does nothing until it is run"]
    pub fn without(mut self, done: &[StepId]) -> Self {
        self.steps.retain(|step| !done.contains(&step.id));
        self
    }

    /// The steps grouped into consecutive runs of the same kind, in order.
    /// Each root segment costs one helper start (and at most one password).
    /// Takes the plan: an action may hold a whole config file.
    pub fn into_segments(self) -> Vec<Segment> {
        let mut segments: Vec<Segment> = Vec::new();

        for Step { id, action } in self.steps {
            match (action, segments.last_mut()) {
                (PlannedAction::Root(action), Some(Segment::Root(steps))) => {
                    steps.push(Step { id, action });
                }
                (PlannedAction::User(action), Some(Segment::User(steps))) => {
                    steps.push(Step { id, action });
                }
                (PlannedAction::Root(action), _) => {
                    segments.push(Segment::Root(vec![Step { id, action }]));
                }
                (PlannedAction::User(action), _) => {
                    segments.push(Segment::User(vec![Step { id, action }]));
                }
            }
        }

        segments
    }
}
