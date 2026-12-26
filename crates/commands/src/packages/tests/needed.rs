use toolbox_core::ChangeSet;
use toolbox_core::testing::features::packages::node;
use toolbox_plan::Toggle;
use toolbox_state::Snapshot;
use toolbox_state::packages::{InstallReason, PackageGraph};

use super::super::{change_onto, none_needed, still_needed};
use super::{args, snapshot};

/// krita needs gimp.
fn linked() -> Snapshot {
    let mut system = snapshot();
    system.insert(PackageGraph(vec![
        node("gimp", InstallReason::Explicit, &[]),
        node("krita", InstallReason::Explicit, &["gimp>=3"]),
    ]));
    system
}

#[test]
fn a_removal_names_the_package_that_still_needs_it() {
    let none = ChangeSet::default();

    assert_eq!(
        still_needed(&args("gimp").packages, &linked(), &none),
        ["`gimp` is still needed by `krita`, remove that first or both together"]
    );
    assert_eq!(
        still_needed(&args("krita").packages, &linked(), &none),
        [""; 0]
    );
}

/// pacman would refuse it at the end, after the password.
#[test]
fn a_removal_of_a_needed_package_is_refused() {
    let refused = none_needed(&args("gimp").packages, &linked()).unwrap_err();
    assert_eq!(refused.exit(), toolbox_cli::Exit::PageRule);
    assert!(
        refused.message().contains("`krita`"),
        "{}",
        refused.message()
    );

    assert_eq!(none_needed(&args("gimp krita").packages, &linked()), Ok(()));
}

#[test]
fn two_refusals_are_one_error_without_a_hint() {
    let mut system = snapshot();
    system.insert(PackageGraph(vec![
        node("gimp", InstallReason::Explicit, &[]),
        node("babl", InstallReason::Explicit, &[]),
        node("krita", InstallReason::Explicit, &["gimp", "babl"]),
    ]));

    let refused = none_needed(&args("gimp babl").packages, &system).unwrap_err();
    assert_eq!(refused.message().matches("still needed").count(), 2);
    assert!(!refused.message().contains('\n'), "{}", refused.message());
}

#[test]
fn a_package_that_goes_too_needs_nothing_anymore() {
    let both = args("gimp krita");
    assert_eq!(
        still_needed(&both.packages, &linked(), &ChangeSet::default()),
        [""; 0]
    );

    let mut queued = ChangeSet::default();
    change_onto(&args("krita").packages, Toggle::Off, &linked(), &mut queued).unwrap();
    assert_eq!(
        still_needed(&args("gimp").packages, &linked(), &queued),
        [""; 0]
    );
}
