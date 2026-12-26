//! What a queue asks about before it is applied. The page asks before it
//! queues such a change, but one may also come from the saved file, from a
//! command or from another window.

use toolbox_plan::{Plan, Toggle, UnitName};

use super::wish::{UnitWish, wish_asks_first};
use crate::domains::{SystemUnitMasks, SystemUnits, UserUnitMasks, UserUnits};
use crate::{ChangeSet, Domain, Summary, plan};

/// A queued change that [`wish_asks_first`] names.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AsksFirst {
    pub unit: UnitName,
    pub summary: Summary,
}

/// Whether the user agreed to what [`Unasked::asks`] names.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Answer {
    Missing,
    Given,
}

/// The steps of a queue. They come out only once nothing is left to ask, so
/// no Apply can forget the question.
#[derive(Clone, Debug, PartialEq, Eq)]
#[must_use = "a plan does nothing until it is run"]
pub struct Unasked {
    plan: Plan,
    asks: Vec<AsksFirst>,
}

impl Unasked {
    pub fn of(changes: &ChangeSet) -> Self {
        Self {
            plan: plan(changes),
            asks: asking_first(changes),
        }
    }

    pub fn asks(&self) -> &[AsksFirst] {
        &self.asks
    }

    /// `None` while the queue asks and the answer is missing.
    pub fn agreed(self, answer: Answer) -> Option<Plan> {
        (self.asks.is_empty() || answer == Answer::Given).then_some(self.plan)
    }

    /// For a caller that shows the plan before it asks, as the command line.
    #[must_use = "what is asked first has to be asked"]
    pub fn into_parts(self) -> (Plan, Vec<AsksFirst>) {
        (self.plan, self.asks)
    }
}

/// The changes of the queue that stop what the session lives on, of the
/// system first, then of the user.
fn asking_first(changes: &ChangeSet) -> Vec<AsksFirst> {
    [
        asking::<SystemUnits>(changes, UnitWish::AtBoot),
        asking::<SystemUnitMasks>(changes, UnitWish::Masked),
        asking::<UserUnits>(changes, UnitWish::AtBoot),
        asking::<UserUnitMasks>(changes, UnitWish::Masked),
    ]
    .concat()
}

/// The units `changes` are about, each once. A unit may be masked and
/// switched off, or named in both scopes.
pub fn asked_units(changes: &[AsksFirst]) -> Vec<&str> {
    let mut units = Vec::new();
    for change in changes {
        let unit = change.unit.as_str();
        if !units.contains(&unit) {
            units.push(unit);
        }
    }

    units
}

fn asking<D>(changes: &ChangeSet, wished: fn(Toggle) -> UnitWish) -> Vec<AsksFirst>
where
    D: Domain<Item = UnitName, Wish = Toggle>,
{
    changes
        .queued::<D>()
        .into_iter()
        .filter(|(unit, wish)| wish_asks_first(wished(*wish), unit))
        .map(|(unit, wish)| AsksFirst {
            summary: D::summary(&unit, &wish),
            unit,
        })
        .collect()
}
