use toolbox_cli::Exit;
use toolbox_cli::args::UnitChange;
use toolbox_core::ChangeSet;
use toolbox_plan::UnitScope;
use toolbox_state::Snapshot;
use toolbox_state::services::{ActiveState, Reload, UnitMask};

use super::super::{FoundUnit, Refused, UnitLookup, service, service_onto};
use super::unit;

/// systemd answers `File … already exists` once the step runs.
#[test]
fn a_unit_with_its_own_file_where_the_mask_goes_is_not_masked() {
    let own = UnitLookup::Found(FoundUnit {
        active: ActiveState::Inactive,
        mask: UnitMask::Off,
        own_file: true,
        reload: Reload::Unknown,
        no_boot_switch: None,
    });

    let snapshot = Snapshot::default();
    let mut changes = ChangeSet::default();

    let now = service(UnitChange::Mask, UnitScope::User, &unit(), own, &snapshot).unwrap_err();
    let queued = service_onto(
        UnitChange::Mask,
        UnitScope::User,
        &unit(),
        own,
        &snapshot,
        &mut changes,
    )
    .unwrap_err();

    for refused in [now, queued] {
        assert_eq!(refused.exit(), Exit::PageRule);
        assert!(refused.message().contains("cannot mask"), "{refused:?}");
    }

    assert!(changes.is_empty());
}

fn lookup(mask: UnitMask) -> UnitLookup {
    UnitLookup::Found(FoundUnit {
        active: ActiveState::Inactive,
        mask,
        own_file: false,
        reload: Reload::Unknown,
        no_boot_switch: None,
    })
}

fn onto(change: UnitChange, mask: UnitMask, changes: &mut ChangeSet) -> Result<(), Refused> {
    service_onto(
        change,
        UnitScope::System,
        &unit(),
        lookup(mask),
        &Snapshot::default(),
        changes,
    )
}

/// The queue's unmask goes first in the apply, as the page shows the unit.
#[test]
fn a_masked_unit_with_its_unmask_queued_is_enabled() {
    let mut changes = ChangeSet::default();
    onto(UnitChange::Unmask, UnitMask::Lasting, &mut changes).unwrap();

    onto(UnitChange::Enable, UnitMask::Lasting, &mut changes).unwrap();

    assert_eq!(changes.len(), 2);
}

#[test]
fn a_unit_with_its_mask_queued_is_not_enabled() {
    let mut changes = ChangeSet::default();
    onto(UnitChange::Mask, UnitMask::Off, &mut changes).unwrap();

    let refused = onto(UnitChange::Enable, UnitMask::Off, &mut changes).unwrap_err();

    assert_eq!(refused.exit(), Exit::PageRule);
    assert_eq!(
        refused.message(),
        "sshd.service is masked, unmask it first with `services unmask`"
    );
    assert_eq!(changes.len(), 1);
}

/// The user's own systemd needs no root to take back the user's mask.
#[test]
fn a_runtime_mask_names_the_command_of_the_units_own_systemd() {
    for (scope, command) in [
        (
            UnitScope::System,
            "sudo systemctl unmask --runtime sshd.service",
        ),
        (
            UnitScope::User,
            "systemctl --user unmask --runtime sshd.service",
        ),
    ] {
        for change in [UnitChange::Unmask, UnitChange::Start, UnitChange::Enable] {
            let refused = service(
                change,
                scope,
                &unit(),
                lookup(UnitMask::Runtime),
                &Snapshot::default(),
            )
            .unwrap_err();

            let message = refused.message();
            assert!(message.ends_with(&format!("with: {command}")), "{message}");
        }
    }
}

/// The page shows Masked in place of the At boot switch.
#[test]
fn a_masked_unit_is_neither_enabled_nor_disabled_now_or_in_the_queue() {
    let snapshot = Snapshot::default();

    for change in [UnitChange::Enable, UnitChange::Disable] {
        let now = service(
            change,
            UnitScope::System,
            &unit(),
            lookup(UnitMask::Lasting),
            &snapshot,
        )
        .unwrap_err();

        let mut changes = ChangeSet::default();
        let queued = onto(change, UnitMask::Lasting, &mut changes).unwrap_err();

        for refused in [now, queued] {
            assert_eq!(refused.exit(), Exit::PageRule);
            assert_eq!(
                refused.message(),
                "sshd.service is masked, unmask it first with `services unmask`"
            );
        }

        assert!(changes.is_empty());
    }
}

/// The mask would take a queued unmask back, which leaves the enable for a
/// masked unit.
#[test]
fn a_unit_with_its_enable_queued_is_not_masked() {
    for mask in [UnitMask::Off, UnitMask::Lasting] {
        let mut changes = ChangeSet::default();
        if mask.is_on() {
            onto(UnitChange::Unmask, mask, &mut changes).unwrap();
        }

        onto(UnitChange::Enable, mask, &mut changes).unwrap();
        let before = changes.to_saved();

        let refused = onto(UnitChange::Mask, mask, &mut changes).unwrap_err();

        assert_eq!(refused.exit(), Exit::PageRule);
        assert_eq!(
            refused.message(),
            "sshd.service is queued to start at boot, take that back first with `queue add \
             services disable`"
        );
        assert_eq!(changes.to_saved(), before);
    }
}

/// `NetworkManager-initrd.service` of an installed Garuda.
#[test]
fn a_mask_made_at_runtime_says_who_can_lift_it() {
    for change in [
        UnitChange::Start,
        UnitChange::Enable,
        UnitChange::Disable,
        UnitChange::Unmask,
    ] {
        let refused = service(
            change,
            UnitScope::System,
            &unit(),
            lookup(UnitMask::Runtime),
            &Snapshot::default(),
        )
        .unwrap_err();

        let text = refused.message();
        assert_eq!(refused.exit(), Exit::PageRule, "{change:?}");
        assert!(text.contains("masked at runtime"), "{change:?}: {text}");
        assert!(!text.contains("unmask it first"), "{change:?}: {text}");
    }
}
