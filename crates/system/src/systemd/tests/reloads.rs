use std::collections::BTreeMap;

use toolbox_plan::UnitName;
use toolbox_state::services::Reload;

use super::super::{reload_asked, with_reloads};
use super::{captured_infos, captured_units, found};

/// Only a running unit reloads, so only the Lima's running ones are asked.
#[test]
fn only_running_listed_units_are_asked_whether_they_reload() {
    let asked = reload_asked(&captured_units());
    let names: Vec<&str> = asked.iter().map(|(name, _)| name.as_str()).collect();
    let sshd = asked
        .iter()
        .find(|(name, _)| name.as_str() == "sshd.service")
        .map(|(_, path)| path.as_str());

    assert_eq!(sshd, Some("/org/freedesktop/systemd1/unit/sshd_2eservice"));
    assert!(!names.contains(&"toolbox-fixture-failed.service"));
    assert!(!names.contains(&"systemd-firstboot.service"));
    assert!(
        names
            .iter()
            .all(|name| name.ends_with(".service") || name.ends_with(".socket"))
    );
}

/// Each answer lands on its unit, the others stay unknown.
#[test]
fn the_reload_answers_land_on_their_units() {
    let mut infos = captured_infos();
    let reloads = BTreeMap::from([(UnitName::new("sshd.service").unwrap(), Reload::Unsupported)]);

    with_reloads(&mut infos, &reloads);

    assert_eq!(
        found(&infos, "sshd.service").map(|info| info.reload),
        Some(Reload::Unsupported)
    );
    assert_eq!(
        found(&infos, "getty@tty1.service").map(|info| info.reload),
        Some(Reload::Unknown)
    );
}
