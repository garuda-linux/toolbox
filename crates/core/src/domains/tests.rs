use strum::IntoEnumIterator as _;
use toolbox_plan::{PackageName, PlannedAction};

use super::{install, staged};
use crate::SummaryCode;
use crate::domain::{Stage, Staged};

fn step(stage: Stage, name: &str) -> Staged {
    let package = PackageName::new(name).unwrap();
    Staged::at(stage, PlannedAction::Root(install(&package)))
}

#[test]
fn staged_keeps_the_given_order_and_drops_empty_batches() {
    let first = step(Stage::TEARDOWN, "zsh");
    let second = step(Stage::PACKAGES, "bash");

    let plan = staged([Some(first.clone()), None, Some(second.clone())]);

    assert_eq!(plan, vec![first, second]);
}

/// A code no domain gives would never be worded. Two domains sharing one
/// would word two kinds of change alike.
#[test]
fn every_change_code_belongs_to_one_domain() {
    let mut given = super::codes();
    given.sort_unstable();

    let mut codes: Vec<SummaryCode> = SummaryCode::iter().collect();
    codes.sort_unstable();

    assert_eq!(given, codes);
}

#[test]
fn a_domain_with_the_id_or_the_stage_of_another_is_not_alone() {
    let packages = ("packages", Stage::PACKAGES);
    let units = ("units", Stage::SERVICES);

    assert!(super::is_alone(
        packages,
        &[packages, ("pack", Stage::FILES), ("packs", Stage::BOOT)]
    ));

    for other in [("packages", Stage::FILES), ("pack", Stage::PACKAGES)] {
        assert!(!super::is_alone(packages, &[packages, units, other]));
        assert!(super::is_alone(units, &[packages, units, other]));
    }
}
