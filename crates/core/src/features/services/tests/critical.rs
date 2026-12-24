use toolbox_plan::{Toggle, UnitName, UnitOperation};

use super::super::{UnitWish, asks_first, wish_asks_first};

fn unit(name: &str) -> UnitName {
    name.parse().unwrap()
}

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
