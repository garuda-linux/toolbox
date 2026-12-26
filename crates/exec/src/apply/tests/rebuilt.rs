use toolbox_plan::StepId;

use super::super::builtins::rebuilt;
use super::FakeRunner;
use super::dependencies::said;
use crate::test_support::assert_failed;

#[test]
fn without_a_tool_the_rebuild_fails_and_says_why() {
    let mut runner = FakeRunner::default();
    let mut events = Vec::new();

    let outcome = rebuilt(
        StepId::new(1),
        None,
        "no tool is installed",
        &mut runner,
        &mut events,
    );

    assert_failed(outcome);
    assert!(said(&events, "no tool is installed"), "{events:?}");
    assert_eq!(runner.ran, Vec::<String>::new());
}
