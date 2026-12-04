use core::cell::Cell;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use toolbox_cli::Exit;
use toolbox_core::domains::{AccountLocks, AurPackages, AurWish};
use toolbox_core::features::boot::set_loader;
use toolbox_core::features::packages::aur::{AurNames, needing_orders};
use toolbox_core::features::{Guard, Refusal};
use toolbox_core::testing::Queue as _;
use toolbox_core::{ChangeSet, SavedChanges};
use toolbox_plan::sdboot::{LoaderSetting, LoaderSettings};
use toolbox_plan::{PackageName, Toggle, UserName};
use toolbox_services::unprobed::UnprobedReads;
use toolbox_state::Snapshot;
use toolbox_state::accounts::{AccountLockFlags, Accounts, CurrentUser};
use toolbox_state::boot::CurrentLoader;
use toolbox_state::testing::aur::order::OCTOPI_GIT_STDOUT;
use toolbox_system::testing::aur_orders::FakeAurOrders;

use super::{after, checked, filled, refused, sudo_waits};
use crate::out::{Json, Out, OutputSettings};

/// Answers what it was given and counts how often it was asked.
#[derive(Default)]
struct Reads {
    locks: Option<AccountLockFlags>,
    names: Option<Arc<AurNames>>,
    loader: Option<CurrentLoader>,
    asked_locks: Cell<usize>,
    asked_names: Cell<usize>,
    asked_loader: Cell<usize>,
}

impl UnprobedReads for Reads {
    fn locks(&self) -> Option<AccountLockFlags> {
        self.asked_locks.set(self.asked_locks.get() + 1);
        self.locks.clone()
    }

    fn aur_names(&self) -> Option<Arc<AurNames>> {
        self.asked_names.set(self.asked_names.get() + 1);
        self.names.clone()
    }

    fn loader(&self) -> Option<CurrentLoader> {
        self.asked_loader.set(self.asked_loader.get() + 1);
        self.loader.clone()
    }
}

fn loader_change() -> ChangeSet {
    let mut changes = ChangeSet::default();
    set_loader(
        LoaderSetting::Timeout(None),
        &mut changes,
        &Snapshot::default(),
    );
    changes
}

fn user(name: &str) -> UserName {
    UserName::new(name).unwrap()
}

/// What the probe gives the account guards, without the lock flags.
fn system() -> Snapshot {
    let mut snapshot = Snapshot::default();
    snapshot.insert(Accounts::default());
    snapshot.insert(CurrentUser(user("ada")));
    snapshot
}

/// A lock of an account the system does not have, so a guard that runs
/// drops it.
fn lock() -> SavedChanges {
    let mut changes = ChangeSet::default();
    changes.want::<AccountLocks>(user("ghost"), Toggle::On, &Snapshot::default());
    changes.to_saved()
}

fn build() -> SavedChanges {
    let mut changes = ChangeSet::default();
    let package = PackageName::new("yay-bin").unwrap();
    changes.want::<AurPackages>(package, AurWish::Paru, &Snapshot::default());
    changes.to_saved()
}

#[test]
fn a_restored_lock_reads_the_flags_and_meets_its_guard() {
    let reads = Reads {
        locks: Some(AccountLockFlags(BTreeMap::new())),
        ..Reads::default()
    };

    let changes = checked(&lock(), &system(), &reads).unwrap();

    assert!(changes.is_empty(), "the guard drops the unknown account");
    assert_eq!(reads.asked_locks.get(), 1);
    assert_eq!(reads.asked_names.get(), 0);
}

/// Fails closed: without the flags nothing checked the lock, so nothing runs.
#[test]
fn a_restored_lock_without_the_flags_is_refused() {
    let reads = Reads::default();

    assert_eq!(
        checked(&lock(), &system(), &reads).err(),
        Some(Refusal::GuardsWaiting {
            guard: Guard::UserLocks
        })
    );
}

#[test]
fn a_restored_build_reads_the_names_of_the_aur() {
    let reads = Reads {
        names: Some(Arc::new(AurNames {
            names: BTreeSet::new(),
            ..AurNames::default()
        })),
        ..Reads::default()
    };

    let changes = checked(&build(), &system(), &reads).unwrap();

    assert!(changes.is_empty(), "the AUR has no such package");
    assert_eq!(reads.asked_names.get(), 1);
    assert_eq!(reads.asked_locks.get(), 0);
}

/// No guard checks the loader, so `checked` leaves the helper alone.
#[test]
fn a_restored_loader_change_reads_nothing_before_the_run() {
    let reads = Reads::default();

    let changes = checked(&loader_change().to_saved(), &system(), &reads).unwrap();

    assert_eq!(changes.len(), 1);
    assert_eq!(reads.asked_loader.get(), 0);
}

#[test]
fn after_a_run_of_a_loader_change_the_loader_joins_the_snapshot() {
    let reads = Reads {
        loader: Some(CurrentLoader(LoaderSettings::default())),
        ..Reads::default()
    };

    let snapshot = after(system(), &loader_change(), &reads);

    assert!(snapshot.part::<CurrentLoader>().is_some());
    assert_eq!(reads.asked_loader.get(), 1);
    assert_eq!(reads.asked_locks.get() + reads.asked_names.get(), 0);
}

