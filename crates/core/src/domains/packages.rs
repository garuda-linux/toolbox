//! Packages from the repositories, installed and removed by pacman as
//! root.

#[cfg(test)]
mod tests;

use std::borrow::Cow;

use toolbox_plan::{PackageName, PlannedAction, RootAction, Toggle};
pub use toolbox_state::parts::{InstalledPackages, SyncPackages};

use super::{on_off, toggled};
use crate::SummaryCode;
use crate::domain::{Domain, Stage, Staged, Summary};

#[derive(Debug)]
pub struct Packages;

impl crate::domain::Sealed for Packages {}

impl Domain for Packages {
    type Item = PackageName;
    type State = InstalledPackages;
    type Wish = Toggle;

    const ID: &'static str = "packages";
    const STAGE: Stage = Stage::PACKAGES;
    const CODES: &'static [SummaryCode] =
        &[SummaryCode::PackageInstall, SummaryCode::PackageRemove];

    fn is_satisfied(item: &PackageName, wish: &Toggle, state: &InstalledPackages) -> bool {
        toggled(item, *wish, state)
    }

    /// Removals first: a replacement must not conflict with what it
    /// replaces.
    fn plan(changes: &[(&PackageName, &Toggle)]) -> Vec<Staged> {
        on_off(
            changes,
            (Self::STAGE, |packages| {
                PlannedAction::Root(RootAction::RemovePackages { packages })
            }),
            (Self::STAGE, |packages| {
                PlannedAction::Root(RootAction::InstallPackages { packages })
            }),
        )
    }

    fn key(item: &Self::Item) -> Cow<'_, str> {
        super::named_key(item)
    }

    fn summary(item: &PackageName, wish: &Toggle) -> Summary {
        Summary::toggle(
            *wish,
            SummaryCode::PackageInstall,
            SummaryCode::PackageRemove,
            item.as_str(),
        )
    }
}
