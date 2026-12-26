use egui::ViewportCommand;
use egui_kittest::kittest::Queryable as _;
use toolbox_plan::protocol::{Event, PROTOCOL_VERSION, RequestError};

use super::{JAVA, app, script, wait_for};

const RESTART: &str = "Restart Garuda Toolbox";

#[test]
fn an_app_older_than_its_helper_offers_to_restart_and_keeps_the_queue() {
    let mismatch = RequestError::VersionMismatch {
        expected: PROTOCOL_VERSION + 1,
        got: PROTOCOL_VERSION,
    };

    let refused = script(&[Event::Rejected {
        reason: mismatch.to_string(),
    }]);

    let (mut harness, _runtime) = app(refused, JAVA);
    harness.get_by_label("Apply").click();
    harness.step();
    wait_for(&mut harness, RESTART);

    assert!(
        harness
            .query_by_label_contains("protocol version")
            .is_none(),
        "the helper's own words are shown too"
    );
    assert!(harness.query_by_label_contains("1 change").is_some());

    harness.get_by_label(RESTART).click();
    let closes = (0_u8..3).any(|_| {
        harness.step();
        harness
            .output()
            .viewport_output
            .values()
            .any(|viewport| viewport.commands.contains(&ViewportCommand::Close))
    });

    assert!(closes, "the window stays open");
}
