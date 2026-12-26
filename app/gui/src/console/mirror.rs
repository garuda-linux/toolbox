//! Which step of the running plan failed on a file its mirror no longer
//! has, so the Console can offer a system update first.

#[cfg(test)]
mod tests;

use std::collections::BTreeMap;

use toolbox_core::features::packages::mirror::{MirrorRetry, mirror_missing};
use toolbox_plan::{Plan, StepId};

use crate::apply::PlanId;

/// pacman names the missing file near its end, so a step keeps
/// only this much of its newest output.
const KEPT_OUTPUT: usize = 64 * 1024;

#[derive(Debug, Default)]
pub(super) struct MirrorWatch {
    /// The steps that fetch packages, of each plan sent that has not
    /// started, as two may be on their way at once.
    sent: BTreeMap<PlanId, BTreeMap<StepId, MirrorRetry>>,
    fetches: BTreeMap<StepId, Fetch>,
    offer: Option<MirrorRetry>,
}

#[derive(Debug)]
struct Fetch {
    retry: MirrorRetry,
    output: String,
}

impl MirrorWatch {
    pub fn sent(&mut self, id: PlanId, plan: &Plan) {
        self.sent.insert(id, MirrorRetry::of(plan).collect());
    }

    pub fn started(&mut self, id: PlanId) {
        self.fetches = self
            .sent
            .remove(&id)
            .unwrap_or_default()
            .into_iter()
            .map(|(id, retry)| {
                let fetch = Fetch {
                    retry,
                    output: String::new(),
                };

                (id, fetch)
            })
            .collect();
        self.offer = None;
    }

    pub fn refused(&mut self, id: PlanId) {
        self.sent.remove(&id);
    }

    pub fn output(&mut self, step: StepId, data: &str) {
        let Some(fetch) = self.fetches.get_mut(&step) else {
            return;
        };

        fetch.output.push_str(data);
        if fetch.output.len() > KEPT_OUTPUT * 2 {
            let cut = fetch.output.len() - KEPT_OUTPUT;
            fetch.output.drain(..fetch.output.ceil_char_boundary(cut));
        }
    }

    pub fn finished(&mut self, step: StepId, succeeded: bool) {
        let Some(fetch) = self.fetches.remove(&step) else {
            return;
        };

        if !succeeded && mirror_missing(&fetch.output) {
            self.offer = Some(fetch.retry);
        }
    }

    pub fn clear(&mut self) {
        self.fetches.clear();
        self.offer = None;
    }

    pub const fn offer(&self) -> Option<&MirrorRetry> {
        self.offer.as_ref()
    }
}
