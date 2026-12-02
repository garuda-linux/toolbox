//! systemd units of the system (enabled through the root helper, so a whole
//! apply needs one password) and of the user's session.

#[cfg(test)]
mod tests;

use std::borrow::Cow;

use toolbox_plan::{PlannedAction, RootAction, UnitName, UserAction};
pub use toolbox_state::parts::{EnabledUnits, EnabledUserUnits};

use super::{on_off, toggled};
use crate::SummaryCode;
use crate::domain::{Domain, Stage, Staged, Summary, Toggle};

/// The user's teardown runs before the system's, so the root steps of an
/// apply stay one batch behind one password.
pub(super) const USER_TEARDOWN: Stage = Stage::TEARDOWN.before(10);

/// Disabling runs at [`Stage::TEARDOWN`]: `systemctl disable` fails for a
/// unit whose package the same apply removed before it.
#[derive(Debug)]
pub struct SystemUnits;

#[derive(Debug)]
pub struct UserUnits;

impl crate::domain::Sealed for SystemUnits {}

impl Domain for SystemUnits {
    type Item = UnitName;
    type State = EnabledUnits;
    type Wish = Toggle;

    const ID: &'static str = "units";
    const STAGE: Stage = Stage::SERVICES;
    const CODES: &'static [SummaryCode] = &[SummaryCode::UnitDisable, SummaryCode::UnitEnable];

    fn is_satisfied(item: &UnitName, wish: &Toggle, state: &EnabledUnits) -> bool {
        toggled(item, *wish, state)
    }

    fn plan(changes: &[(&UnitName, &Toggle)]) -> Vec<Staged> {
        on_off(
            changes,
            (Stage::TEARDOWN, |units| {
                PlannedAction::Root(RootAction::DisableUnits { units })
            }),
            (Self::STAGE, |units| {
                PlannedAction::Root(RootAction::EnableUnits { units })
            }),
        )
    }

    fn key(item: &Self::Item) -> Cow<'_, str> {
        super::named_key(item)
    }

    fn summary(item: &UnitName, wish: &Toggle) -> Summary {
        Summary::toggle(
            *wish,
            SummaryCode::UnitEnable,
            SummaryCode::UnitDisable,
            item.as_str(),
        )
    }
}

impl crate::domain::Sealed for UserUnits {}

impl Domain for UserUnits {
    type Item = UnitName;
    type State = EnabledUserUnits;
    type Wish = Toggle;

    const ID: &'static str = "user-units";
    const STAGE: Stage = Stage::USER_SESSION.after(1);
    const CODES: &'static [SummaryCode] =
        &[SummaryCode::UserUnitDisable, SummaryCode::UserUnitEnable];

    fn is_satisfied(item: &UnitName, wish: &Toggle, state: &EnabledUserUnits) -> bool {
        toggled(item, *wish, state)
    }

    fn plan(changes: &[(&UnitName, &Toggle)]) -> Vec<Staged> {
        on_off(
            changes,
            (USER_TEARDOWN, |units| {
                PlannedAction::User(UserAction::DisableUserUnits { units })
            }),
            (Self::STAGE, |units| {
                PlannedAction::User(UserAction::EnableUserUnits { units })
            }),
        )
    }

    fn key(item: &Self::Item) -> Cow<'_, str> {
        super::named_key(item)
    }

    fn summary(item: &UnitName, wish: &Toggle) -> Summary {
        Summary::toggle(
            *wish,
            SummaryCode::UserUnitEnable,
            SummaryCode::UserUnitDisable,
            item.as_str(),
        )
    }
}
