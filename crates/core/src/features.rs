pub mod boot;
pub mod bootrepair;
pub mod configs;
pub mod console;
pub mod discover;
mod guard;
pub mod kernels;
pub mod live;
pub mod locales;
pub mod maintenance;
pub mod merges;
pub mod missing;
pub mod network;
pub mod packages;
pub mod recent;
mod refusal_text;
mod rejected;
pub mod search;
pub mod services;
pub mod status;
#[cfg(test)]
mod tests;
pub mod together;
pub mod toggles;
pub mod tweaks;
pub mod users;

use std::collections::BTreeSet;

use strum::IntoEnumIterator as _;
use toolbox_plan::{PackageName, Reason};

pub use self::guard::{Guard, GuardHold, ReadPart, ReadState, ReadStates};
pub use self::refusal_text::{RefusalText, Refused, protection_text_id};
pub use self::rejected::{Rejected, Why};
use self::rejected::{reject, reject_refused};
use crate::domains::waiting_orders;
use crate::{ChangeSet, Snapshot};

/// What a [`Guard`] runs: the changes it dropped, or `None` while the snapshot
/// lacks the part it checks against.
pub(crate) type Recheck = fn(&mut ChangeSet, &Snapshot) -> Option<Vec<Rejected>>;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Refusal {
    /// A guard has not checked a restored change of its domains yet.
    GuardsWaiting { guard: Guard },
    /// A queued AUR build has no build order yet, so the plan cannot be made.
    OrderWaits { names: Vec<PackageName> },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PlanEnd {
    Succeeded,
    Failed,
    /// The user stopped it and no step had failed.
    Stopped,
}

impl PlanEnd {
    pub const fn of(succeeded: bool) -> Self {
        if succeeded {
            Self::Succeeded
        } else {
            Self::Failed
        }
    }
}

/// The rule a typed value breaks, without the parts no text shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq, strum::IntoStaticStr, strum::EnumIter)]
#[strum(serialize_all = "kebab-case")]
pub enum ReasonCode {
    Empty,
    TooLong,
    InvalidStart,
    InvalidCharacter,
    InvalidPath,
    WrongType,
    Invalid,
}

/// The guards a queue has not met yet. Its changes came from disk, a command or
/// another window without a check, so each guard runs once, with the first
/// snapshot that holds what it checks against.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Unchecked {
    waiting: BTreeSet<Guard>,
}

impl Unchecked {
    pub fn all() -> Self {
        Self {
            waiting: Guard::iter().collect(),
        }
    }

    /// The guards that have not run yet, in the order they run.
    pub fn waiting(&self) -> impl Iterator<Item = Guard> + '_ {
        self.waiting.iter().copied()
    }

    /// Whether `guard` has not run yet.
    fn waits(&self, guard: Guard) -> bool {
        self.waiting.contains(&guard)
    }

    /// # Errors
    ///
    /// [`Refusal::GuardsWaiting`] while a guard that has not run yet may
    /// still drop a change `changes` holds. A plan made then could run
    /// what the page refuses.
    pub fn ready(&self, changes: &ChangeSet) -> Result<(), Refusal> {
        self.holding(changes)
            .next()
            .map_or(Ok(()), |guard| Err(Refusal::GuardsWaiting { guard }))
    }

    /// The guards that have not run yet and may still drop a change
    /// `changes` holds, in the order they run, so a caller reads every
    /// part they wait for at once.
    pub fn holding<'a>(&'a self, changes: &'a ChangeSet) -> impl Iterator<Item = Guard> + 'a {
        self.waiting()
            .filter(|guard| guard.domains().iter().any(|domain| changes.holds(domain)))
    }

    /// Runs the waiting guards `snapshot` has the parts for. Returns the
    /// changes they dropped, each with a line in the log.
    pub fn recheck(&mut self, changes: &mut ChangeSet, snapshot: &Snapshot) -> Vec<Rejected> {
        let mut dropped = Vec::new();

        for guard in Guard::iter() {
            if !self.waits(guard) {
                continue;
            }

            if let Some(rejected) = guard.recheck()(changes, snapshot) {
                self.waiting.remove(&guard);
                dropped.extend(rejected);
            }
        }

        dropped
    }

    /// Runs the guards of what another program may delete at any time while
    /// a change of it waits: an account, a group or the unit file of a
    /// service. After a failed read of the accounts theirs wait again, so
    /// the changes they met before are held until a good one.
    pub fn recheck_deletable(
        &mut self,
        changes: &mut ChangeSet,
        snapshot: &Snapshot,
    ) -> Vec<Rejected> {
        let mut again = Self {
            waiting: [Guard::Users, Guard::Memberships, Guard::Services].into(),
        };

        let dropped = again.recheck(changes, snapshot);

        if users::read_state(snapshot) == ReadState::Failed {
            self.waiting.append(&mut again.waiting);
        }

        dropped
    }
}

impl ReasonCode {
    pub const fn of(reason: Reason) -> Self {
        match reason {
            Reason::Empty => Self::Empty,
            Reason::TooLong { max: _ } => Self::TooLong,
            Reason::InvalidStart(_) => Self::InvalidStart,
            Reason::InvalidCharacter(_) => Self::InvalidCharacter,
            Reason::InvalidComponent => Self::InvalidPath,
            Reason::WrongFileType => Self::WrongType,
            Reason::UnknownUnitType | Reason::UnknownDevice => Self::Invalid,
        }
    }

    pub fn code(self) -> &'static str {
        self.into()
    }
}

/// Whether a plan of `changes` may be made now.
///
/// # Errors
///
/// [`Refusal`] while a guard waits, or while a queued AUR build has no
/// build order yet. A plan that left such a change out would lie.
pub fn may_plan(unchecked: &Unchecked, changes: &ChangeSet) -> Result<(), Refusal> {
    unchecked.ready(changes)?;

    let names = waiting_orders(changes);
    if names.is_empty() {
        Ok(())
    } else {
        Err(Refusal::OrderWaits { names })
    }
}
