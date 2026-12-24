//! `network drivers load` and `unload`, which run at once as the drivers
//! list's button does.

use toolbox_cli::args::{Confirm, ModuleArgs};
use toolbox_plan::{Toggle, WifiBackend};
use toolbox_state::Snapshot;
use toolbox_state::network::drivers::{ModuleFacts, loaded_modules, network_modules};
use toolbox_state::settings::CurrentWifiBackend;

use super::super::{blacklist, switch};
use crate::change::Refused;

/// `/proc/modules` and `modules.dep` of a laptop whose network runs on
/// `r8169` and `mt7921e`.
const MODULES_DEP: &str = toolbox_system::testing::network::modules::BARE_METAL_MODULES_DEP;
const PROC_MODULES: &str = toolbox_system::testing::network::modules::BARE_METAL_PROC_MODULES;

fn module_args(name: &str) -> ModuleArgs {
    ModuleArgs {
        module: name.parse().unwrap(),
        confirm: Confirm::default(),
    }
}

/// The laptop's loaded modules and its kernel's network drivers.
fn laptop() -> Snapshot {
    let mut snapshot = Snapshot::default();

    snapshot.insert(ModuleFacts {
        loaded: loaded_modules(PROC_MODULES),
        modules: network_modules(MODULES_DEP),
        blacklists: Vec::new(),
    });
    snapshot.insert(CurrentWifiBackend(WifiBackend::WpaSupplicant));
    snapshot
}

#[test]
fn a_driver_loads_and_unloads_as_the_list_offers() {
    let loads = switch(&module_args("mt76_usb"), Toggle::On, &laptop()).unwrap();
    let unloads = switch(&module_args("r8169"), Toggle::Off, &laptop()).unwrap();
    assert_eq!(loads.steps().len(), 1);
    assert_eq!(unloads.steps().len(), 1);
}

#[test]
fn a_driver_already_in_that_state_is_nothing_to_do() {
    let refused = switch(&module_args("r8169"), Toggle::On, &laptop()).unwrap_err();

    assert!(matches!(refused, Refused::NothingToDo(_)), "{refused:?}");
    assert_eq!(
        refused.message(),
        "Nothing to do: this driver is loaded already."
    );
}

#[test]
fn a_module_that_is_no_network_driver_names_the_nearest_one() {
    let refused = switch(&module_args("r8168"), Toggle::On, &laptop()).unwrap_err();

    assert!(matches!(refused, Refused::Unknown(_)), "{refused:?}");
    assert!(refused.message().contains("r8169"), "{refused:?}");
}

#[test]
fn without_network_manager_no_driver_is_loaded() {
    let mut snapshot = Snapshot::default();
    snapshot.insert(laptop().part::<ModuleFacts>().unwrap().clone());

    let refused = switch(&module_args("mt76_usb"), Toggle::On, &snapshot).unwrap_err();

    assert!(matches!(refused, Refused::Unavailable(_)), "{refused:?}");
}

#[test]
fn without_the_drivers_read_nothing_loads() {
    let refused = switch(&module_args("r8169"), Toggle::On, &Snapshot::default()).unwrap_err();

    assert!(matches!(refused, Refused::Unavailable(_)), "{refused:?}");
}

#[test]
fn a_module_that_is_no_network_driver_is_named_and_neither_switched_nor_blacklisted() {
    let args = module_args("btrfs");
    let refusals = [
        switch(&args, Toggle::On, &laptop()).unwrap_err(),
        blacklist(&args, Toggle::On, &laptop()).unwrap_err(),
        blacklist(&args, Toggle::Off, &laptop()).unwrap_err(),
    ];

    for refused in refusals {
        assert!(matches!(refused, Refused::Unknown(_)), "{refused:?}");
        assert!(
            refused
                .message()
                .starts_with("`btrfs` is no network driver of this system"),
            "{refused:?}"
        );
    }
}
