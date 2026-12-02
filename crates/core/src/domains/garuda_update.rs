//! The switches of garuda-update's config file.

#[cfg(test)]
mod tests;

use std::borrow::Cow;

use toolbox_plan::{GarudaUpdateFlag, RootAction};
pub use toolbox_state::settings::GarudaUpdateConfig;

use super::each;
use crate::SummaryCode;
use crate::domain::{Domain, Stage, Staged, Summary, Toggle};

#[derive(Debug)]
pub struct GarudaUpdateFlags;

impl crate::domain::Sealed for GarudaUpdateFlags {}

impl Domain for GarudaUpdateFlags {
    type Item = GarudaUpdateFlag;
    type State = GarudaUpdateConfig;
    type Wish = Toggle;

    const ID: &'static str = "garuda-update-flags";
    const STAGE: Stage = Stage::FILES.after(1);
    const CODES: &'static [SummaryCode] = &[
        SummaryCode::GarudaUpdateFlagOff,
        SummaryCode::GarudaUpdateFlagOn,
    ];

    fn is_satisfied(item: &GarudaUpdateFlag, wish: &Toggle, state: &GarudaUpdateConfig) -> bool {
        super::toggled(item, *wish, state)
    }

    /// One edit per switch keeps each step's Console output readable.
    fn plan(changes: &[(&GarudaUpdateFlag, &Toggle)]) -> Vec<Staged> {
        each(Self::STAGE, changes, |flag, wish| {
            RootAction::SetGarudaUpdateFlag {
                flag: *flag,
                enabled: *wish,
            }
        })
    }

    fn key(item: &GarudaUpdateFlag) -> Cow<'_, str> {
        Cow::Borrowed(item.into_str())
    }

    fn summary(item: &GarudaUpdateFlag, wish: &Toggle) -> Summary {
        Summary::toggle(
            *wish,
            SummaryCode::GarudaUpdateFlagOn,
            SummaryCode::GarudaUpdateFlagOff,
            item.into_str(),
        )
    }
}
