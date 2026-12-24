//! Each unit wish lands in the domain of its kind and scope.

use toolbox_plan::{Toggle, UnitScope};
use toolbox_state::services::UnitMask;

use super::super::{ControlRefusal, UnitNow, UnitWish, WishRefusal, queue};
use crate::domains::{SystemUnitMasks, SystemUnits, UserUnitMasks, UserUnits};
use crate::test_support::unit;
use crate::{ChangeSet, Snapshot};

fn queued(scope: UnitScope, wish: UnitWish) -> ChangeSet {
    let mut changes = ChangeSet::default();
    let sshd = UnitNow {
        scope,
        ..sshd(false)
    };

    queue(&mut changes, sshd, wish, &Snapshot::default()).unwrap();
    changes
}

/// Neither front end can queue what the page refuses.
#[test]
fn a_refused_wish_leaves_the_queue_as_it_is() {
    let mut changes = queued(UnitScope::System, UnitWish::Masked(Toggle::On));
    let before = changes.to_saved();

    let refused = queue(
        &mut changes,
        sshd(false),
        UnitWish::AtBoot(Toggle::On),
        &Snapshot::default(),
    );

    assert_eq!(
        refused,
        Err(WishRefusal::Unit(ControlRefusal::MaskedAtBoot))
    );
    assert_eq!(changes.to_saved(), before);
}

#[test]
fn boot_and_mask_wishes_go_to_their_scopes_domain() {
    let name = unit("sshd.service");
    let on = Some(&Toggle::On);

    assert_eq!(
        queued(UnitScope::System, UnitWish::AtBoot(Toggle::On)).wish::<SystemUnits>(&name),
        on
    );
    assert_eq!(
        queued(UnitScope::User, UnitWish::AtBoot(Toggle::On)).wish::<UserUnits>(&name),
        on
    );
    assert_eq!(
        queued(UnitScope::System, UnitWish::Masked(Toggle::On)).wish::<SystemUnitMasks>(&name),
        on
    );
    assert_eq!(
        queued(UnitScope::User, UnitWish::Masked(Toggle::On)).wish::<UserUnitMasks>(&name),
        on
    );
}

fn sshd(masked: bool) -> UnitNow {
    UnitNow {
        scope: UnitScope::System,
        name: unit("sshd.service"),
        mask: if masked {
            UnitMask::Lasting
        } else {
            UnitMask::Off
        },
        own_file: false,
    }
}

/// A wish is judged by the mask the unit has once the queue is applied,
/// the one the page shows.
#[test]
fn a_boot_wish_is_judged_by_the_mask_after_the_queue() {
    let enable = UnitWish::AtBoot(Toggle::On);
    let unmask = queued(UnitScope::System, UnitWish::Masked(Toggle::Off));
    let mask = queued(UnitScope::System, UnitWish::Masked(Toggle::On));

    assert_eq!(
        sshd(true).wish_refusal(enable, &ChangeSet::default()),
        Some(ControlRefusal::MaskedAtBoot)
    );
    assert_eq!(sshd(true).wish_refusal(enable, &unmask), None);
    assert_eq!(
        sshd(false).wish_refusal(enable, &mask),
        Some(ControlRefusal::MaskedAtBoot)
    );
    assert_eq!(
        sshd(false).wish_refusal(enable, &ChangeSet::default()),
        None
    );
}

/// The user's queue holds the user's units, so a system unit of the same
/// name keeps its own mask.
#[test]
fn a_queued_mask_counts_for_its_scope_only() {
    let user_mask = queued(UnitScope::User, UnitWish::Masked(Toggle::On));

    assert_eq!(
        sshd(false).wish_refusal(UnitWish::AtBoot(Toggle::On), &user_mask),
        None
    );
}

#[test]
fn a_unit_with_its_own_file_where_the_mask_goes_is_not_masked() {
    let own = UnitNow {
        own_file: true,
        ..sshd(false)
    };

    assert_eq!(
        own.wish_refusal(UnitWish::Masked(Toggle::On), &ChangeSet::default()),
        Some(ControlRefusal::OwnFile)
    );
}

/// systemd refuses to enable a masked unit, and the mask goes first.
#[test]
fn a_unit_that_starts_with_apply_is_not_masked() {
    let mask = UnitWish::Masked(Toggle::On);
    let enable = queued(UnitScope::System, UnitWish::AtBoot(Toggle::On));
    let disable = queued(UnitScope::System, UnitWish::AtBoot(Toggle::Off));
    let user_enable = queued(UnitScope::User, UnitWish::AtBoot(Toggle::On));

    assert_eq!(
        sshd(false).wish_refusal(mask, &enable),
        Some(ControlRefusal::StartsWithApply)
    );
    assert_eq!(sshd(false).wish_refusal(mask, &disable), None);
    assert_eq!(sshd(false).wish_refusal(mask, &user_enable), None);
}
