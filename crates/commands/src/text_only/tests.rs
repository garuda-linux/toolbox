use super::json_refused;
use crate::testing::command;

/// `--json` may stand anywhere, before the tool's own options too.
#[test]
fn text_only_commands_refuse_json_as_a_usage_error() {
    for (args, name) in [
        (
            &["network", "ping", "garudalinux.org", "--json"][..],
            "ping",
        ),
        (
            &["network", "ping", "--json", "--count", "2", "localhost"],
            "ping",
        ),
        (
            &["network", "traceroute", "garudalinux.org", "--json"],
            "traceroute",
        ),
        (&["configs", "show", "pacman", "--json"], "configs show"),
        (
            &["merges", "show", "/etc/pacman.conf.pacnew", "--json"],
            "merges show",
        ),
    ] {
        let shown = json_refused(&command(args)).unwrap();
        let object: serde_json::Value = serde_json::from_str(&shown).unwrap();

        assert_eq!(
            object["error"]["message"],
            format!("{name} prints its output as text, leave out --json"),
            "{args:?}"
        );
        assert_eq!(object["error"]["code"], 2_u64, "{args:?}");
    }
}

#[test]
fn the_others_and_text_pass() {
    for args in [
        &["network", "ping", "garudalinux.org"][..],
        &["network", "show", "--json"],
        &["configs", "show", "pacman"],
        &["merges", "list", "--json"],
    ] {
        assert_eq!(json_refused(&command(args)), None, "{args:?}");
    }
}
