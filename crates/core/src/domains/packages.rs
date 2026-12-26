//! Packages from the repositories, installed and removed by pacman as
//! root.

#[cfg(test)]
mod tests;

use std::borrow::Cow;

use toolbox_plan::{PackageName, PlannedAction, RootAction, TargetList, Toggle};
use toolbox_state::parts::InstalledPackages;

use super::{split, toggled};
use crate::SummaryCode;
use crate::domain::{Domain, Stage, Staged, Summary};
use crate::features::{Guard, Guarded};

#[derive(Debug)]
pub struct Packages;

impl Domain for Packages {
    type Item = PackageName;
    type State = InstalledPackages;
    type Wish = Toggle;

    const ID: &'static str = "packages";
    const STAGE: Stage = Stage::PACKAGES;
    const SHOWN_IS_DONE: bool = true;
    const CODES: &'static [SummaryCode] =
        &[SummaryCode::PackageInstall, SummaryCode::PackageRemove];
    const GUARDS: Guarded =
        Guarded::By(&[Guard::Kernels, Guard::LanguagePacks, Guard::PackageRemovals]);

    fn is_satisfied(item: &PackageName, wish: &Toggle, state: &InstalledPackages) -> bool {
        toggled(item, *wish, &state.0)
    }

    /// Removals first: a replacement must not conflict with what it
    /// replaces. It is downloaded before them, so a swap whose download
    /// fails keeps the old package.
    fn plan(changes: &[(&PackageName, &Toggle)]) -> Vec<Staged> {
        let (installs, removals) = split(changes);
        let installs = TargetList::new(installs).ok();
        let removals = TargetList::new(removals).ok();
        let download = installs.clone().zip(removals.clone());

        [
            download.map(|(packages, removed)| {
                let action = RootAction::DownloadPackages { packages, removed };
                (Stage::DOWNLOADS, action)
            }),
            removals.map(|packages| (Self::STAGE, RootAction::RemovePackages { packages })),
            installs.map(|packages| (Self::STAGE, RootAction::InstallPackages { packages })),
        ]
        .into_iter()
        .flatten()
        .map(|(stage, action)| Staged::at(stage, PlannedAction::Root(action)))
        .collect()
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
