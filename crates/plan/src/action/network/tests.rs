use crate::action::testing::{shown, shown_user};
use crate::procedure::{Accepted, Invocation, RootBuiltin};
use crate::{
    DriverKind, HopLimit, HostName, KernelModule, PingCount, PingTimeout, RootAction, UserAction,
};

fn module(name: &str) -> KernelModule {
    KernelModule::new(name).unwrap()
}

#[test]
fn loading_a_module_runs_fixed_commands_in_order() {
    let action = RootAction::LoadModule {
        module: module("iwlwifi"),
        driver: DriverKind::Wireless,
    };

    assert_eq!(
        shown(&action),
        [
            "systemctl stop -- NetworkManager.service",
            "modprobe -- cfg80211",
            "modprobe -- iwlwifi",
            "pkill -x -- wpa_supplicant  # exit code 1: no wpa_supplicant ran, which is fine",
            "systemctl start -- NetworkManager.service  # always, even after a failure",
        ]
    );
}

/// On an iwd system no `wpa_supplicant` runs, and pkill says so with
/// exit code 1. Any other failure still fails the load.
#[test]
fn a_load_accepts_only_that_no_wpa_supplicant_ran_and_network_manager_always_starts_again() {
    let procedure = RootAction::LoadModule {
        module: module("mt76_usb"),
        driver: DriverKind::Wireless,
    }
    .procedure();

    let (last, before) = procedure.split_last().unwrap();
    let (pkill, modprobes) = before.split_last().unwrap();

    assert!(matches!(last, Invocation::Always(_)));
    assert!(matches!(
        pkill,
        Invocation::RunAccepting {
            command: _,
            accepted: Accepted {
                code: 1_i32,
                means: _,
                unless_printed: None,
            }
        }
    ));
    assert!(
        modprobes
            .iter()
            .all(|invocation| matches!(invocation, Invocation::Run(_)))
    );
}

/// `dummy` or an Ethernet driver has nothing to do with the wireless
/// stack, so neither `cfg80211` nor `wpa_supplicant` is touched.
#[test]
fn loading_a_driver_that_is_not_wireless_leaves_the_wireless_stack_alone() {
    let action = RootAction::LoadModule {
        module: module("dummy"),
        driver: DriverKind::Other,
    };

    assert_eq!(
        shown(&action),
        [
            "systemctl stop -- NetworkManager.service",
            "modprobe -- dummy",
            "systemctl start -- NetworkManager.service  # always, even after a failure",
        ]
    );
}

#[test]
fn unloading_a_module_starts_network_manager_again() {
    let action = RootAction::UnloadModule {
        module: module("mt76_usb"),
    };

    assert_eq!(
        shown(&action),
        [
            "systemctl stop -- NetworkManager.service",
            "modprobe -r -- mt76_usb",
            "systemctl start -- NetworkManager.service  # always, even after a failure",
        ]
    );
}

#[test]
fn blacklisting_edits_only_the_apps_own_file() {
    let on = RootAction::SetModuleBlacklisted {
        module: module("mt76-usb"),
        blacklisted: crate::Toggle::On,
    };

    let off = RootAction::SetModuleBlacklisted {
        module: module("wl"),
        blacklisted: crate::Toggle::Off,
    };

    assert_eq!(
        on.procedure(),
        [Invocation::Builtin(RootBuiltin::EditModprobeBlacklist {
            module: module("mt76_usb"),
            on: crate::Toggle::On,
        })]
    );
    assert_eq!(
        shown(&on),
        ["add `blacklist mt76_usb` in /etc/modprobe.d/garuda-toolbox-blacklist.conf"]
    );
    assert_eq!(
        shown(&off),
        ["remove `blacklist wl` in /etc/modprobe.d/garuda-toolbox-blacklist.conf"]
    );
}

#[test]
fn a_module_that_is_an_option_a_path_or_two_lines_is_refused_on_decode() {
    for bad in [
        r#"{"kind":"load-module","module":"-r","driver":"other"}"#,
        r#"{"kind":"load-module","module":"a b","driver":"other"}"#,
        r#"{"kind":"load-module","module":"","driver":"other"}"#,
        r#"{"kind":"unload-module","module":"../wl"}"#,
        r#"{"kind":"unload-module","module":"--remove-holders"}"#,
        r#"{"kind":"set-module-blacklisted","module":"wl\ninstall x /bin/sh","blacklisted":true}"#,
        r#"{"kind":"set-module-blacklisted","module":"wl"}"#,
    ] {
        assert!(serde_json::from_str::<RootAction>(bad).is_err(), "{bad}");
    }
}

#[test]
fn ping_runs_as_the_user_with_checked_numbers_and_a_separator() {
    let action = UserAction::Ping {
        host: HostName::new("garudalinux.org").unwrap(),
        count: PingCount::new(4).unwrap(),
        timeout: PingTimeout::new(5).unwrap(),
    };

    assert_eq!(shown_user(&action), ["ping -c 4 -W 5 -- garudalinux.org"]);
}

#[test]
fn traceroute_limits_its_hops() {
    let action = UserAction::Traceroute {
        host: HostName::new("2a01:4f8::1").unwrap(),
        max_hops: HopLimit::new(30).unwrap(),
    };

    assert_eq!(shown_user(&action), ["traceroute -m 30 -- 2a01:4f8::1"]);
}

#[test]
fn a_test_with_a_bad_host_or_number_is_refused_on_decode() {
    for bad in [
        r#"{"kind":"ping","host":"a.org","count":100000,"timeout":5}"#,
        r#"{"kind":"ping","host":"-f","count":4,"timeout":5}"#,
        r#"{"kind":"ping","host":"a.org","count":4,"timeout":0}"#,
        r#"{"kind":"traceroute","host":"a.org","max_hops":0}"#,
        r#"{"kind":"traceroute","host":"a.org b.org","max_hops":3}"#,
    ] {
        assert!(serde_json::from_str::<UserAction>(bad).is_err(), "{bad}");
    }
}
