use std::collections::BTreeSet;

use toolbox_core::ChangeSet;
use toolbox_core::domains::{AurPackages, AurWish};
use toolbox_core::features::packages::aur::toggle;
use toolbox_plan::{PackageName, Toggle};
use toolbox_state::testing::aur::order::{AUR_SYNC_VOTE_STDOUT, MISSING_STDOUT, OCTOPI_GIT_STDOUT};
use toolbox_system::testing::aur_orders::FakeAurOrders;

use super::{Ask, OrderReads};
use crate::aur_orders::tests::snapshot;
use crate::aur_orders::{NoOrder, Orders, read_orders};

fn package(name: &str) -> PackageName {
    PackageName::new(name).unwrap()
}

fn queue(changes: &mut ChangeSet, name: &str) {
    toggle(&package(name), Toggle::On, &snapshot(), changes).unwrap();
}

/// What `read_orders` answers for `names` of `source`, with one run.
fn orders_of(names: &[&str], source: &FakeAurOrders, run: u64) -> Orders {
    let names: Vec<PackageName> = names.iter().map(|name| package(name)).collect();
    read_orders(&names, source, &BTreeSet::new(), Ok(()), run).unwrap()
}

fn octopi() -> FakeAurOrders {
    FakeAurOrders::new(vec![
        ("octopi-git", Ok(OCTOPI_GIT_STDOUT)),
        ("aur-sync-vote", Ok(AUR_SYNC_VOTE_STDOUT)),
    ])
}

fn wish(changes: &ChangeSet, name: &str) -> Option<AurWish> {
    changes.wish::<AurPackages>(&package(name)).cloned()
}

#[test]
fn a_queued_build_starts_one_read_that_names_it() {
    let mut changes = ChangeSet::default();
    queue(&mut changes, "octopi-git");
    let mut reads = OrderReads::default();

    assert_eq!(
        reads.ask(&changes, Ask::Waiting),
        Some(vec![package("octopi-git")])
    );
    assert!(reads.running());
    assert_eq!(reads.ask(&changes, Ask::Waiting), None);
}

#[test]
fn the_order_lands_and_the_build_is_built() {
    let mut changes = ChangeSet::default();
    queue(&mut changes, "octopi-git");
    let snapshot = snapshot();
    let mut reads = OrderReads::default();
    reads.ask(&changes, Ask::Waiting);

    reads.landed(
        &mut changes,
        &snapshot,
        orders_of(&["octopi-git"], &octopi(), 1),
    );

    assert!(!reads.running());
    assert!(matches!(
        wish(&changes, "octopi-git"),
        Some(AurWish::Built(_))
    ));
    assert_eq!(reads.ask(&changes, Ask::Waiting), None);
}

#[test]
fn a_build_queued_during_a_read_is_read_with_the_others_under_one_run() {
    let mut changes = ChangeSet::default();
    queue(&mut changes, "octopi-git");
    let snapshot = snapshot();
    let mut reads = OrderReads::default();
    reads.ask(&changes, Ask::Waiting);

    queue(&mut changes, "aur-sync-vote");
    assert_eq!(
        reads.ask(&changes, Ask::Waiting),
        None,
        "one read at a time"
    );

    reads.landed(
        &mut changes,
        &snapshot,
        orders_of(&["octopi-git"], &octopi(), 1),
    );
    assert_eq!(
        reads.ask(&changes, Ask::Waiting),
        Some(vec![package("aur-sync-vote"), package("octopi-git")]),
        "the second read names every build, so both share its run"
    );

    reads.landed(
        &mut changes,
        &snapshot,
        orders_of(&["octopi-git", "aur-sync-vote"], &octopi(), 2),
    );

    let runs: Vec<String> = ["octopi-git", "aur-sync-vote"]
        .iter()
        .map(|name| match wish(&changes, name) {
            Some(AurWish::Built(order)) => order.run.as_str().to_owned(),
            other => panic!("{name} is not built: {other:?}"),
        })
        .collect();

    assert_eq!(runs, ["2", "2"]);
}

#[test]
fn an_unread_order_stays_waiting_and_a_build_the_aur_lacks_leaves_the_queue() {
    let source = FakeAurOrders::new(vec![
        ("octopi-git", Err("paru did not run")),
        ("no-such-package-toolbox", Ok(MISSING_STDOUT)),
    ]);

    let mut changes = ChangeSet::default();
    queue(&mut changes, "octopi-git");
    queue(&mut changes, "no-such-package-toolbox");
    let snapshot = snapshot();
    let mut reads = OrderReads::default();
    reads.ask(&changes, Ask::Waiting);

    reads.landed(
        &mut changes,
        &snapshot,
        orders_of(&["octopi-git", "no-such-package-toolbox"], &source, 1),
    );

    assert!(matches!(
        wish(&changes, "octopi-git"),
        Some(AurWish::Waiting)
    ));
    assert!(matches!(
        reads.missing(),
        [(name, NoOrder::Unread(_))] if *name == package("octopi-git")
    ));
    assert_eq!(reads.ask(&changes, Ask::Waiting), None);

    assert_eq!(wish(&changes, "no-such-package-toolbox"), None);
    assert_eq!(reads.take_dropped(), [package("no-such-package-toolbox")]);
    assert_eq!(reads.take_dropped(), []);
}

#[test]
fn read_again_asks_for_every_build_even_one_already_read() {
    let source = FakeAurOrders::new(vec![("octopi-git", Ok(OCTOPI_GIT_STDOUT))]);
    let mut changes = ChangeSet::default();
    queue(&mut changes, "octopi-git");
    let snapshot = snapshot();
    let mut reads = OrderReads::default();
    reads.ask(&changes, Ask::Waiting);
    reads.landed(
        &mut changes,
        &snapshot,
        orders_of(&["octopi-git"], &source, 1),
    );

    assert_eq!(
        reads.ask(&changes, Ask::Every),
        Some(vec![package("octopi-git")])
    );
}

