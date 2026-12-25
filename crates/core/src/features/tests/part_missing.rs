//! The probe is over and a guard's part is not there. It never comes then,
//! so its changes leave the queue with a reason. Account changes stay after a
//! failed read, as one of a file like `/etc/passwd` passes.

use serde_json::{Value, json};
use strum::IntoEnumIterator as _;
use toolbox_state::probes::{FailedProbes, Probe};

use crate::features::{Guard, Unchecked};
use crate::test_support::restore_saved;
use crate::{ChangeSet, Snapshot};

/// The AUR's copy is no part of a probe and comes on demand.
const WAITING: [Guard; 1] = [Guard::AurPackages];

/// The guards that wait for the next read after a failed one.
const HELD: [Guard; 3] = [Guard::Users, Guard::Memberships, Guard::UserLocks];

type Saved = (&'static str, Value, Value);

type Row = (Guard, Probe, Vec<Saved>);

fn sdboot_theme() -> Saved {
    (
        "sdboot-kernel",
        json!("plymouth-theme"),
        json!({ "key": "plymouth-theme", "value": "spinner" }),
    )
}

/// Each guard with the probe of its part and a change of each domain it
/// drops without the part.
fn rows() -> Vec<Row> {
    let mut rows = Vec::from(account_rows());
    rows.extend(boot_and_module_rows());
    rows.extend(package_and_locale_rows());
    rows
}

fn account_rows() -> [Row; 3] {
    let removal = json!({ "home": "keep", "account": null });
    let makers = json!({ "user": "grace", "group": "makers" });

    [
        (
            Guard::Users,
            Probe::Accounts,
            vec![
                ("removed-users", json!("grace"), removal.clone()),
                ("groups", makers.clone(), json!("on")),
                ("login-shells", json!("grace"), json!("/usr/bin/fish")),
                ("full-names", json!("grace"), json!("Grace")),
                (
                    "home-folders",
                    json!("grace"),
                    json!({ "home": "/srv/grace", "files": "leave" }),
                ),
            ],
        ),
        (
            Guard::Memberships,
            Probe::Accounts,
            vec![
                ("groups", makers.clone(), json!("on")),
                ("removed-groups", json!("makers"), Value::Null),
            ],
        ),
        (
            Guard::UserLocks,
            Probe::Accounts,
            vec![
                ("removed-users", json!("grace"), removal),
                ("groups", makers, json!("on")),
                ("account-locks", json!("grace"), json!("off")),
            ],
        ),
    ]
}

fn boot_and_module_rows() -> [Row; 5] {
    [
        (
            Guard::Plymouth,
            Probe::Plymouth,
            vec![
                ("plymouth-theme", Value::Null, json!("spinner")),
                sdboot_theme(),
            ],
        ),
        (
            Guard::Grub,
            Probe::Grub,
            vec![(
                "grub-settings",
                json!("timeout"),
                json!({ "key": "timeout", "value": 9 }),
            )],
        ),
        (Guard::Grub, Probe::KernelCmdline, vec![sdboot_theme()]),
        (
            Guard::Grub,
            Probe::BootLoader,
            vec![(
                "loader-settings",
                json!("editor"),
                json!({ "key": "editor", "value": false }),
            )],
        ),
        (
            Guard::ModuleBlacklist,
            Probe::ModuleBlacklist,
            vec![("module-blacklist", json!("b43"), json!("on"))],
        ),
    ]
}

fn package_and_locale_rows() -> [Row; 5] {
    let pack = || vec![("packages", json!("firefox-i18n-de"), json!("on"))];

    [
        (
            Guard::Kernels,
            Probe::LinuxPackages,
            vec![
                ("packages", json!("linux"), json!("off")),
                ("packages", json!("linux-lts-headers"), json!("off")),
            ],
        ),
        (
            Guard::PackageRemovals,
            Probe::PackageGraph,
            vec![("packages", json!("vlc"), json!("off"))],
        ),
        (Guard::LanguagePacks, Probe::Packages, pack()),
        (Guard::LanguagePacks, Probe::SyncPackages, pack()),
        (
            Guard::Locales,
            Probe::EnabledLocales,
            vec![
                (
                    "locales",
                    json!({ "locale": "de_DE.UTF-8", "charset": "UTF-8" }),
                    json!("on"),
                ),
                (
                    "locales",
                    json!({ "locale": "fr_FR.UTF-8", "charset": "UTF-8" }),
                    json!("off"),
                ),
                ("system-locale", Value::Null, json!("de_DE.UTF-8")),
            ],
        ),
    ]
}

fn probed(failed: &[Probe]) -> Snapshot {
    let mut snapshot = Snapshot::default();
    snapshot.insert(FailedProbes::new(failed.iter().copied()));
    snapshot
}

#[test]
fn a_part_that_never_comes_drops_its_changes_with_the_reason() {
    for (guard, probe, saved) in rows() {
        for (failed, reason) in [
            (vec![probe], "changes-why-part-unread"),
            (Vec::new(), "changes-why-part-missing"),
        ] {
            if HELD.contains(&guard) && !failed.is_empty() {
                continue;
            }

            let mut changes = restore_saved(&saved);
            assert_eq!(changes.len(), saved.len(), "{guard:?}");

            let dropped = guard.recheck()(&mut changes, &probed(&failed))
                .unwrap_or_else(|| panic!("{guard:?} waits"));

            assert!(changes.is_empty(), "{guard:?}: {changes:?}");
            assert_eq!(dropped.len(), saved.len(), "{guard:?}");
            assert!(
                dropped.iter().all(|gone| gone.why.text == Some(reason)),
                "{guard:?}: {dropped:?}"
            );
            assert!(
                dropped
                    .iter()
                    .all(|gone| guard.domains().contains(&gone.domain)),
                "{guard:?}: {dropped:?}"
            );
        }
    }
}

/// A queue of installs and removals loses only what cannot be checked.
#[test]
fn packages_no_guard_has_to_check_stay_without_the_package_lists() {
    let mut changes = restore_saved(&[
        ("packages", json!("linux-lts"), json!("off")),
        ("packages", json!("vlc"), json!("off")),
        ("packages", json!("linux-zen"), json!("on")),
        ("packages", json!("firefox"), json!("on")),
        ("packages", json!("firefox-i18n-de"), json!("on")),
    ]);

    let every: Vec<Probe> = Probe::iter().collect();
    let dropped = Unchecked::all().recheck(&mut changes, &probed(&every));
    let mut gone: Vec<&str> = dropped.iter().map(|gone| gone.key.as_str()).collect();

    gone.sort_unstable();
    assert_eq!(gone, ["firefox-i18n-de", "linux-lts", "vlc"]);
    assert_eq!(changes.len(), 2);
}

#[test]
fn a_failed_read_of_the_accounts_keeps_their_changes_and_holds_them() {
    let rows = rows();
    let held = rows.iter().filter(|(guard, ..)| HELD.contains(guard));

    for (guard, probe, saved) in held {
        let mut changes = restore_saved(saved);
        let mut unchecked = Unchecked::all();

        assert_eq!(unchecked.recheck(&mut changes, &probed(&[*probe])), []);
        assert_eq!(changes.len(), saved.len(), "{guard:?}");
        assert!(unchecked.holding(&changes).any(|holds| holds == *guard));
        assert!(unchecked.ready(&changes).is_err(), "{guard:?}");
    }
}

#[test]
fn before_the_first_probe_the_same_changes_wait() {
    for (guard, _, saved) in rows() {
        let mut changes = restore_saved(&saved);

        assert_eq!(
            guard.recheck()(&mut changes, &Snapshot::default()),
            None,
            "{guard:?}"
        );
        assert_eq!(changes.len(), saved.len(), "{guard:?}");
    }
}

#[test]
fn no_other_guard_waits_once_the_probe_is_over() {
    let every: Vec<Probe> = Probe::iter().collect();
    let after_failures = HELD.into_iter().chain(WAITING).collect();

    for (failed, waiting) in [(&[][..], WAITING.to_vec()), (&every, after_failures)] {
        let mut unchecked = Unchecked::all();
        unchecked.recheck(&mut ChangeSet::default(), &probed(failed));

        assert_eq!(unchecked.waiting().collect::<Vec<_>>(), waiting);
    }
}
