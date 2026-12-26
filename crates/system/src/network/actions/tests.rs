use std::path::Path;

use toolbox_plan::protocol::Mode;
use toolbox_state::network::{RadioSwitch, RadioTarget};

use super::{NetworkActions as _, SystemActions};
use crate::test_support::fake_program;
use crate::{ProbeError, SourceError};

/// What `rfkill list` printed in a sandbox without `/dev/rfkill`.
const RFKILL_REFUSAL: &str = "rfkill: cannot open /dev/rfkill: No such file or directory\n";

fn actions(rfkill: &Path) -> SystemActions {
    SystemActions::new(rfkill, Mode::Run.real_run().unwrap())
}

#[test]
fn a_refusing_rfkill_reports_its_complaint() {
    let (_folder, rfkill) = fake_program("", RFKILL_REFUSAL, 1);

    let Err(ProbeError::Failed(SourceError::Command {
        command_line: _,
        status: _,
        stderr: reason,
    })) = actions(&rfkill).set_radio(RadioTarget::Wifi, RadioSwitch::Block)
    else {
        panic!("a refused switch counts as done");
    };

    assert!(reason.contains("cannot open /dev/rfkill"), "{reason}");
}

#[test]
fn a_willing_rfkill_switches_and_a_missing_one_is_unavailable() {
    let (_folder, rfkill) = fake_program("", "", 0);

    actions(&rfkill)
        .set_radio(RadioTarget::All, RadioSwitch::Unblock)
        .unwrap();
    assert_eq!(
        actions(Path::new("/nonexistent/rfkill")).set_radio(RadioTarget::All, RadioSwitch::Unblock),
        Err(ProbeError::Unavailable)
    );
}
