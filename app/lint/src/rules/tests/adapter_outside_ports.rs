use super::count_at;

const RULE: &str = "adapter-outside-ports";
const COMMAND: &str = "crates/commands/src/network.rs";

#[test]
fn an_adapter_built_outside_the_ports_is_reported() {
    for text in [
        "use toolbox_system::SystemActions;\nfn f() { SystemActions::new(source); }\n",
        "fn f() { toolbox_system::mirrors::RateMirrors::system(); }\n",
        "use toolbox_services::address::KdeGeoIp as Address;\nfn f() { Address::new(); }\n",
        "use toolbox_privatebin::PrivateBinTransport;\nfn f() { given.unwrap_or_else(PrivateBinTransport::default); }\n",
    ] {
        assert_eq!(count_at(RULE, COMMAND, text), 1, "{text}");
    }
}

#[test]
fn an_adapter_that_is_only_named_and_a_stand_in_pass() {
    for text in [
        "use toolbox_system::SystemActions;\nfn f(actions: &SystemActions) {}\n",
        "impl KdeGeoIp { fn new() -> Self { Self(https) } }\n",
        "impl Default for RateMirrors { fn default() -> Self { Self::system() } }\n",
        "fn f() { RateMirrors::PROGRAM.len(); }\n",
        "fn f() { DryRunActions::new(source); }\n",
        "use crate::ports;\nfn f() { ports::network_actions(source); }\n",
    ] {
        assert_eq!(count_at(RULE, COMMAND, text), 0, "{text}");
    }
}

#[test]
fn the_ports_and_tests_build_them() {
    let text = "fn f() { SystemActions::new(source); }\n";

    for (path, count) in [
        ("crates/commands/src/ports.rs", 0),
        ("app/gui/src/ports.rs", 0),
        ("crates/system/src/network/actions/tests.rs", 0),
        ("app/gui/src/ports/samples.rs", 1),
        ("crates/services/src/ports.rs", 1),
    ] {
        assert_eq!(count_at(RULE, path, text), count, "{path}");
    }
}
