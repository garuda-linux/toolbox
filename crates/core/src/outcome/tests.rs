use std::collections::BTreeSet;

use toolbox_plan::{DnsProvider, StepId, Toggle};
use toolbox_state::accounts::Accounts;
use toolbox_state::locales::EnabledLocales;
use toolbox_state::parts::{EnabledUnits, InstalledPackages};

use crate::domains::{Dns, Locales, NewGroups, Packages, SystemUnits};
use crate::test_support::{
    failed_at, group, group_name, locale_entry, outcomes, package, stopped_at, unit,
};
use crate::{ChangeSet, Outcome, Queued, Single, Snapshot, StepEnd, planned};

fn installed(names: &[&str]) -> Snapshot {
    let mut snapshot = Snapshot::default();
    snapshot.insert(InstalledPackages(
        names
            .iter()
            .map(|name| package(name))
            .collect::<BTreeSet<_>>(),
    ));
    snapshot
}

fn queued(names: &[&str]) -> ChangeSet {
    let mut changes = ChangeSet::default();
    for name in names {
        changes.want::<Packages>(package(name), Toggle::On, &Snapshot::default());
    }

    changes
}

fn want_dns(changes: &mut ChangeSet) {
    changes.want::<Dns>(Single, DnsProvider::Cloudflare, &Snapshot::default());
}

#[test]
fn a_new_change_is_untried() {
    assert_eq!(
        outcomes(&queued(&["mpv"])),
        [("mpv".to_owned(), Outcome::Untried)]
    );
}

#[test]
fn every_step_ended_well_and_the_change_succeeded() {
    let mut changes = queued(&["mpv"]);
    let (_, owners) = planned(&changes);

    changes.finished(&owners, |_| StepEnd::Well);

    assert_eq!(outcomes(&changes), [("mpv".to_owned(), Outcome::Succeeded)]);
}

/// `locale.gen` holds the locale, yet `locale-gen` never built it.
#[test]
fn a_failed_change_stays_although_the_system_shows_its_wish() {
    let german = locale_entry("de_DE.UTF-8 UTF-8");
    let mut changes = ChangeSet::default();
    changes.want::<Locales>(german.clone(), Toggle::On, &Snapshot::default());
    stopped_at(&mut changes, 2);
    let mut edited = Snapshot::default();
    edited.insert(EnabledLocales([german].into()));

    changes.reconcile(&edited);

    assert_eq!(changes.len(), 1);
}

/// pacman went on after the window was killed and installed the package.
#[test]
fn a_failed_install_leaves_once_the_package_is_there() {
    let mut changes = queued(&["mpv", "vlc"]);
    stopped_at(&mut changes, 1);

    changes.reconcile(&installed(&["mpv"]));

    assert_eq!(outcomes(&changes), [("vlc".to_owned(), failed_at(1))]);
}

#[test]
fn a_failed_change_leaves_after_an_apply_that_finished_its_plan() {
    let mut changes = queued(&["mpv"]);
    stopped_at(&mut changes, 1);
    let (_, owners) = planned(&changes);

    changes.finished(&owners, |_| StepEnd::Well);
    changes.reconcile(&installed(&["mpv"]));

    assert!(changes.is_empty());
}

#[test]
fn a_new_wish_for_the_item_makes_it_untried() {
    let mut changes = queued(&["mpv"]);
    stopped_at(&mut changes, 1);

    changes.want::<Packages>(package("mpv"), Toggle::On, &Snapshot::default());

    assert_eq!(outcomes(&changes), [("mpv".to_owned(), Outcome::Untried)]);
}

#[test]
fn a_failed_change_taken_back_is_gone() {
    let mut changes = queued(&["mpv"]);
    stopped_at(&mut changes, 1);

    assert!(changes.remove_key("packages", "mpv"));
    assert!(changes.is_empty());
}

