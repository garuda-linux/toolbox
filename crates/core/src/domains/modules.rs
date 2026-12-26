//! Kernel modules the app keeps from loading by themselves, through its
//! own modprobe file. Blacklists in other files are shown on the Network
//! page and never changed.

#[cfg(test)]
mod tests;

use std::borrow::Cow;

use toolbox_plan::{KernelModule, RootAction, Toggle};
use toolbox_state::parts::OwnBlacklist;

use super::each;
use crate::SummaryCode;
use crate::domain::{Domain, Stage, Staged, Summary};
use crate::features::{Guard, Guarded};

#[derive(Debug)]
pub struct ModuleBlacklist;

impl Domain for ModuleBlacklist {
    type Item = KernelModule;
    type State = OwnBlacklist;
    type Wish = Toggle;

    const ID: &'static str = "module-blacklist";
    const STAGE: Stage = Stage::FILES.after(2);
    const CODES: &'static [SummaryCode] = &[SummaryCode::DriverAllow, SummaryCode::DriverBlacklist];
    const GUARDS: Guarded = Guarded::By(&[Guard::ModuleBlacklist]);

    fn is_satisfied(item: &KernelModule, wish: &Toggle, state: &OwnBlacklist) -> bool {
        super::toggled(item, *wish, &state.0)
    }

    /// One edit per module keeps each step's Console output readable.
    fn plan(changes: &[(&KernelModule, &Toggle)]) -> Vec<Staged> {
        each(Self::STAGE, changes, |module, wish| {
            RootAction::SetModuleBlacklisted {
                module: module.clone(),
                blacklisted: *wish,
            }
        })
    }

    fn key(item: &Self::Item) -> Cow<'_, str> {
        super::named_key(item)
    }

    fn summary(item: &KernelModule, wish: &Toggle) -> Summary {
        Summary::toggle(
            *wish,
            SummaryCode::DriverBlacklist,
            SummaryCode::DriverAllow,
            item.as_str(),
        )
    }
}
