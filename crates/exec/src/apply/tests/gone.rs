use std::collections::VecDeque;

use toolbox_plan::protocol::{Mode, Outcome};
use toolbox_plan::{GroupMark, GroupName, HomeFolder, RootAction, StepId, UserName};

use super::{FakeRunner, finished, request, run};

/// Someone else removed the user since it was queued: userdel has nobody
/// to remove, and the steps after it go on.
#[test]
fn a_removal_of_what_is_gone_ends_well_without_its_command() {
    let mut runner = FakeRunner {
        found: VecDeque::from([Outcome::Skipped]),
        ..FakeRunner::default()
    };

    let mut events = Vec::new();

    let ok = run(
        &request(
            Mode::Run,
            vec![
                RootAction::DeleteUser {
                    user: UserName::new("ada").unwrap(),
                    removal: HomeFolder::Delete.into(),
                },
                RootAction::DeleteGroup {
                    group: GroupName::new("makers").unwrap(),
                    mark: GroupMark::default(),
                },
            ],
        ),
        &mut runner,
        &mut events,
    );

    assert!(ok);
    assert_eq!(
        runner.ran,
        [
            "builtin: CheckRemoval(User { user: \"ada\", removal: UserRemoval { home: Delete, account: None } })",
            "builtin: CheckRemoval(Group { group: \"makers\", mark: GroupMark { gid: None } })",
            "groupdel -- makers",
        ]
    );
    assert_eq!(
        finished(&events),
        [
            (StepId::new(1), Outcome::Skipped),
            (StepId::new(2), Outcome::Succeeded),
        ]
    );
}