/// Queued while the plan ran, so the plan's end tells it nothing.
#[test]
fn a_change_the_plan_did_not_carry_out_keeps_its_outcome() {
    let mut changes = ChangeSet::default();
    want_dns(&mut changes);
    let (_, owners) = planned(&changes);
    changes.want::<Packages>(package("mpv"), Toggle::On, &Snapshot::default());

    changes.finished(&owners, |_| StepEnd::Badly);

    assert_eq!(
        outcomes(&changes),
        [
            ("mpv".to_owned(), Outcome::Untried),
            ("dns".to_owned(), failed_at(1)),
        ]
    );
}

/// The install failed, so the DNS step never came to run.
#[test]
fn a_change_whose_steps_never_ran_is_told_apart() {
    let mut changes = queued(&["mpv"]);
    want_dns(&mut changes);

    stopped_at(&mut changes, 1);

    assert_eq!(
        outcomes(&changes),
        [
            ("mpv".to_owned(), failed_at(1)),
            ("dns".to_owned(), Outcome::NotRun),
        ]
    );
    assert_eq!(changes.to_saved().changes[1].outcome, Outcome::NotRun);
}

#[test]
fn a_change_behind_a_failed_step_did_not_run() {
    let mut changes = queued(&["sl"]);
    want_dns(&mut changes);

    stopped_at(&mut changes, 1);

    assert_eq!(
        outcomes(&changes),
        [
            ("sl".to_owned(), failed_at(1)),
            ("dns".to_owned(), Outcome::NotRun),
        ]
    );

    stopped_at(&mut changes, 2);
    stopped_at(&mut changes, 1);

    assert_eq!(
        outcomes(&changes)[1],
        ("dns".to_owned(), failed_at(2)),
        "what it left half done stays so"
    );
}

#[test]
fn the_first_step_that_did_not_end_well_is_named() {
    let mut changes = queued(&["mpv", "vlc"]);
    want_dns(&mut changes);
    let (plan, owners) = planned(&changes);
    assert_eq!(plan.steps().len(), 2);

    changes.finished(&owners, |step| {
        if step == StepId::new(1) {
            StepEnd::Well
        } else {
            StepEnd::Badly
        }
    });

    assert_eq!(
        outcomes(&changes),
        [
            ("mpv".to_owned(), Outcome::Succeeded),
            ("vlc".to_owned(), Outcome::Succeeded),
            ("dns".to_owned(), failed_at(2)),
        ]
    );
}

fn with_groups(names: &[&str]) -> Snapshot {
    let mut snapshot = Snapshot::default();
    snapshot.insert(Accounts {
        users: Vec::new(),
        groups: names.iter().map(|name| group(name, 900, &[])).collect(),
    });
    snapshot
}

fn enabled(units: &[&str]) -> Snapshot {
    let mut snapshot = Snapshot::default();
    snapshot.insert(EnabledUnits(units.iter().map(|name| unit(name)).collect()));
    snapshot
}

fn groups(names: &[&str]) -> ChangeSet {
    let mut changes = ChangeSet::default();
    for name in names {
        changes.want::<NewGroups>(group_name(name), Queued, &Snapshot::default());
    }

    changes
}

/// Somebody else made the second group while the plan ran.
#[test]
fn a_change_before_the_failed_step_of_its_kind_is_done() {
    let mut changes = groups(&["media", "scan", "tv"]);

    stopped_at(&mut changes, 2);

    assert_eq!(
        outcomes(&changes),
        [
            ("media".to_owned(), Outcome::Succeeded),
            ("scan".to_owned(), failed_at(2)),
            ("tv".to_owned(), Outcome::NotRun),
        ]
    );

    changes.reconcile(&with_groups(&["media", "scan"]));

    assert_eq!(outcomes(&changes), [("tv".to_owned(), Outcome::NotRun)]);
}

#[test]
fn a_service_switched_off_before_a_failed_enable_is_done() {
    let mut changes = ChangeSet::default();
    changes.want::<SystemUnits>(
        unit("cups.service"),
        Toggle::Off,
        &enabled(&["cups.service"]),
    );
    changes.want::<SystemUnits>(unit("sshd.service"), Toggle::On, &Snapshot::default());

    stopped_at(&mut changes, 2);
    changes.reconcile(&enabled(&[]));

    assert_eq!(
        outcomes(&changes),
        [("sshd.service".to_owned(), failed_at(2))]
    );
}
