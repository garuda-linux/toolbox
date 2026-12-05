use clap::Parser as _;
use toolbox_cli::args::Cli;
use toolbox_plan::{KernelModule, Toggle};

use super::super::{StatusView, Unread, json_refused};
use crate::network::DriverLine;

/// The module is a plain name in JSON.
#[test]
fn a_driver_line_as_json_keeps_its_module_as_a_string() {
    let line = DriverLine {
        module: KernelModule::new("iwlwifi").unwrap(),
        category: "wireless",
        loaded: true,
        blacklisted: false,
    };

    assert_eq!(
        serde_json::to_string(&line).unwrap(),
        r#"{"id":"iwlwifi","category":"wireless","loaded":true,"blacklisted":false}"#
    );
}

/// Scripts read the radios as `true`, `false` or `null` under `--json`.
#[test]
fn the_radios_keep_their_boolean_or_null_json() {
    let view = StatusView {
        wifi: Some(Toggle::On),
        bluetooth: None,
        ..StatusView::default()
    };

    assert_eq!(
        serde_json::to_string(&view).unwrap(),
        r#"{"gateway":null,"interface":null,"interfaces":[],"wifi":true,"bluetooth":null,"flight_mode":false,"unread":[]}"#
    );
}

/// The reasons stay out of JSON, the reads that failed are words.
#[test]
fn the_failed_reads_are_words_without_their_reasons() {
    let view = StatusView {
        unread: vec![(Unread::Router, "no route table".to_owned())],
        ..StatusView::default()
    };

    assert!(
        serde_json::to_string(&view)
            .unwrap()
            .ends_with(r#""unread":["router"]}"#)
    );
}

/// As for `diagnostics`, `--json` is a wrong argument here, with or
/// without the tool's own options.
#[test]
fn ping_and_traceroute_refuse_json_as_a_usage_error() {
    for (args, tool) in [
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
    ] {
        let shown = json_refused(&parsed(args)).unwrap();
        let object: serde_json::Value = serde_json::from_str(&shown).unwrap();

        assert_eq!(
            object["error"]["message"],
            format!("{tool} prints its output as text, leave out --json"),
            "{args:?}"
        );
        assert_eq!(object["error"]["code"], 2_u64, "{args:?}");
    }

    assert_eq!(
        json_refused(&parsed(&["network", "ping", "garudalinux.org"])),
        None
    );
    assert_eq!(json_refused(&parsed(&["network", "show", "--json"])), None);
}

fn parsed(args: &[&str]) -> toolbox_cli::args::Command {
    Cli::try_parse_from(core::iter::once("garuda-toolbox").chain(args.iter().copied()))
        .unwrap()
        .command
        .unwrap()
}
