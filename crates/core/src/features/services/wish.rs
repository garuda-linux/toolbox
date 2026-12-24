//! What the page queues for a unit, and why a unit refuses it.

use toolbox_plan::{Toggle, UnitName, UnitScope};
use toolbox_state::services::{UnitInfo, UnitMask};

use super::{ControlRefusal, critical, file_blocks_mask};
use crate::domains::{SystemUnitMasks, SystemUnits, UserUnitMasks, UserUnits};
use crate::features::Refused;
use crate::features::packages::clash;
use crate::features::packages::queue::Refusal;
use crate::features::toggles::Subject;
use crate::{ChangeSet, Snapshot};

/// What the Services page queues for a unit: whether it starts at boot,
/// or whether it is masked.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UnitWish {
    AtBoot(Toggle),
    Masked(Toggle),
}

/// A unit a wish is for, as systemd has it now. A wish is judged by these
/// facts together with the queue it joins.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UnitNow {
    pub scope: UnitScope,
    pub name: UnitName,
    pub mask: UnitMask,
    /// [`file_blocks_mask`] of the unit.
    pub own_file: bool,
}

/// Why a wish did not join the queue.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum WishRefusal {
    /// The unit itself does not allow it.
    Unit(ControlRefusal),
    /// It cannot go together with a queued change of a package.
    Package(Refused<Refusal, Subject>),
}

impl UnitNow {
    pub fn of(unit: &UnitInfo, scope: UnitScope) -> Self {
        Self {
            scope,
            name: unit.name.clone(),
            mask: unit.file_state.mask(),
            own_file: file_blocks_mask(unit, scope),
        }
    }

    /// Why `wish` cannot join `changes`, judged by the mask the unit has
    /// once they are applied, the one the page shows, and the At boot
    /// change they hold.
    pub fn wish_refusal(&self, wish: UnitWish, changes: &ChangeSet) -> Option<ControlRefusal> {
        let (boot, mask) = queued_wishes(&self.name, self.scope, changes);
        wish_refusal(wish, self.mask.after(mask), boot, self.own_file)
    }
}

/// The At boot change of `unit` in `changes`, then that of its mask.
pub(super) fn queued_wishes(
    unit: &UnitName,
    scope: UnitScope,
    changes: &ChangeSet,
) -> (Option<Toggle>, Option<Toggle>) {
    let (boot, mask) = match scope {
        UnitScope::System => (
            changes.wish::<SystemUnits>(unit),
            changes.wish::<SystemUnitMasks>(unit),
        ),
        UnitScope::User => (
            changes.wish::<UserUnits>(unit),
            changes.wish::<UserUnitMasks>(unit),
        ),
    };

    (boot.copied(), mask.copied())
}

/// The page shows a masked unit's mask in place of its At boot switch.
/// `boot` is the At boot change the queue holds, `own_file` is
/// [`file_blocks_mask`] of the unit.
pub const fn wish_refusal(
    wish: UnitWish,
    mask: UnitMask,
    boot: Option<Toggle>,
    own_file: bool,
) -> Option<ControlRefusal> {
    match wish {
        UnitWish::AtBoot(_) | UnitWish::Masked(Toggle::Off)
            if matches!(mask, UnitMask::Runtime) =>
        {
            Some(ControlRefusal::MaskedAtRuntime)
        }
        UnitWish::AtBoot(_) if mask.is_on() => Some(ControlRefusal::MaskedAtBoot),
        UnitWish::Masked(Toggle::On) if !mask.is_on() && own_file => Some(ControlRefusal::OwnFile),
        UnitWish::Masked(Toggle::On) if matches!(boot, Some(Toggle::On)) => {
            Some(ControlRefusal::StartsWithApply)
        }
        UnitWish::AtBoot(_) | UnitWish::Masked(_) => None,
    }
}

/// Whether `wish` asks first: masking what the session lives on, or
/// switching its start at boot off, which stops it with the same Apply.
pub fn wish_asks_first(wish: UnitWish, unit: &UnitName) -> bool {
    matches!(
        wish,
        UnitWish::AtBoot(Toggle::Off) | UnitWish::Masked(Toggle::On)
    ) && critical(unit)
}

/// Queues `wish` for the unit `now` names. One the system already has is
/// not queued.
///
/// # Errors
///
/// [`UnitNow::wish_refusal`] of the wish, or that the package of the unit
/// waits for its removal, and `changes` stay as they are.
pub fn queue(
    changes: &mut ChangeSet,
    now: UnitNow,
    wish: UnitWish,
    snapshot: &Snapshot,
) -> Result<(), WishRefusal> {
    if let Some(refusal) = now.wish_refusal(wish, changes) {
        return Err(WishRefusal::Unit(refusal));
    }

    let mut next = changes.clone();
    let unit = now.name;

    match (wish, now.scope) {
        (UnitWish::AtBoot(on), UnitScope::System) => {
            next.want::<SystemUnits>(unit, on, snapshot);
        }
        (UnitWish::AtBoot(on), UnitScope::User) => next.want::<UserUnits>(unit, on, snapshot),
        (UnitWish::Masked(on), UnitScope::System) => {
            next.want::<SystemUnitMasks>(unit, on, snapshot);
        }
        (UnitWish::Masked(on), UnitScope::User) => {
            next.want::<UserUnitMasks>(unit, on, snapshot);
        }
    }

    clash::commit(changes, next, snapshot).map_err(WishRefusal::Package)
}
