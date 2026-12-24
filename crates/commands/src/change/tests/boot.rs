//! Units without an At boot state: the page shows no switch for them.

use toolbox_cli::Exit;
use toolbox_cli::args::UnitChange;
use toolbox_core::ChangeSet;
use toolbox_core::features::services::view::NoBootSwitch;
use toolbox_plan::UnitScope;
use toolbox_state::Snapshot;
use toolbox_state::services::{ActiveState, Reload, UnitMask};

use super::super::{FoundUnit, UnitLookup, service, service_onto};
use super::unit;

fn without_switch(why: NoBootSwitch) -> UnitLookup {
    UnitLookup::Found(FoundUnit {
        active: ActiveState::Active,
        mask: UnitMask::Off,
        own_file: false,
        reload: Reload::Unknown,
        no_boot_switch: Some(why),
    })
}

/// `systemctl enable` of a unit without `[Install]` says so and leaves it
/// as it was, so the plan would end as done with nothing done.
#[test]
fn a_static_or_transient_unit_is_neither_enabled_nor_disabled_now_or_in_the_queue() {
    let snapshot = Snapshot::default();

    for (why, word) in [
        (NoBootSwitch::Static, "static"),
        (NoBootSwitch::Transient, "temporary"),
    ] {
        for change in [UnitChange::Enable, UnitChange::Disable] {
            let lookup = without_switch(why);
            let now = service(change, UnitScope::System, &unit(), lookup, &snapshot).unwrap_err();
            let mut changes = ChangeSet::default();
            let queued = service_onto(
                change,
                UnitScope::User,
                &unit(),
                lookup,
                &snapshot,
                &mut changes,
            )
            .unwrap_err();

            for refused in [now, queued] {
                assert_eq!(refused.exit(), Exit::PageRule);
                assert!(refused.message().contains(word), "{refused:?}");
            }

            assert!(changes.is_empty());
        }
    }
}

#[test]
fn a_unit_without_a_boot_switch_still_starts_and_masks() {
    let snapshot = Snapshot::default();
    let lookup = without_switch(NoBootSwitch::Static);

    for change in [UnitChange::Restart, UnitChange::Mask] {
        service(change, UnitScope::System, &unit(), lookup, &snapshot).unwrap();
    }
}
