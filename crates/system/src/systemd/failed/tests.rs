use std::path::Path;

use toolbox_plan::UnitName;

use super::failed_below;
use crate::bus::CallError;
use crate::error::{ProbeError, SourceError, Subject};
use crate::systemd::tests::captured_units;

fn names(names: &[&str]) -> Vec<UnitName> {
    names
        .iter()
        .map(|name| UnitName::new(*name).unwrap())
        .collect()
}

#[test]
fn the_failed_units_are_those_with_the_failed_state() {
    let booted = tempfile::tempdir().unwrap();

    assert_eq!(
        failed_below(booted.path(), || Ok(captured_units())),
        Ok(names(&["toolbox-fixture-failed.service"]))
    );
}

/// The capture has one failed unit, so two more are set to failed here.
#[test]
fn failed_units_are_sorted_and_of_every_type() {
    let booted = tempfile::tempdir().unwrap();
    let mut units = captured_units();

    for row in &mut units {
        if ["user-1000.slice", "slices.target"].contains(&row.0.as_str()) {
            row.3 = "failed".to_owned();
        }
    }

    assert_eq!(
        failed_below(booted.path(), || Ok(units)),
        Ok(names(&[
            "slices.target",
            "toolbox-fixture-failed.service",
            "user-1000.slice",
        ]))
    );
}

/// Without systemd there are no services that could have failed unseen, and
/// nobody to ask.
#[test]
fn without_systemd_the_failed_units_are_unavailable() {
    let elsewhere = Path::new("/toolbox-system-no-such-folder");

    assert_eq!(
        failed_below(elsewhere, || panic!("systemd was asked")),
        Err(ProbeError::Unavailable)
    );
}

#[test]
fn a_missing_answer_is_a_failure_where_systemd_runs() {
    let booted = tempfile::tempdir().unwrap();

    assert_eq!(
        failed_below(booted.path(), || Err(CallError::Unavailable)),
        Err(ProbeError::Failed(SourceError::Bus {
            what: Subject::Data("org.freedesktop.systemd1".to_owned()),
            error: CallError::Unavailable,
        }))
    );
}
