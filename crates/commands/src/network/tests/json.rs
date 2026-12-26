use core::time::Duration;

use toolbox_cli::Exit;
use toolbox_cli::args::Read;
use toolbox_plan::{KernelModule, Toggle};
use toolbox_system::CallError;

use super::super::{StatusView, Unread, status, view};
use super::{Broken, NoRoute};
use crate::network::DriverLine;
use crate::out::{Out, OutputSettings};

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
        flight_mode: Some(Toggle::Off),
        ..StatusView::default()
    };

    assert_eq!(
        serde_json::to_string(&view).unwrap(),
        r#"{"gateway":null,"interface":null,"interfaces":[],"wifi":true,"bluetooth":null,"flight_mode":false,"radios_unknown":false,"services":[],"unread":[]}"#
    );
}

#[test]
fn unread_radios_are_null() {
    let shown = serde_json::to_value(view(&Broken)).unwrap();

    for radio in ["wifi", "bluetooth", "flight_mode"] {
        assert!(shown[radio].is_null(), "{radio}");
    }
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

/// Without NetworkManager there is no card, as on the page.
#[test]
fn without_network_manager_no_interface_read_failed() {
    let mut out = Vec::new();
    let exit = status(
        Read { json: true },
        &NoRoute,
        || Err(CallError::Unavailable),
        || Ok(Vec::new()),
        &mut Out::new(&mut out, OutputSettings::default()),
    );

    let shown: serde_json::Value = serde_json::from_slice(&out).unwrap();

    // The fake's router read fails, the interfaces add nothing to it.
    assert_eq!(exit, Exit::Failure);
    assert_eq!(shown["interfaces"], serde_json::json!([]));
    assert_eq!(shown["unread"], serde_json::json!(["router"]));
}

/// Without NetworkManager's answer the interfaces are unknown, not none.
#[test]
fn interfaces_that_could_not_be_read_are_a_failed_read() {
    let mut out = Vec::new();
    let exit = status(
        Read { json: true },
        &NoRoute,
        || {
            Err(CallError::TimedOut {
                after: Duration::from_secs(10),
            })
        },
        || Ok(Vec::new()),
        &mut Out::new(&mut out, OutputSettings::default()),
    );

    let shown: serde_json::Value = serde_json::from_slice(&out).unwrap();

    assert_eq!(exit, Exit::Failure);
    assert_eq!(shown["unread"], serde_json::json!(["router", "interfaces"]));
}
