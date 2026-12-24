//! What the last apply did for each queued change. A domain's first step
//! can already make the probe see the wish, as a `locale.gen` edit does
//! before `locale-gen` runs. Only the outcome tells such a change from one
//! whose plan finished.

#[cfg(test)]
mod tests;

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use toolbox_plan::StepId;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Outcome {
    #[default]
    Untried,
    /// The apply ended before the first step of the change started. Only the
    /// window that ran it says so, the saved queue holds it as untried.
    NotRun,
    Succeeded,
    /// `step` is the first step of the change that did not end well. A probe
    /// that sees the wish drops such a change only with
    /// [`crate::Domain::SHOWN_IS_DONE`].
    Failed {
        step: StepId,
    },
}

impl Outcome {
    /// Whether the saved queue leaves it out.
    pub const fn is_unsaved(&self) -> bool {
        matches!(self, Self::Untried | Self::NotRun)
    }

    pub const fn is_failed(&self) -> bool {
        matches!(self, Self::Failed { step: _ })
    }

    /// After the change's first step.
    const fn first(step: StepId, end: StepEnd) -> Self {
        match end {
            StepEnd::Well => Self::Succeeded,
            StepEnd::Badly => Self::Failed { step },
            StepEnd::NeverRan => Self::NotRun,
        }
    }

    /// After one more step of the change.
    const fn then(self, step: StepId, end: StepEnd) -> Self {
        match (self, end) {
            (Self::Succeeded, StepEnd::Badly | StepEnd::NeverRan) => Self::Failed { step },
            (earlier, _) => earlier,
        }
    }
}

/// How a step of an apply went for the changes it carries out.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StepEnd {
    /// It succeeded or found nothing to do.
    Well,
    Badly,
    /// The apply ended before the step started.
    NeverRan,
}

/// Which queued changes each step of a plan carries out. A domain may plan
/// its changes together (one `locale-gen` for every locale), and such a
/// step is each one's.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Owners {
    domains: Vec<Owner>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct Owner {
    domain: &'static str,
    /// Every step of the domain with the keys of the changes that need it.
    steps: Vec<(StepId, Vec<String>)>,
}

impl Owners {
    /// From each step with its domain and the keys of the changes it
    /// carries out.
    pub(crate) fn new(
        steps: impl IntoIterator<Item = (StepId, &'static str, Vec<String>)>,
    ) -> Self {
        let mut domains: Vec<Owner> = Vec::new();

        for (step, domain, keys) in steps {
            match domains.iter_mut().find(|owner| owner.domain == domain) {
                Some(owner) => owner.steps.push((step, keys)),
                None => domains.push(Owner {
                    domain,
                    steps: vec![(step, keys)],
                }),
            }
        }

        Self { domains }
    }

    /// The domain and key of each change with its outcome when the steps
    /// went as `end` tells.
    pub(crate) fn outcomes(
        &self,
        end: impl Fn(StepId) -> StepEnd,
    ) -> impl Iterator<Item = (&'static str, &str, Outcome)> {
        self.domains.iter().flat_map(move |owner| {
            let mut outcomes: BTreeMap<&str, Outcome> = BTreeMap::new();
            for (step, keys) in &owner.steps {
                let end = end(*step);
                for key in keys {
                    outcomes
                        .entry(key)
                        .and_modify(|outcome| *outcome = outcome.then(*step, end))
                        .or_insert_with(|| Outcome::first(*step, end));
                }
            }

            outcomes
                .into_iter()
                .map(|(key, outcome)| (owner.domain, key, outcome))
        })
    }
}
