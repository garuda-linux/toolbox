use super::{request, step};
use crate::action::testing::packages;
use crate::protocol::RequestError;
use crate::{RootAction, StepId};

fn removal(names: &[&str]) -> RootAction {
    RootAction::RemovePackages {
        packages: packages(names),
    }
}

#[test]
fn a_removal_of_a_protected_package_is_refused() {
    let asked = request(vec![step(1, removal(&["gimp", "sudo"]))]);

    assert!(matches!(
        asked.validate(),
        Err(RequestError::Protected { step, package })
            if step == StepId::new(1) && package.as_str() == "sudo"
    ));
}

#[test]
fn a_build_does_not_replace_a_protected_package() {
    let packages = packages(&["sudo"]);
    let asked = request(vec![step(1, RootAction::MakeRoom { packages })]);

    assert!(matches!(
        asked.validate(),
        Err(RequestError::Protected { step: _, package }) if package.as_str() == "sudo"
    ));
}

#[test]
fn a_download_for_the_removal_of_a_protected_package_is_refused() {
    let action = RootAction::DownloadPackages {
        packages: packages(&["gimp"]),
        removed: packages(&["sudo"]),
    };

    assert!(matches!(
        request(vec![step(1, action)]).validate(),
        Err(RequestError::Protected { step: _, package }) if package.as_str() == "sudo"
    ));
}

#[test]
fn a_removal_of_unprotected_packages_passes() {
    let asked = request(vec![step(1, removal(&["gimp", "gegl"]))]);

    asked.validate().unwrap();
}

fn make_dependency_removal(names: &[&str]) -> RootAction {
    RootAction::RemoveMakeDependencies {
        packages: packages(names),
    }
}

#[test]
fn a_removal_of_a_protected_make_dependency_is_refused() {
    let asked = request(vec![step(1, make_dependency_removal(&["cowsay", "bash"]))]);

    assert!(matches!(
        asked.validate(),
        Err(RequestError::Protected { step, package })
            if step == StepId::new(1) && package.as_str() == "bash"
    ));
}

#[test]
fn a_removal_of_unprotected_make_dependencies_passes() {
    let asked = request(vec![step(1, make_dependency_removal(&["cowsay"]))]);

    asked.validate().unwrap();
}
