use toolbox_plan::UnitOperation;
use toolbox_state::services::{ActiveState, Reload};

use super::super::{ControlRefusal, control_refusal};

/// systemd answers a reload of such a unit with "Job type reload is not
/// applicable", after the step started.
#[test]
fn a_running_unit_without_reload_support_does_not_reload() {
    assert_eq!(
        control_refusal(
            UnitOperation::Reload,
            ActiveState::Active,
            false,
            Reload::Unsupported
        ),
        Some(ControlRefusal::CannotReload)
    );
}

#[test]
fn a_unit_that_reloads_or_was_not_asked_may_reload() {
    for reload in [Reload::Supported, Reload::Unknown] {
        assert_eq!(
            control_refusal(UnitOperation::Reload, ActiveState::Active, false, reload),
            None,
            "{reload:?}"
        );
    }
}

/// Starting it is the answer for a stopped unit, whatever its support.
#[test]
fn a_stopped_unit_is_not_running_before_it_cannot_reload() {
    assert_eq!(
        control_refusal(
            UnitOperation::Reload,
            ActiveState::Inactive,
            false,
            Reload::Unsupported
        ),
        Some(ControlRefusal::NotRunning)
    );
}

/// Only a reload asks for the support.
#[test]
fn a_restart_ignores_the_reload_support() {
    assert_eq!(
        control_refusal(
            UnitOperation::Restart,
            ActiveState::Active,
            false,
            Reload::Unsupported
        ),
        None
    );
}
