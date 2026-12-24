use toolbox_plan::Toggle;
use toolbox_state::aur::AurRoute;

use super::{copy_with_conflicts, with_route};
use crate::domains::{AurPackages, AurWish, Packages};
use crate::features::packages::aur::{may_build, toggle};
use crate::features::packages::queue::{self, Refusal};
use crate::test_support::package;
use crate::{ChangeSet, Snapshot};

fn micro_and_its_rival() -> Snapshot {
    with_route(
        &["micro"],
        Some(AurRoute::Accepted),
        copy_with_conflicts("micro-git", &["micro"]),
    )
}

/// The swap of a repository's package for its `-git` one in one apply:
/// the removal runs before the build.
#[test]
fn a_conflicting_package_queued_for_removal_is_no_conflict() {
    let snapshot = micro_and_its_rival();
    let (micro, git) = (package("micro"), package("micro-git"));
    let mut changes = ChangeSet::default();

    assert_eq!(
        may_build(&git, &snapshot, &changes),
        Err(Refusal::Conflicts.of(&micro))
    );

    toggle(&micro, Toggle::Off, &snapshot, &mut changes).unwrap();

    assert_eq!(may_build(&git, &snapshot, &changes), Ok(()));

    toggle(&git, Toggle::On, &snapshot, &mut changes).unwrap();

    assert_eq!(changes.wish::<AurPackages>(&git), Some(&AurWish::Waiting));
}

/// Without the removal pacman would refuse the build, after the whole
/// plan before it ran.
#[test]
fn a_removal_that_makes_room_for_a_build_is_not_taken_back_alone() {
    let snapshot = micro_and_its_rival();
    let (micro, git) = (package("micro"), package("micro-git"));
    let mut changes = ChangeSet::default();
    toggle(&micro, Toggle::Off, &snapshot, &mut changes).unwrap();
    toggle(&git, Toggle::On, &snapshot, &mut changes).unwrap();

    let refused = Err(Refusal::MakesRoom.of(&git));
    assert_eq!(toggle(&micro, Toggle::On, &snapshot, &mut changes), refused);
    assert_eq!(
        queue::toggle(&micro, Toggle::On, &snapshot, &mut changes),
        refused
    );
    assert_eq!(changes.wish::<Packages>(&micro), Some(&Toggle::Off));

    toggle(&git, Toggle::Off, &snapshot, &mut changes).unwrap();
    toggle(&micro, Toggle::On, &snapshot, &mut changes).unwrap();

    assert!(changes.is_empty());
}

/// Only the installed `-git` build names the conflict.
#[test]
fn the_plain_package_takes_the_place_of_an_installed_git_build() {
    let snapshot = with_route(
        &["micro-git"],
        Some(AurRoute::Accepted),
        copy_with_conflicts("micro-git", &["micro"]),
    );

    let (micro, git) = (package("micro"), package("micro-git"));
    let mut changes = ChangeSet::default();

    assert_eq!(
        may_build(&micro, &snapshot, &changes),
        Err(Refusal::Conflicts.of(&git))
    );

    toggle(&git, Toggle::Off, &snapshot, &mut changes).unwrap();
    toggle(&micro, Toggle::On, &snapshot, &mut changes).unwrap();

    assert_eq!(
        toggle(&git, Toggle::On, &snapshot, &mut changes),
        Err(Refusal::MakesRoom.of(&micro))
    );
}
