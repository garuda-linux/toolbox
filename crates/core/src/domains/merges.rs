//! pacman's copies beside configuration files. One snapshot goes first,
//! so the merges roll back together.

#[cfg(test)]
mod tests;

use std::borrow::Cow;

use toolbox_plan::{
    CopyKind, MergeChoice, MergeCopy, MergeResolve, PlannedAction, Resolution, RootAction,
};
use toolbox_state::parts::MergeCopies;

use crate::SummaryCode;
use crate::domain::{Domain, Stage, Staged, Summary};
use crate::features::Guarded;

#[derive(Debug)]
pub struct ConfigMerges;

impl Domain for ConfigMerges {
    type Item = MergeCopy;
    type State = MergeCopies;
    type Wish = MergeChoice;

    const ID: &'static str = "config-merges";
    const STAGE: Stage = Stage::FILES.after(3);
    /// A second try could only fail, as the copy it reads is gone.
    const SHOWN_IS_DONE: bool = true;
    const CODES: &'static [SummaryCode] = &[
        SummaryCode::ConfigMergeDiscard,
        SummaryCode::ConfigMergeKeep,
        SummaryCode::ConfigMergeTake,
        SummaryCode::ConfigMergeWrite,
    ];
    const GUARDS: Guarded = Guarded::Not {
        why: "the helper refuses a copy or a file whose fingerprint changed",
    };

    fn fits(item: &MergeCopy, wish: &MergeChoice) -> bool {
        wish.fits(item)
    }

    /// A copy that is gone was resolved, by this queue or by hand.
    fn is_satisfied(item: &MergeCopy, _wish: &MergeChoice, state: &MergeCopies) -> bool {
        !state.0.contains(item)
    }

    fn plan(changes: &[(&MergeCopy, &MergeChoice)]) -> Vec<Staged> {
        let snapshot = Staged::at(
            Self::STAGE,
            PlannedAction::Root(RootAction::SnapshotBeforeMerges),
        );

        core::iter::once(snapshot)
            .chain(changes.iter().filter_map(|(copy, choice)| {
                // `fits` kept such a wish out of the queue already.
                MergeResolve::new((*copy).clone(), (*choice).clone())
                    .inspect_err(|unfit| tracing::warn!("not planned: {unfit}"))
                    .ok()
                    .map(|merge| {
                        Staged::at(
                            Self::STAGE,
                            PlannedAction::Root(RootAction::ResolveMerge { merge }),
                        )
                    })
            }))
            .collect()
    }

    fn key(item: &Self::Item) -> Cow<'_, str> {
        super::named_key(item)
    }

    fn summary(item: &MergeCopy, wish: &MergeChoice) -> Summary {
        let code = match wish.resolution {
            Resolution::KeepCurrent { current: _ } if item.kind() == CopyKind::New => {
                SummaryCode::ConfigMergeKeep
            }
            Resolution::KeepCurrent { current: _ } => SummaryCode::ConfigMergeDiscard,
            Resolution::TakeCopy { current: _ } => SummaryCode::ConfigMergeTake,
            Resolution::Merged {
                text: _,
                current: _,
            } => SummaryCode::ConfigMergeWrite,
        };

        Summary::pair(code, item.as_str(), item.original().as_str())
    }
}
