//! AUR wishes that came from the saved file or the session bus, which no
//! click checked.

use std::collections::BTreeSet;

use toolbox_state::aur::AurRoute;

use super::super::{AurNames, may_run, recheck};
use super::{copy_with_conflicts, refused_route, with_route};
use crate::domains::{AurPackages, AurWish};
use crate::features::packages::queue::Refusal;
use crate::test_support::{count, package};
use crate::{ChangeSet, Snapshot};

fn named(mut copy: AurNames, names: &[&str]) -> AurNames {
    copy.names = names
        .iter()
        .map(|name| package(name))
        .collect::<BTreeSet<_>>();
    copy
}

fn waiting(name: &str, snapshot: &Snapshot) -> ChangeSet {
    let mut changes = ChangeSet::default();
    changes.want::<AurPackages>(package(name), AurWish::Waiting, snapshot);
    changes
}

/// A click under a refused route queues paru's build. A wish that waits for
/// a build order there would hold Apply for good.
#[test]
fn a_waiting_wish_under_a_refused_route_becomes_a_paru_build() {
    let copy = named(AurNames::default(), &["octopi-git"]);
    let snapshot = with_route(&[], Some(refused_route()), copy);
    let mut changes = waiting("octopi-git", &snapshot);

    recheck(&mut changes, &snapshot).unwrap();

    assert_eq!(
        changes.wish::<AurPackages>(&package("octopi-git")),
        Some(&AurWish::Paru)
    );
}

/// A click refuses a build that conflicts with an installed package, since
/// `pacman -U --noconfirm` declines the removal after the whole build.
#[test]
fn a_wish_that_conflicts_with_an_installed_package_is_dropped() {
    let copy = named(copy_with_conflicts("yay-bin", &["yay"]), &["yay-bin"]);
    let snapshot = with_route(&["yay"], Some(AurRoute::Accepted), copy);
    let mut changes = waiting("yay-bin", &snapshot);

    assert_eq!(count(recheck(&mut changes, &snapshot)), Some(1));
    assert!(changes.is_empty());
}

#[test]
fn a_waiting_wish_the_route_accepts_stays() {
    let copy = named(AurNames::default(), &["octopi-git"]);
    let snapshot = with_route(&[], Some(AurRoute::Accepted), copy);
    let mut changes = waiting("octopi-git", &snapshot);

    assert_eq!(count(recheck(&mut changes, &snapshot)), Some(0));
    assert_eq!(
        changes.wish::<AurPackages>(&package("octopi-git")),
        Some(&AurWish::Waiting)
    );
}

#[test]
fn a_build_that_cannot_run_says_why() {
    let copy = named(copy_with_conflicts("yay-bin", &["yay"]), &["yay-bin"]);
    let snapshot = with_route(&["yay"], Some(AurRoute::Accepted), copy);
    let refusal = |name: &str| {
        let refused = may_run(
            &package(name),
            &AurWish::Waiting,
            &snapshot,
            &ChangeSet::default(),
        );

        refused.err()
    };

    assert_eq!(
        refusal("yay-bin"),
        Some(Refusal::Conflicts.of(&package("yay")))
    );
    assert_eq!(
        refusal("gone-git"),
        Some(Refusal::NotOffered.of(&package("gone-git")))
    );
}
