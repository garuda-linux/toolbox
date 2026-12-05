use crate::action::testing::{shown, shown_user};
use crate::procedure::{Accepted, Invocation};
use crate::{RootAction, UserAction};

#[test]
fn garuda_health_fixes_as_root() {
    assert_eq!(
        shown(&RootAction::GarudaHealthFix),
        ["garuda-health --fix  # exit code 1: garuda-health found something, see its report"]
    );
}

#[test]
fn garuda_health_checks_as_the_user() {
    assert_eq!(
        shown_user(&UserAction::GarudaHealth),
        ["garuda-health  # exit code 1: garuda-health found something, see its report"]
    );
}

/// garuda-health exits 1 when it finds something. Its other codes, 2 for
/// a usage error among them, still fail the step, and so does exit 1 after
/// a Python traceback.
#[test]
fn only_garuda_healths_findings_end_its_run_well() {
    for procedure in [
        RootAction::GarudaHealthFix.procedure(),
        UserAction::GarudaHealth.procedure(),
    ] {
        assert!(
            matches!(
                procedure.as_slice(),
                [Invocation::RunAccepting {
                    command: _,
                    accepted: Accepted {
                        code: 1_i32,
                        means: _,
                        unless_printed: Some("Traceback (most recent call last):"),
                    }
                }]
            ),
            "{procedure:?}"
        );
    }
}
