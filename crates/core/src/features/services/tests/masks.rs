//! Which restored masks leave the queue, as the page would refuse them.

use toolbox_plan::Toggle;
use toolbox_state::parts::{MaskLimits, SystemMaskLimits, UserMaskLimits};
use toolbox_state::probes::{FailedProbes, Probe};

use crate::domains::{SystemUnitMasks, SystemUnits, UserUnitMasks, UserUnits};
use crate::features::Unchecked;
use crate::test_support::unit;
use crate::{ChangeSet, Domain as _, Snapshot};

const CRITICAL: &str = "NetworkManager.service";

fn masks(name: &str, wish: Toggle) -> ChangeSet {
    let empty = Snapshot::default();
    let mut changes = ChangeSet::default();

    changes.want::<SystemUnitMasks>(unit(name), wish, &empty);
    changes.want::<UserUnitMasks>(unit(name), wish, &empty);
    changes
}

fn read(limits: &MaskLimits) -> Snapshot {
    let mut snapshot = Snapshot::default();

    snapshot.insert(FailedProbes::default());
    snapshot.insert(SystemMaskLimits(limits.clone()));
    snapshot.insert(UserMaskLimits(limits.clone()));
    snapshot
}

/// The domains that dropped a change and the text that says why.
fn dropped(changes: &mut ChangeSet, limits: &MaskLimits) -> Vec<(&'static str, &'static str)> {
    Unchecked::all()
        .recheck(changes, &read(limits))
        .into_iter()
        .map(|gone| (gone.domain, gone.why.text.unwrap()))
        .collect()
}

fn in_both_scopes(text: &'static str) -> [(&'static str, &'static str); 2] {
    [(SystemUnitMasks::ID, text), (UserUnitMasks::ID, text)]
}

/// An alias under any name of its own, also an instance of an aliased
/// template. The page lists neither.
#[test]
fn a_mask_of_an_alias_leaves_and_its_unmask_stays() {
    let limits = MaskLimits {
        aliases: [
            unit("dbus-org.freedesktop.login1.service"),
            unit("autovt@.service"),
        ]
        .into(),
        ..MaskLimits::default()
    };

    for alias in ["dbus-org.freedesktop.login1.service", "autovt@tty1.service"] {
        assert_eq!(
            dropped(&mut masks(alias, Toggle::On), &limits),
            in_both_scopes("changes-why-unit-alias"),
            "{alias}"
        );
        assert_eq!(dropped(&mut masks(alias, Toggle::Off), &limits), []);
    }

    assert_eq!(
        dropped(&mut masks("getty@tty1.service", Toggle::On), &limits),
        []
    );
}

/// The page lists services, sockets and timers. A mask of `default.target`
/// keeps the system from booting.
#[test]
fn a_mask_of_a_type_the_page_never_lists_leaves() {
    for name in ["default.target", "sysinit.target", "home.mount"] {
        assert_eq!(
            dropped(&mut masks(name, Toggle::On), &MaskLimits::default()),
            in_both_scopes("changes-why-unit-type"),
            "{name}"
        );
        assert_eq!(
            dropped(&mut masks(name, Toggle::Off), &MaskLimits::default()),
            []
        );
    }

    for name in ["cups.service", "cups.socket", "fstrim.timer"] {
        assert_eq!(
            dropped(&mut masks(name, Toggle::On), &MaskLimits::default()),
            []
        );
    }
}

/// The page asked about it already, or Apply asks.
#[test]
fn a_mask_of_what_the_session_lives_on_stays() {
    let mut changes = masks(CRITICAL, Toggle::On);

    assert_eq!(dropped(&mut changes, &MaskLimits::default()), []);
    assert_eq!(changes.len(), 2);
}

#[test]
fn every_other_mask_and_every_unmask_stays() {
    for mut changes in [
        masks("cups.service", Toggle::On),
        masks("cups.service", Toggle::Off),
        masks(CRITICAL, Toggle::Off),
    ] {
        assert_eq!(dropped(&mut changes, &MaskLimits::default()), []);
        assert_eq!(changes.len(), 2);
    }
}

#[test]
fn a_mask_over_the_units_own_file_leaves_and_its_unmask_stays() {
    let limits = MaskLimits {
        own_files: [unit("backup.service")].into(),
        ..MaskLimits::default()
    };

    assert_eq!(
        dropped(&mut masks("backup.service", Toggle::On), &limits),
        in_both_scopes("services-why-own-file")
    );
    assert_eq!(
        dropped(&mut masks("backup.service", Toggle::Off), &limits),
        []
    );
}

#[test]
fn an_unmask_that_cannot_reach_the_mask_leaves() {
    let limits = MaskLimits {
        at_runtime: [unit("cups.service")].into(),
        ..MaskLimits::default()
    };

    assert_eq!(
        dropped(&mut masks("cups.service", Toggle::Off), &limits),
        in_both_scopes("services-why-masked-at-runtime")
    );
}

/// systemd enables no masked unit.
#[test]
fn a_mask_of_a_unit_that_is_queued_to_start_leaves() {
    let empty = Snapshot::default();
    let mut changes = masks("cups.service", Toggle::On);
    changes.want::<SystemUnits>(unit("cups.service"), Toggle::On, &empty);
    changes.want::<UserUnits>(unit("cups.service"), Toggle::On, &empty);

    assert_eq!(
        dropped(&mut changes, &MaskLimits::default()),
        in_both_scopes("services-why-starts-with-apply")
    );
    assert_eq!(changes.len(), 2);
}

/// A failed listing passes, and says nothing about the unit.
#[test]
fn masks_wait_while_the_units_could_not_be_listed() {
    let mut changes = masks("cups.service", Toggle::On);
    let mut unchecked = Unchecked::all();

    let mut failed = Snapshot::default();
    failed.insert(FailedProbes::new([
        Probe::MaskedUnits,
        Probe::MaskedUserUnits,
    ]));

    for snapshot in [Snapshot::default(), failed] {
        assert_eq!(unchecked.recheck(&mut changes, &snapshot), []);
        assert!(unchecked.ready(&changes).is_err());
        assert_eq!(changes.len(), 2);
    }

    let read = read(&MaskLimits::default());
    assert_eq!(unchecked.recheck(&mut changes, &read), []);
    assert_eq!(unchecked.ready(&changes), Ok(()));
}

/// The user's own service manager may be out of reach while the system's
/// answers.
#[test]
fn a_mask_waits_for_its_own_scope_alone() {
    let mut changes = ChangeSet::default();
    changes.want::<SystemUnitMasks>(unit("cups.service"), Toggle::On, &Snapshot::default());

    let mut snapshot = Snapshot::default();
    snapshot.insert(FailedProbes::new([Probe::MaskedUserUnits]));
    snapshot.insert(SystemMaskLimits::default());

    let mut unchecked = Unchecked::all();

    assert_eq!(unchecked.recheck(&mut changes, &snapshot), []);
    assert_eq!(unchecked.ready(&changes), Ok(()));
}
