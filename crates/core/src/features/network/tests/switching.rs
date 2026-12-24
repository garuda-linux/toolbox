//! Loading and unloading at once, as the drivers list's button offers it.

use toolbox_plan::{DriverKind, Toggle, WifiBackend};
use toolbox_state::settings::CurrentWifiBackend;

use super::drivers::{facts, module};
use crate::Snapshot;
use crate::features::network::{
    SwitchRefusal, driver_kind, plan_load, plan_switch, plan_unload, switches_drivers,
};

/// NetworkManager is installed.
fn managed() -> Snapshot {
    let mut snapshot = Snapshot::default();

    snapshot.insert(CurrentWifiBackend(WifiBackend::Iwd));
    snapshot
}

#[test]
fn a_listed_driver_loads_when_it_is_not_loaded_and_unloads_when_it_is() {
    let facts = facts(Vec::new());

    assert_eq!(
        plan_switch(&module("mt76-usb"), Toggle::On, &facts, &managed()),
        Ok(plan_load(&module("mt76-usb"), DriverKind::Wireless))
    );
    assert_eq!(
        plan_switch(&module("r8169"), Toggle::Off, &facts, &managed()),
        Ok(plan_unload(&module("r8169")))
    );
}

/// `dummy` lives right in `kernel/drivers/net`, no wireless driver, so
/// its load leaves the wireless stack alone.
#[test]
fn a_driver_outside_the_wireless_folder_loads_without_the_wireless_steps() {
    let facts = facts(Vec::new());

    assert_eq!(
        plan_switch(&module("dummy"), Toggle::On, &facts, &managed()),
        Ok(plan_load(&module("dummy"), DriverKind::Other))
    );
    assert_eq!(
        driver_kind(&module("dummy"), None),
        DriverKind::Wireless,
        "unread modules load as before"
    );
}

#[test]
fn drivers_are_switched_only_where_network_manager_is_installed() {
    let mut snapshot = Snapshot::default();
    assert!(!switches_drivers(&snapshot));
    assert_eq!(
        plan_switch(
            &module("mt76-usb"),
            Toggle::On,
            &facts(Vec::new()),
            &snapshot
        ),
        Err(SwitchRefusal::NoNetworkManager)
    );

    snapshot.insert(CurrentWifiBackend(WifiBackend::Iwd));
    assert!(switches_drivers(&snapshot));
}

#[test]
fn a_driver_already_in_that_state_is_nothing_to_do() {
    let facts = facts(Vec::new());

    assert_eq!(
        plan_switch(&module("r8169"), Toggle::On, &facts, &managed()),
        Err(SwitchRefusal::AlreadyLoaded)
    );
    assert_eq!(
        plan_switch(&module("mt76-usb"), Toggle::Off, &facts, &managed()),
        Err(SwitchRefusal::NotLoaded)
    );
}

/// The list holds network drivers only, so the button never names others.
#[test]
fn a_module_the_list_lacks_is_refused() {
    assert_eq!(
        plan_switch(
            &module("snd_hda_intel"),
            Toggle::On,
            &facts(Vec::new()),
            &managed()
        ),
        Err(SwitchRefusal::NotListed)
    );
}
