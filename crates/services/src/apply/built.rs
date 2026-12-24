//! Removes what a plan built from the AUR once its packages are installed.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use toolbox_config::Paths;
use toolbox_exec::{home_below, remove_installed, route_user_id};
use toolbox_plan::{BuildRun, Plan, PlannedAction, RootAction};

use super::Launcher;

/// The runs whose packages `plan` installs, each once.
pub(super) fn runs(plan: &Plan) -> Vec<BuildRun> {
    let runs: BTreeSet<BuildRun> = plan
        .steps()
        .iter()
        .filter_map(|step| match &step.action {
            PlannedAction::Root(RootAction::InstallBuilt {
                run,
                packages: _,
                reason: _,
            }) => Some(run.clone()),
            PlannedAction::Root(_) | PlannedAction::User(_) => None,
        })
        .collect();

    runs.into_iter().collect()
}

/// Only for a plan that ended well: after a failure the old package may be
/// gone, and the finished one is then the only copy.
pub(super) async fn remove(runs: Vec<BuildRun>, launcher: &Arc<dyn Launcher>) {
    if runs.is_empty() {
        return;
    }

    let launcher = Arc::clone(launcher);
    let removed = tokio::task::spawn_blocking(move || launcher.remove_built(&runs)).await;

    if let Err(error) = removed {
        tracing::warn!("the finished packages may stay: {error}");
    }
}

/// Removes the folders of `runs` below the user's home. One that stays goes
/// before a build a day later.
pub(super) fn remove_below_home(runs: &[BuildRun]) {
    let Some(home) = home() else {
        return;
    };

    for run in runs {
        if let Err(error) = remove_installed(&home, run) {
            tracing::warn!("the finished packages of build run {run} stay: {error}");
        }
    }
}

/// The helper takes the home from `/etc/passwd`, so a build in another
/// `HOME` would never be found by it.
pub(super) fn home() -> Option<PathBuf> {
    let uid = rustix::process::getuid().as_raw();

    route_user_id(uid)
        .and_then(|uid| home_below(Path::new("/"), uid))
        .inspect_err(|error| {
            tracing::warn!("no home in /etc/passwd for the build, using HOME: {error}");
        })
        .ok()
        .or_else(|| Paths::from_process().own_home().map(Path::to_path_buf))
}
