use toolbox_plan::{
    EditCopy, Editor, HopLimit, HostName, PingCount, PingTimeout, Plan, PlannedAction, RootAction,
    UnitName, UnitOperation, UnitScope, UserAction,
};

use super::RunName;
use crate::features::network::{plan_ping, plan_traceroute};
use crate::features::services::{plan_control, plan_logs};

#[test]
fn an_edit_is_named_by_its_file() {
    let copy = EditCopy::new("/run/user/1000/garuda-toolbox/edit/7-a/kdeglobals").unwrap();
    let plan = Plan::user(UserAction::EditFile {
        editor: Editor::Micro,
        copy,
    });

    assert_eq!(
        RunName::of(&plan),
        RunName::Edit {
            file: "kdeglobals".to_owned()
        }
    );
}

#[test]
fn a_plan_of_a_page_is_not_the_queue() {
    let plan = Plan::root(RootAction::GenerateLocales);

    assert_eq!(RunName::of(&plan), RunName::Changes);
}

#[test]
fn a_service_run_is_named_by_its_operation_and_unit() {
    let unit = UnitName::new("cups.service").unwrap();
    let operation = UnitOperation::Restart;

    for scope in [UnitScope::System, UnitScope::User] {
        assert_eq!(
            RunName::of(&plan_control(operation, scope, unit.clone())),
            RunName::Unit {
                operation,
                unit: unit.clone()
            }
        );
    }

    assert_eq!(
        RunName::of(&plan_logs(UnitScope::System, unit.clone())),
        RunName::Logs { unit }
    );
}

#[test]
fn a_run_is_a_test_only_when_every_step_is_one() {
    let host = HostName::new("garudalinux.org").unwrap();
    let ping = plan_ping(
        host.clone(),
        PingCount::new(4).unwrap(),
        PingTimeout::new(5).unwrap(),
    );

    assert_eq!(RunName::of(&ping), RunName::Test);
    let route = plan_traceroute(host, HopLimit::new(30).unwrap());
    assert_eq!(RunName::of(&route), RunName::Test);
    assert_eq!(
        RunName::of(&Plan::user(UserAction::GarudaHealth)),
        RunName::Test
    );

    let mixed = Plan::new([
        PlannedAction::User(UserAction::GarudaHealth),
        PlannedAction::Root(RootAction::GenerateLocales),
    ]);

    assert_eq!(RunName::of(&mixed), RunName::Changes);
    assert_eq!(RunName::of(&Plan::default()), RunName::Changes);
}
