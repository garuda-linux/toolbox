//! The procedures of the Network page: kernel modules as root, ping and
//! traceroute as the user.

#[cfg(test)]
mod tests;

use super::{run, systemctl};
use crate::procedure::{Accepted, Command, Invocation, Program, RootBuiltin, UserBuiltin};
use crate::{DriverKind, HopLimit, HostName, KernelModule, PingCount, PingTimeout, Toggle};

const NETWORK_MANAGER: &str = "NetworkManager.service";

/// The wireless stack every Wi-Fi driver hooks into.
const CFG80211: &str = "cfg80211";

const WPA_SUPPLICANT_PROCESS: &str = "wpa_supplicant";

/// pkill's exit code when no process matched.
const PKILL_NO_MATCH: i32 = 1;

/// For a wireless driver `wpa_supplicant` ends so it starts again with
/// the new device. On an iwd system none runs, and pkill says so with
/// exit code 1, which ends that part well. Every other part must
/// succeed, so the step fails on a system without NetworkManager.
pub(super) fn load_module(module: &KernelModule, driver: DriverKind) -> Vec<Invocation> {
    let load = run(modprobe().args(["--", module.as_str()]));
    let mut steps = vec![stop_network_manager()];
    match driver {
        DriverKind::Wireless => steps.extend([
            run(modprobe().args(["--", CFG80211])),
            load,
            Invocation::RunAccepting {
                command: Command::new(Program::Pkill).args(["-x", "--", WPA_SUPPLICANT_PROCESS]),
                accepted: Accepted {
                    code: PKILL_NO_MATCH,
                    means: "exit code 1: no wpa_supplicant ran, which is fine",
                    unless_printed: None,
                },
            },
        ]),
        DriverKind::Other => steps.push(load),
    }

    steps.push(start_network_manager());
    steps
}

pub(super) fn unload_module(module: &KernelModule) -> Vec<Invocation> {
    vec![
        stop_network_manager(),
        run(modprobe().args(["-r", "--", module.as_str()])),
        start_network_manager(),
    ]
}

pub(super) fn set_module_blacklisted(
    module: &KernelModule,
    blacklisted: Toggle,
) -> Vec<Invocation> {
    vec![Invocation::Builtin(RootBuiltin::EditModprobeBlacklist {
        module: module.clone(),
        on: blacklisted,
    })]
}

/// `-W` is the wait for each answer. The host follows a `--`, and its
/// rule keeps a leading `-` out anyway.
pub fn ping(
    host: &HostName,
    count: PingCount,
    timeout: PingTimeout,
) -> Vec<Invocation<UserBuiltin>> {
    vec![run(Command::new(Program::Ping).args([
        "-c".to_owned(),
        count.to_string(),
        "-W".to_owned(),
        timeout.to_string(),
        "--".to_owned(),
        host.to_string(),
    ]))]
}

pub fn traceroute(host: &HostName, max_hops: HopLimit) -> Vec<Invocation<UserBuiltin>> {
    vec![run(Command::new(Program::Traceroute).args([
        "-m".to_owned(),
        max_hops.to_string(),
        "--".to_owned(),
        host.to_string(),
    ]))]
}

const fn modprobe() -> Command {
    Command::new(Program::Modprobe)
}

pub(super) fn stop_network_manager() -> Invocation {
    run(systemctl(["stop", "--", NETWORK_MANAGER]))
}

/// Runs whatever happened before, so a failed or cancelled step never
/// leaves the machine without network management.
pub(super) fn start_network_manager() -> Invocation {
    Invocation::Always(systemctl(["start", "--", NETWORK_MANAGER]))
}
