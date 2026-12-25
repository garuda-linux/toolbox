//! The radios and the mirrors are tested with their commands.

use toolbox_plan::protocol::Mode;

#[test]
fn a_dry_run_asks_no_address_service() {
    let answer = super::address(Mode::DryRun).answer().unwrap();

    assert!(answer.contains("203.0.113.7"), "{answer}");
}
