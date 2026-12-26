//! hblock, the hosts file ad blocker: its timer plus the block list in
//! `/etc/hosts`.

#[cfg(test)]
mod tests;

use std::borrow::Cow;
use std::sync::LazyLock;

use toolbox_plan::{KnownPackage, PackageName, PlannedAction, RootAction, Toggle};
use toolbox_state::settings::HblockState;

use super::install;
use crate::SummaryCode;
use crate::domain::{Domain, Single, Stage, Staged, Summary};
use crate::features::{Guard, Guarded};

static HBLOCK: LazyLock<PackageName> =
    LazyLock::new(|| const { KnownPackage::new("hblock") }.name());

/// After the services: the timer is a unit, and hblock downloads its lists
/// before a Wi-Fi backend switch restarts NetworkManager.
///
/// Switching off is teardown: it needs the timer and the program of a
/// package the same apply may remove.
#[derive(Debug)]
pub struct Hblock;

impl Domain for Hblock {
    type Item = Single;
    type State = HblockState;
    type Wish = Toggle;

    const ID: &'static str = "hblock";
    const STAGE: Stage = Stage::SERVICES.after(10);
    const CODES: &'static [SummaryCode] = &[SummaryCode::HblockOff, SummaryCode::HblockOn];
    const GUARDS: Guarded = Guarded::By(&[Guard::Hblock]);

    fn is_satisfied(_item: &Single, wish: &Toggle, state: &HblockState) -> bool {
        state.0 == *wish
    }

    /// `plan` cannot see the snapshot, so hblock is always installed before
    /// it is switched on: pacman's `--needed` makes that a no-op when it is
    /// there already.
    fn plan(changes: &[(&Single, &Toggle)]) -> Vec<Staged> {
        changes
            .iter()
            .flat_map(|(_, wish)| {
                let enabled = **wish;
                let install = enabled.is_on().then(|| install(&HBLOCK));
                let stage = if enabled.is_on() {
                    Self::STAGE
                } else {
                    Stage::TEARDOWN
                };

                install
                    .into_iter()
                    .chain([RootAction::SetHblock { enabled }])
                    .map(move |action| Staged::at(stage, PlannedAction::Root(action)))
            })
            .collect()
    }

    fn key(_item: &Single) -> Cow<'_, str> {
        super::single_key::<Self>()
    }

    fn summary(_item: &Single, wish: &Toggle) -> Summary {
        Summary::plain(if wish.is_on() {
            SummaryCode::HblockOn
        } else {
            SummaryCode::HblockOff
        })
    }
}