#[test]
fn after_a_run_without_a_loader_change_nothing_is_read() {
    let reads = Reads::default();

    after(system(), &ChangeSet::default(), &reads);

    assert_eq!(reads.asked_loader.get(), 0);
}

#[test]
fn a_refusal_names_what_is_missing_and_exits_unavailable() {
    let mut out = Vec::new();
    let settings = OutputSettings {
        json: Json::Lines,
        ..OutputSettings::default()
    };

    let exit = refused(
        Refusal::GuardsWaiting {
            guard: Guard::AurPackages,
        },
        &mut Out::new(&mut out, settings),
    );

    let said = String::from_utf8(out).unwrap();
    assert_eq!(exit, Exit::Unavailable);
    assert!(said.contains("package list of the AUR"), "{said}");
    assert!(said.contains("queue remove"), "{said}");
}

fn waiting_build(names: &[&str]) -> SavedChanges {
    let mut changes = ChangeSet::default();
    for name in names {
        let package = PackageName::new(*name).unwrap();
        changes.want::<AurPackages>(package, AurWish::Waiting, &Snapshot::default());
    }

    changes.to_saved()
}

#[test]
fn a_refusal_names_the_waiting_packages_and_exits_unavailable() {
    let mut out = Vec::new();
    let settings = OutputSettings {
        json: Json::Lines,
        ..OutputSettings::default()
    };

    let names = vec![
        PackageName::new("yay-bin").unwrap(),
        PackageName::new("octopi-git").unwrap(),
    ];

    let exit = refused(
        Refusal::OrderWaits { names },
        &mut Out::new(&mut out, settings),
    );

    let said = String::from_utf8(out).unwrap();
    assert_eq!(exit, Exit::Unavailable);
    assert!(said.contains("yay-bin, octopi-git"), "{said}");
    assert!(said.contains("build order"), "{said}");
    assert!(said.contains("queue remove"), "{said}");
}

#[test]
fn a_refusal_under_json_is_one_error_line() {
    let mut out = Vec::new();
    let settings = OutputSettings {
        json: Json::Lines,
        ..OutputSettings::default()
    };

    let names = vec![PackageName::new("yay-bin").unwrap()];

    refused(
        Refusal::OrderWaits { names },
        &mut Out::new(&mut out, settings),
    );

    let said = String::from_utf8(out).unwrap();
    assert!(
        said.starts_with(r#"{"schema":1,"event":"error","message":"#),
        "{said}"
    );
    assert_eq!(said.lines().count(), 1, "{said}");
}

#[test]
fn a_build_waiting_for_its_order_is_read_before_the_plan_and_refused_without_one() {
    let reads = Reads {
        names: Some(Arc::new(AurNames {
            names: BTreeSet::from([PackageName::new("yay-bin").unwrap()]),
            ..AurNames::default()
        })),
        ..Reads::default()
    };

    let mut changes = checked(&waiting_build(&["yay-bin"]), &system(), &reads).unwrap();
    let source = FakeAurOrders::new(vec![("yay-bin", Err("paru is not installed"))]);

    let refused = filled(&mut changes, &system(), Ok(()), &source).unwrap_err();

    assert_eq!(
        refused.message(),
        "`yay-bin` has no build order: paru could not be asked\ncheck that paru runs, then try again"
    );
    assert_eq!(
        needing_orders(&changes),
        [PackageName::new("yay-bin").unwrap()]
    );
}

#[test]
fn a_build_with_its_order_is_built_before_the_plan() {
    let reads = Reads {
        names: Some(Arc::new(AurNames {
            names: BTreeSet::from([PackageName::new("octopi-git").unwrap()]),
            ..AurNames::default()
        })),
        ..Reads::default()
    };

    let saved = waiting_build(&["octopi-git"]);
    let mut changes = checked(&saved, &system(), &reads).unwrap();

    let source = FakeAurOrders::new(vec![("octopi-git", Ok(OCTOPI_GIT_STDOUT))]);

    filled(&mut changes, &system(), Ok(()), &source).unwrap();

    assert!(matches!(
        changes.wish::<AurPackages>(&PackageName::new("octopi-git").unwrap()),
        Some(AurWish::Built(_))
    ));
}

#[test]
fn under_sudo_a_waiting_build_is_refused_and_a_paru_build_is_not() {
    let mut changes = ChangeSet::default();
    changes.want::<AurPackages>(
        PackageName::new("yay-bin").unwrap(),
        AurWish::Waiting,
        &Snapshot::default(),
    );
    let refused = sudo_waits(&changes, true).unwrap_err();

    assert!(
        refused
            .message()
            .starts_with("yay-bin need the window or a polkit agent"),
        "{}",
        refused.message()
    );
    assert_eq!(sudo_waits(&changes, false), Ok(()));

    let mut paru = ChangeSet::default();
    paru.want::<AurPackages>(
        PackageName::new("yay-bin").unwrap(),
        AurWish::Paru,
        &Snapshot::default(),
    );
    assert_eq!(sudo_waits(&paru, true), Ok(()));
}
