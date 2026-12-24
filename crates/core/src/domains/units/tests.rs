use toolbox_plan::{PlannedAction, TargetList, Toggle, UserAction};

use super::{EnabledUnits, EnabledUserUnits, SystemUnits, USER_TEARDOWN, UserUnits};
use crate::domain::{Domain as _, Staged, Summary};
use crate::test_support::{failed_at, outcomes, stopped_at, unit};
use crate::{ChangeSet, Snapshot, SummaryCode};

#[test]
fn user_units_disable_at_teardown_and_enable_in_the_user_session() {
    let enable = unit("a.service");
    let disable = unit("b.service");
    let staged = UserUnits::plan(&[(&enable, &Toggle::On), (&disable, &Toggle::Off)]);

    assert_eq!(
        staged,
        [
            Staged::at(
                USER_TEARDOWN,
                PlannedAction::User(UserAction::DisableUserUnits {
                    units: TargetList::new([disable]).unwrap(),
                }),
            ),
            Staged::at(
                UserUnits::STAGE,
                PlannedAction::User(UserAction::EnableUserUnits {
                    units: TargetList::new([enable]).unwrap(),
                }),
            ),
        ]
    );
}

/// One step enables them all and failed on the one whose file is gone.
#[test]
fn an_enabled_unit_leaves_the_queue_though_another_failed() {
    let mut changes = ChangeSet::default();
    for name in ["a.service", "gone.service"] {
        changes.want::<SystemUnits>(unit(name), Toggle::On, &Snapshot::default());
    }

    stopped_at(&mut changes, 1);
    let mut after = Snapshot::default();
    after.insert(EnabledUnits(core::iter::once(unit("a.service")).collect()));
    changes.reconcile(&after);

    assert_eq!(
        outcomes(&changes),
        [("gone.service".to_owned(), failed_at(1))]
    );
}

#[test]
fn user_unit_changes_are_named_like_their_unit() {
    assert_eq!(UserUnits::key(&unit("a.service")), "a.service");
    assert_eq!(
        UserUnits::summary(&unit("a.service"), &Toggle::Off),
        Summary::of(SummaryCode::UserUnitDisable, "a.service")
    );
    assert!(UserUnits::is_satisfied(
        &unit("a.service"),
        &Toggle::On,
        &EnabledUserUnits(core::iter::once(unit("a.service")).collect())
    ));
}
