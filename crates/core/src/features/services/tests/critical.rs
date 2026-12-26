use toolbox_plan::{Toggle, UnitOperation};

use super::super::{Answer, Unasked, UnitWish, asks_first, wish_asks_first};
use crate::domains::{SystemUnitMasks, SystemUnits, UserUnitMasks, UserUnits};
use crate::test_support::unit;
use crate::{ChangeSet, Snapshot, SummaryCode};

#[test]
fn stopping_what_the_session_lives_on_asks_first() {
    for name in [
        "display-manager.service",
        "sddm.service",
        "gdm.service",
        "graphical.target",
        "NetworkManager.service",
        "polkit.service",
        "dbus.service",
        "dbus-broker.service",
        "systemd-logind.service",
    ] {
        let unit = unit(name);

        for wish in [UnitWish::Masked(Toggle::On), UnitWish::AtBoot(Toggle::Off)] {
            assert!(wish_asks_first(wish, &unit), "{name} {wish:?}");
        }

        for wish in [UnitWish::Masked(Toggle::Off), UnitWish::AtBoot(Toggle::On)] {
            assert!(!wish_asks_first(wish, &unit), "{name} {wish:?}");
        }

        assert!(asks_first(UnitOperation::Stop, &unit), "{name}");
        assert!(asks_first(UnitOperation::Restart, &unit), "{name}");
        assert!(!asks_first(UnitOperation::Start, &unit), "{name}");
    }

    let bluetooth = unit("bluetooth.service");
    assert!(!wish_asks_first(UnitWish::AtBoot(Toggle::Off), &bluetooth));
    assert!(!asks_first(UnitOperation::Stop, &bluetooth));
}

/// Both scopes, masks and At boot, and nothing else of the queue.
#[test]
fn apply_asks_about_every_queued_change_that_stops_the_session() {
    let empty = Snapshot::default();
    let mut changes = ChangeSet::default();
    changes.want::<SystemUnits>(unit("sddm.service"), Toggle::Off, &empty);
    changes.want::<SystemUnits>(unit("polkit.service"), Toggle::On, &empty);
    changes.want::<SystemUnitMasks>(unit("systemd-logind.service"), Toggle::On, &empty);
    changes.want::<SystemUnitMasks>(unit("bluetooth.service"), Toggle::On, &empty);
    changes.want::<UserUnits>(unit("dbus.service"), Toggle::Off, &empty);
    changes.want::<UserUnitMasks>(unit("dbus-broker.service"), Toggle::On, &empty);
    changes.want::<UserUnitMasks>(unit("sddm.service"), Toggle::Off, &empty);

    let unasked = Unasked::of(&changes);
    let asked: Vec<(&str, SummaryCode)> = unasked
        .asks()
        .iter()
        .map(|change| (change.unit.as_str(), change.summary.code))
        .collect();

    assert_eq!(
        asked,
        [
            ("sddm.service", SummaryCode::UnitDisable),
            ("systemd-logind.service", SummaryCode::UnitMask),
            ("dbus.service", SummaryCode::UserUnitDisable),
            ("dbus-broker.service", SummaryCode::UserUnitMask),
        ]
    );
}

#[test]
fn the_steps_come_out_only_once_nothing_is_left_to_ask() {
    let empty = Snapshot::default();
    let mut changes = ChangeSet::default();
    changes.want::<SystemUnitMasks>(unit("bluetooth.service"), Toggle::On, &empty);
    assert!(Unasked::of(&changes).agreed(Answer::Missing).is_some());

    changes.want::<SystemUnits>(unit("sddm.service"), Toggle::Off, &empty);
    assert_eq!(Unasked::of(&changes).agreed(Answer::Missing), None);
    assert_eq!(
        Unasked::of(&changes).agreed(Answer::Given),
        Some(crate::plan(&changes))
    );
}