#[test]
fn an_apply_read_names_waiting_and_built_builds() {
    let mut changes = ChangeSet::default();
    queue(&mut changes, "octopi-git");
    let snapshot = snapshot();
    let mut reads = OrderReads::default();
    reads.ask(&changes, Ask::Waiting);
    reads.landed(
        &mut changes,
        &snapshot,
        orders_of(&["octopi-git"], &octopi(), 1),
    );
    queue(&mut changes, "aur-sync-vote");

    assert_eq!(
        reads.ask(&changes, Ask::Every),
        Some(vec![package("aur-sync-vote"), package("octopi-git")])
    );
}

#[test]
fn no_read_starts_without_a_queued_build() {
    let mut reads = OrderReads::default();
    assert_eq!(reads.ask(&ChangeSet::default(), Ask::Waiting), None);
    assert_eq!(reads.ask(&ChangeSet::default(), Ask::Every), None);
    assert!(!reads.running());
}

#[test]
fn a_package_removed_while_its_read_runs_is_not_put_back() {
    let mut changes = ChangeSet::default();
    queue(&mut changes, "octopi-git");
    let snapshot = snapshot();
    let mut reads = OrderReads::default();
    reads.ask(&changes, Ask::Waiting);

    toggle(&package("octopi-git"), Toggle::Off, &snapshot, &mut changes).unwrap();
    reads.landed(
        &mut changes,
        &snapshot,
        orders_of(&["octopi-git"], &octopi(), 1),
    );

    assert_eq!(wish(&changes, "octopi-git"), None);
    assert!(reads.missing().is_empty());
}

#[test]
fn a_failed_start_frees_the_read_without_orders() {
    let mut changes = ChangeSet::default();
    queue(&mut changes, "octopi-git");
    let mut reads = OrderReads::default();
    reads.ask(&changes, Ask::Waiting);

    reads.failed();

    assert!(!reads.running());
    assert_eq!(
        reads.ask(&changes, Ask::Waiting),
        None,
        "the build is not asked again on its own"
    );
    assert_eq!(
        reads.ask(&changes, Ask::Every),
        Some(vec![package("octopi-git")])
    );
}

#[test]
fn a_landed_read_says_whether_it_was_asked_for_every_build() {
    let mut changes = ChangeSet::default();
    queue(&mut changes, "octopi-git");
    let snapshot = snapshot();
    let mut reads = OrderReads::default();

    reads.ask(&changes, Ask::Every);
    let landed = reads.landed(
        &mut changes,
        &snapshot,
        orders_of(&["octopi-git"], &octopi(), 1),
    );

    assert_eq!(landed, Some(Ask::Every));

    reads.ask(&changes, Ask::Every);
    assert_eq!(reads.failed(), Some(Ask::Every));
    assert_eq!(reads.failed(), None, "no read runs");
}

#[test]
fn the_revision_moves_when_the_reasons_a_build_waits_change_and_only_then() {
    let source = FakeAurOrders::new(vec![("octopi-git", Err("paru did not run"))]);
    let mut changes = ChangeSet::default();
    queue(&mut changes, "octopi-git");
    let snapshot = snapshot();
    let mut reads = OrderReads::default();
    let start = reads.revision();
    reads.ask(&changes, Ask::Waiting);

    reads.landed(
        &mut changes,
        &snapshot,
        orders_of(&["octopi-git"], &source, 1),
    );
    let landed = reads.revision();
    reads.ask(&changes, Ask::Waiting);
    let asked = reads.revision();
    toggle(&package("octopi-git"), Toggle::Off, &snapshot, &mut changes).unwrap();
    reads.ask(&changes, Ask::Waiting);

    assert_ne!(landed, start);
    assert_eq!(asked, landed);
    assert!(reads.missing().is_empty());
    assert_ne!(reads.revision(), asked);
}

/// Lands a read of `ask` that could not ask paru, after one that could.
fn wish_after_a_failed_second_read(ask: Ask) -> Option<AurWish> {
    let mut changes = ChangeSet::default();
    queue(&mut changes, "octopi-git");
    let snapshot = snapshot();
    let mut reads = OrderReads::default();
    reads.ask(&changes, Ask::Waiting);
    reads.landed(
        &mut changes,
        &snapshot,
        orders_of(&["octopi-git"], &octopi(), 1),
    );

    queue(&mut changes, "aur-sync-vote");
    reads.ask(&changes, ask);
    let source = FakeAurOrders::new(vec![
        ("octopi-git", Err("paru did not run")),
        ("aur-sync-vote", Err("paru did not run")),
    ]);

    reads.landed(
        &mut changes,
        &snapshot,
        orders_of(&["octopi-git", "aur-sync-vote"], &source, 2),
    );

    assert!(matches!(
        wish(&changes, "aur-sync-vote"),
        Some(AurWish::Waiting)
    ));
    wish(&changes, "octopi-git")
}

/// The next apply reads it again anyway.
#[test]
fn a_build_keeps_its_order_when_the_read_for_another_one_fails() {
    assert!(matches!(
        wish_after_a_failed_second_read(Ask::Waiting),
        Some(AurWish::Built(_))
    ));
}

#[test]
fn an_apply_takes_no_order_of_an_earlier_read() {
    assert!(matches!(
        wish_after_a_failed_second_read(Ask::Every),
        Some(AurWish::Waiting)
    ));
}
