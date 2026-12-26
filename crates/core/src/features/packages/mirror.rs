//! A mirror that no longer has the file the sync database names.
//!
//! The database is older than the mirror, so a full update (which syncs
//! it) followed by the same install fixes it.

#[cfg(test)]
mod tests;

use toolbox_plan::{
    Fetched, PackageName, Plan, PlannedAction, RootAction, StepId, TargetList, Upgrader,
};

/// What pacman writes before the download error of one file.
const FAILED_RETRIEVING: &str = "failed retrieving file";
/// curl's words for an HTTP error, which pacman passes on.
const HTTP_ERROR: &str = "returned error: 404";

/// What helps after a step that met a file its mirror no longer has.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum MirrorRetry {
    /// The system update, then the install that failed, as one plan and so
    /// with one password.
    Install(TargetList<PackageName>),
    /// The system update alone: the plan also removes packages, or a build
    /// needs the missing file. The user starts either again.
    Update,
}

impl MirrorRetry {
    /// The root steps of `plan` that fetch packages by name, each with what
    /// helps when it meets a missing file.
    pub fn of(plan: &Plan) -> impl Iterator<Item = (StepId, Self)> {
        let root = || {
            plan.steps().iter().filter_map(|step| match &step.action {
                PlannedAction::Root(action) => Some((step.id, action)),
                PlannedAction::User(_) => None,
            })
        };

        let removes = root().any(|(_, action)| action.removed_packages().is_some());
        root().filter_map(move |(id, action)| match action.fetched() {
            Fetched::Installed(packages) if !removes => Some((id, Self::Install(packages.clone()))),
            Fetched::Installed(_) | Fetched::ForLater => Some((id, Self::Update)),
            Fetched::Nothing => None,
        })
    }

    #[must_use = "a plan does nothing until it is run"]
    pub fn plan(self, upgrader: Upgrader) -> Plan {
        let upgrade = RootAction::UpgradeSystem { upgrader };
        match self {
            Self::Install(packages) => Plan::new(
                [upgrade, RootAction::InstallPackages { packages }].map(PlannedAction::Root),
            ),
            Self::Update => Plan::root(upgrade),
        }
    }
}

/// Whether `output` holds pacman's report of a package file the mirror
/// answered with 404.
pub fn mirror_missing(output: &str) -> bool {
    output
        .lines()
        .any(|line| line.contains(FAILED_RETRIEVING) && line.contains(HTTP_ERROR))
}
