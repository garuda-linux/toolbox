use toolbox_plan::{PackageName, PlannedAction, RootAction, TargetList, Toggle};

use super::{InstalledPackages, Packages};
use crate::SummaryCode;
use crate::domain::{Domain as _, Stage, Staged, Summary};
use crate::test_support::{package, packages};

fn installed(names: &[&str]) -> InstalledPackages {
    InstalledPackages(packages(names))
}

#[test]
fn a_package_is_satisfied_when_installed_as_wished() {
    let system = installed(&["mpv"]);

    assert!(Packages::is_satisfied(
        &package("mpv"),
        &Toggle::On,
        &system
    ));
    assert!(Packages::is_satisfied(
        &package("vlc"),
        &Toggle::Off,
        &system
    ));
    assert!(!Packages::is_satisfied(
        &package("vlc"),
        &Toggle::On,
        &system
    ));
}

#[test]
fn package_changes_are_named_like_their_package() {
    assert_eq!(Packages::key(&package("mpv")), "mpv");
    assert_eq!(
        Packages::summary(&package("mpv"), &Toggle::Off),
        Summary::of(SummaryCode::PackageRemove, "mpv")
    );
}

fn target(name: &str) -> TargetList<PackageName> {
    TargetList::one(package(name))
}

#[test]
fn a_swap_is_downloaded_before_its_removal() {
    assert_eq!(
        Packages::plan(&[
            (&package("docker"), &Toggle::Off),
            (&package("podman-docker"), &Toggle::On),
        ]),
        [
            Staged::at(
                Stage::DOWNLOADS,
                PlannedAction::Root(RootAction::DownloadPackages {
                    packages: target("podman-docker"),
                    removed: target("docker"),
                }),
            ),
            Staged::at(
                Stage::PACKAGES,
                PlannedAction::Root(RootAction::RemovePackages {
                    packages: target("docker"),
                }),
            ),
            Staged::at(
                Stage::PACKAGES,
                PlannedAction::Root(RootAction::InstallPackages {
                    packages: target("podman-docker"),
                }),
            ),
        ]
    );
}

#[test]
fn an_install_or_a_removal_alone_downloads_nothing_ahead() {
    assert_eq!(
        Packages::plan(&[(&package("mpv"), &Toggle::On)]),
        [Staged::at(
            Stage::PACKAGES,
            PlannedAction::Root(RootAction::InstallPackages {
                packages: target("mpv"),
            }),
        )]
    );
    assert_eq!(
        Packages::plan(&[(&package("mpv"), &Toggle::Off)]),
        [Staged::at(
            Stage::PACKAGES,
            PlannedAction::Root(RootAction::RemovePackages {
                packages: target("mpv"),
            }),
        )]
    );
}
