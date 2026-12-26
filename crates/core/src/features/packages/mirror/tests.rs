use toolbox_plan::{Plan, PlannedAction, RootAction, StepId, TargetList, Upgrader};

use super::{MirrorRetry, mirror_missing};
use crate::test_support::package;

/// What pacman 7 printed in a terminal when the mirror answered 404 for
/// `cowsay`, colours and carriage returns included.
const PACMAN_7: &str = crate::testing::features::packages::mirror::PACMAN_404_STDOUT;

/// The curl error of [`PACMAN_7`], which the edits below change.
const CURL_404: &str = "The requested URL returned error: 404";

#[test]
fn a_file_the_mirror_no_longer_has_is_a_missing_mirror_file() {
    assert!(mirror_missing(PACMAN_7));

    // pacman 6 put the status text after the code.
    let pacman_6 = PACMAN_7.replace(CURL_404, "The requested URL returned error: 404 Not Found");

    assert!(mirror_missing(&pacman_6));
}

#[test]
fn colours_and_carriage_returns_of_the_terminal_do_not_hide_it() {
    let failed = PACMAN_7
        .split('\n')
        .find(|line| line.contains("failed retrieving file"))
        .unwrap();

    assert!(
        failed.contains("\u{1b}[1;31merror: \u{1b}[0m"),
        "{failed:?}"
    );
    assert!(failed.ends_with('\r'), "{failed:?}");
    assert!(mirror_missing(failed));
}

#[test]
fn other_download_failures_are_not_a_missing_file() {
    let offline = PACMAN_7.replace(CURL_404, "Could not resolve host: 127.0.0.1");
    let forbidden = PACMAN_7.replace(CURL_404, "The requested URL returned error: 403");

    assert!(!mirror_missing(&offline));
    assert!(!mirror_missing(&forbidden));
}

#[test]
fn a_404_outside_a_download_failure_is_not_one() {
    let renamed: String = PACMAN_7
        .lines()
        .filter(|line| !line.contains("failed retrieving file"))
        .flat_map(|line| [line.replace("cowsay", "http-404-page"), "\n".to_owned()])
        .collect();

    assert!(renamed.contains("404"));
    assert!(!mirror_missing(&renamed));
    assert!(!mirror_missing(""));
}

fn upgrade() -> PlannedAction {
    PlannedAction::Root(RootAction::UpgradeSystem {
        upgrader: Upgrader::GarudaUpdate,
    })
}

fn retries(plan: &Plan) -> Vec<(StepId, MirrorRetry)> {
    MirrorRetry::of(plan).collect()
}

#[test]
fn the_retry_updates_the_system_then_installs_the_same_packages() {
    let packages = TargetList::new(["firefox", "mesa"].map(package)).unwrap();
    let install = RootAction::InstallPackages {
        packages: packages.clone(),
    };

    let plan = Plan::new([upgrade(), PlannedAction::Root(install.clone())]);
    let retry = MirrorRetry::Install(packages);

    assert_eq!(retries(&plan), [(StepId::new(2), retry.clone())]);
    assert_eq!(
        retry.plan(Upgrader::GarudaUpdate),
        Plan::new([upgrade(), PlannedAction::Root(install)])
    );
}

/// The removal of a swap and the build of an AUR package stay queued.
#[test]
fn a_plan_that_removes_or_builds_packages_is_not_repeated() {
    let packages = || TargetList::one(package("cowsay"));
    let removed = || TargetList::one(package("ponysay"));
    let swap = Plan::new(
        [
            RootAction::DownloadPackages {
                packages: packages(),
                removed: removed(),
            },
            RootAction::RemovePackages {
                packages: removed(),
            },
            RootAction::InstallPackages {
                packages: packages(),
            },
        ]
        .map(PlannedAction::Root),
    );

    let dependencies = Plan::root(RootAction::InstallDependencies {
        packages: packages(),
    });

    assert_eq!(
        retries(&swap),
        [1, 3].map(|step| (StepId::new(step), MirrorRetry::Update))
    );
    assert_eq!(
        retries(&dependencies),
        [(StepId::new(1), MirrorRetry::Update)]
    );
    assert_eq!(
        MirrorRetry::Update.plan(Upgrader::GarudaUpdate),
        Plan::new([upgrade()])
    );
}
