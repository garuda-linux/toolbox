use egui_kittest::kittest::Queryable as _;
use toolbox_plan::protocol::{Event, encode};

use super::settle::Gate;
use super::{JAVA, app, succeeding_script, wait_for};

const WAITS: &str = "Other changes are still being applied. This run starts once they are done.";

/// The helper of a killed window still finishes its step, so the next one
/// waits for it.
#[test]
fn a_run_that_waits_for_another_says_so_until_it_starts() {
    let gate = Gate::new();
    let waits = encode(&Event::OthersRun).unwrap();
    let script = gate.hold(&succeeding_script()).replacen(
        "read request;",
        &format!("read request; printf '%s' '{waits}';"),
        1,
    );

    let (mut harness, _runtime) = app(script, JAVA);
    harness.get_by_label("Apply").click();
    harness.step();
    wait_for(&mut harness, WAITS);

    gate.open();
    wait_for(&mut harness, "All changes applied");
    assert!(harness.query_by_label(WAITS).is_none());
}
