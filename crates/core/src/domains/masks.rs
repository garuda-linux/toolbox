//! Masked systemd units, of the system (through the root helper) and of
//! the user's session. `On` means masked.
//!
//! A masked unit cannot be enabled, so an unmask precedes the enable of
//! the same unit in one apply. Masking follows the disable of the unit,
//! which systemd skips for a unit that is masked already.

#[cfg(test)]
mod tests;

use std::borrow::Cow;

use toolbox_plan::{PlannedAction, RootAction, Toggle, UnitName, UserAction};
use toolbox_state::parts::{MaskedUnits, MaskedUserUnits};

use super::sides::{Side, on_off};
use super::toggled;
use super::units::USER_TEARDOWN;
use crate::SummaryCode;
use crate::domain::{Domain, Stage, Staged, Summary};
use crate::features::{Guard, Guarded};

const SYSTEM_MASK: Stage = Stage::TEARDOWN.after(5);
const USER_MASK: Stage = USER_TEARDOWN.after(5);

#[derive(Debug)]
pub struct SystemUnitMasks;

#[derive(Debug)]
pub struct UserUnitMasks;

impl Domain for SystemUnitMasks {
    type Item = UnitName;
    type State = MaskedUnits;
    type Wish = Toggle;

    const ID: &'static str = "unit-masks";
    const STAGE: Stage = Stage::SERVICES.before(10);
    const SHOWN_IS_DONE: bool = true;
    const CODES: &'static [SummaryCode] = &[SummaryCode::UnitMask, SummaryCode::UnitUnmask];
    const GUARDS: Guarded = Guarded::By(&[Guard::SystemMasks]);

    fn is_satisfied(item: &UnitName, wish: &Toggle, state: &MaskedUnits) -> bool {
        toggled(item, *wish, &state.0)
    }

    fn plan(changes: &[(&UnitName, &Toggle)]) -> Vec<Staged> {
        on_off(
            changes,
            Side(Self::STAGE, |units| {
                PlannedAction::Root(RootAction::UnmaskUnits { units })
            }),
            Side(SYSTEM_MASK, |units| {
                PlannedAction::Root(RootAction::MaskUnits { units })
            }),
        )
    }

    fn key(item: &Self::Item) -> Cow<'_, str> {
        super::named_key(item)
    }

    fn summary(item: &UnitName, wish: &Toggle) -> Summary {
        Summary::toggle(
            *wish,
            SummaryCode::UnitMask,
            SummaryCode::UnitUnmask,
            item.as_str(),
        )
    }
}

impl Domain for UserUnitMasks {
    type Item = UnitName;
    type State = MaskedUserUnits;
    type Wish = Toggle;

    const ID: &'static str = "user-unit-masks";
    const STAGE: Stage = Stage::USER_SESSION.before(10);
    const SHOWN_IS_DONE: bool = true;
    const CODES: &'static [SummaryCode] = &[SummaryCode::UserUnitMask, SummaryCode::UserUnitUnmask];
    const GUARDS: Guarded = Guarded::By(&[Guard::UserMasks]);

    fn is_satisfied(item: &UnitName, wish: &Toggle, state: &MaskedUserUnits) -> bool {
        toggled(item, *wish, &state.0)
    }

    fn plan(changes: &[(&UnitName, &Toggle)]) -> Vec<Staged> {
        on_off(
            changes,
            Side(Self::STAGE, |units| {
                PlannedAction::User(UserAction::UnmaskUserUnits { units })
            }),
            Side(USER_MASK, |units| {
                PlannedAction::User(UserAction::MaskUserUnits { units })
            }),
        )
    }

    fn key(item: &Self::Item) -> Cow<'_, str> {
        super::named_key(item)
    }

    fn summary(item: &UnitName, wish: &Toggle) -> Summary {
        Summary::toggle(
            *wish,
            SummaryCode::UserUnitMask,
            SummaryCode::UserUnitUnmask,
            item.as_str(),
        )
    }
}
