use std::fs;

use toolbox_plan::StepId;
use toolbox_plan::protocol::{Failure, Outcome};

use super::super::snapshot::before_merges;
use super::FakeRunner;
use super::dependencies::said;

fn with_snapper(ending: Outcome) -> (Outcome, bool) {
    let root = tempfile::tempdir().unwrap();
    for file in ["usr/bin/snapper", "etc/snapper/configs/root"] {
        let file = root.path().join(file);
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        fs::write(file, "").unwrap();
    }

    let mut runner = FakeRunner {
        outcomes: [ending].into(),
        ..FakeRunner::default()
    };

    let mut events = Vec::new();
    let outcome = before_merges(root.path(), StepId::new(1), &mut runner, &mut events);

    assert_eq!(runner.ran.len(), 1);
    (outcome, said(&events, "no snapshot was made"))
}

#[test]
fn a_broken_snapper_does_not_hold_up_the_merges_and_is_said() {
    let failed = Outcome::Failed {
        cause: Failure::Unknown,
        cleanup_failed: Vec::new(),
    };

    assert_eq!(with_snapper(failed), (Outcome::Skipped, true));
}

#[test]
fn a_snapshot_and_a_cancel_stay_what_they_are() {
    assert_eq!(
        with_snapper(Outcome::Succeeded),
        (Outcome::Succeeded, false)
    );
    assert_eq!(
        with_snapper(Outcome::Cancelled),
        (Outcome::Cancelled, false)
    );
}
