//! The Services page: system and user units and the one-off operations on
//! them.
//!
//! Enabling and masking are states and queue through
//! [`crate::domains::SystemUnits`] and [`crate::domains::SystemUnitMasks`] (and
//! their user twins).

mod asks;
mod recheck;
mod states;
#[cfg(test)]
mod tests;
pub mod view;
mod wish;

use core::cmp::Ordering;
use std::path::Path;

pub use asks::{Answer, AsksFirst, Unasked, asked_units};
pub(crate) use recheck::{recheck, recheck_system_masks, recheck_user_masks};
pub use states::{SubCode, sub_code};
use toolbox_plan::{
    Plan, PlannedAction, RootAction, TargetList, UnitName, UnitOperation, UnitScope, UserAction,
};
use toolbox_state::services::{
    ActiveState, FileState, Reload, SYSTEM_UNIT_FOLDER, USER_UNIT_FOLDER, UnitInfo, UnitMask,
};
pub use wish::{UnitNow, UnitWish, WishRefusal, queue, wish_asks_first, wish_refusal};

use super::search::{Needle, Searchable};

/// Units the session lives on: stopping one ends the graphical session,
/// the network or the password dialog.
const CRITICAL: [&str; 15] = [
    "display-manager.service",
    "graphical.target",
    "sddm.service",
    "gdm.service",
    "lightdm.service",
    "greetd.service",
    "plasmalogin.service",
    "cosmic-greeter.service",
    "lxdm.service",
    "ly.service",
    "NetworkManager.service",
    "polkit.service",
    "dbus.service",
    "dbus-broker.service",
    "systemd-logind.service",
];

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Filter {
    pub search: String,
    pub shown: Shown,
}

/// Which units the list shows, one choice at a time.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, strum::VariantArray)]
pub enum Shown {
    /// Neither stopped nor failed. A unit changing state stays, it is
    /// worth a look.
    #[default]
    Running,
    /// Starts at boot.
    Enabled,
    /// Could start at boot, but does not. A static unit has no such switch.
    Disabled,
    Masked,
    /// Stopped and not failed: what systemd calls `inactive (dead)`.
    Dead,
    Failed,
    All,
}

/// How many units each choice of [`Shown`] lets through.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Counts {
    pub running: usize,
    pub enabled: usize,
    pub disabled: usize,
    pub masked: usize,
    pub dead: usize,
    pub failed: usize,
    pub all: usize,
}

/// Why the unit refuses an operation or a wish.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ControlRefusal {
    /// A start or restart of a masked unit fails.
    Masked,
    /// A masked unit keeps its boot state, and the page shows no At boot
    /// switch for it.
    MaskedAtBoot,
    /// The mask lies in `/run`, where no unmask of the app reaches it.
    MaskedAtRuntime,
    /// Only a running unit reloads.
    NotRunning,
    /// systemd says the unit has no reload.
    CannotReload,
    Running,
    Stopped,
    /// systemd refuses to mask a unit whose own file lies where the mask's
    /// link goes ([`file_blocks_mask`]).
    OwnFile,
    /// The queue enables the unit, and systemd enables no masked unit.
    StartsWithApply,
}

impl ControlRefusal {
    pub const fn text_id(self) -> &'static str {
        match self {
            Self::Masked => "services-why-masked",
            Self::MaskedAtBoot => "services-why-masked-at-boot",
            Self::MaskedAtRuntime => "services-why-masked-at-runtime",
            Self::NotRunning => "services-why-not-running",
            Self::CannotReload => "services-why-no-reload",
            Self::Running => "services-why-running",
            Self::Stopped => "services-why-stopped",
            Self::OwnFile => "services-why-own-file",
            Self::StartsWithApply => "services-why-starts-with-apply",
        }
    }
}

impl Shown {
    /// Whether a unit in `active` whose unit file is in `file` is listed. The
    /// rows of the command line hold no [`UnitInfo`].
    pub const fn keeps(self, active: ActiveState, file: FileState) -> bool {
        match self {
            Self::Running => !active.is_stopped(),
            Self::Enabled => matches!(file, FileState::Enabled),
            Self::Disabled => matches!(file, FileState::Disabled),
            Self::Masked => file.mask().is_on(),
            Self::Dead => matches!(active, ActiveState::Inactive),
            Self::Failed => matches!(active, ActiveState::Failed),
            Self::All => true,
        }
    }

    const fn lets_through(self, unit: &UnitInfo) -> bool {
        self.keeps(unit.active, unit.file_state)
    }
}

impl Counts {
    pub const fn of(self, shown: Shown) -> usize {
        match shown {
            Shown::Running => self.running,
            Shown::Enabled => self.enabled,
            Shown::Disabled => self.disabled,
            Shown::Masked => self.masked,
            Shown::Dead => self.dead,
            Shown::Failed => self.failed,
            Shown::All => self.all,
        }
    }
}

/// What the list is ordered by. Ties fall back to the name.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UnitOrder {
    Name,
    /// What needs a look first: failed units, then those changing state,
    /// then running ones by their sub state, then the stopped.
    State,
}

impl Searchable for UnitInfo {
    fn texts(&self) -> impl Iterator<Item = &str> {
        [self.name.as_str(), self.description.as_str()].into_iter()
    }
}

/// What each choice of [`Shown`] would list with `search`, so the chips
/// count what a click on them shows.
pub fn counts(units: &[UnitInfo], search: &str) -> Counts {
    let needle = Needle::new(search);

    units
        .iter()
        .filter(|unit| needle.finds(*unit))
        .fold(Counts::default(), |counts, unit| Counts {
            running: counts.running + usize::from(Shown::Running.lets_through(unit)),
            enabled: counts.enabled + usize::from(Shown::Enabled.lets_through(unit)),
            disabled: counts.disabled + usize::from(Shown::Disabled.lets_through(unit)),
            masked: counts.masked + usize::from(Shown::Masked.lets_through(unit)),
            dead: counts.dead + usize::from(Shown::Dead.lets_through(unit)),
            failed: counts.failed + usize::from(Shown::Failed.lets_through(unit)),
            all: counts.all + 1,
        })
}

/// The `units` that `filter` lets through, in `order`.
fn pick<'units>(
    units: &'units [UnitInfo],
    filter: &Filter,
    order: UnitOrder,
) -> Vec<&'units UnitInfo> {
    let search = Needle::new(&filter.search);

    let mut listed: Vec<&UnitInfo> = units
        .iter()
        .filter(|unit| search.finds(*unit))
        .filter(|unit| filter.shown.lets_through(unit))
        .collect();

    // People scan the list alphabetically, so case must not split it in two.
    listed.sort_by_cached_key(|unit| (unit.name.as_str().to_lowercase(), unit.name.clone()));

    if order == UnitOrder::State {
        listed.sort_by(|left, right| by_state(left, right));
    }

    listed
}

fn by_state(left: &UnitInfo, right: &UnitInfo) -> Ordering {
    rank(left.active)
        .cmp(&rank(right.active))
        .then_with(|| left.sub_state.cmp(&right.sub_state))
}

const fn rank(active: ActiveState) -> u8 {
    match active {
        ActiveState::Failed => 0,
        ActiveState::Activating
        | ActiveState::Deactivating
        | ActiveState::Reloading
        | ActiveState::Maintenance
        | ActiveState::Refreshing => 1,
        ActiveState::Other => 2,
        ActiveState::Active => 3,
        ActiveState::Inactive => 4,
    }
}

/// Whether `operation` would leave a unit in `active` as it is: starting a
/// running unit or stopping a stopped one. A failed unit counts as
/// stopped.
const fn does_nothing(operation: UnitOperation, active: ActiveState) -> bool {
    match operation {
        UnitOperation::Start => matches!(
            active,
            ActiveState::Active | ActiveState::Reloading | ActiveState::Activating
        ),
        UnitOperation::Stop => active.is_stopped(),
        UnitOperation::Restart | UnitOperation::Reload => false,
    }
}

pub const fn control_refusal(
    operation: UnitOperation,
    active: ActiveState,
    mask: UnitMask,
    reload: Reload,
) -> Option<ControlRefusal> {
    match operation {
        UnitOperation::Start | UnitOperation::Restart if matches!(mask, UnitMask::Runtime) => {
            Some(ControlRefusal::MaskedAtRuntime)
        }
        UnitOperation::Start | UnitOperation::Restart if mask.is_on() => {
            Some(ControlRefusal::Masked)
        }
        UnitOperation::Reload if !matches!(active, ActiveState::Active) => {
            Some(ControlRefusal::NotRunning)
        }
        UnitOperation::Reload if matches!(reload, Reload::Unsupported) => {
            Some(ControlRefusal::CannotReload)
        }
        UnitOperation::Start if does_nothing(operation, active) => Some(ControlRefusal::Running),
        UnitOperation::Stop if does_nothing(operation, active) => Some(ControlRefusal::Stopped),
        UnitOperation::Start
        | UnitOperation::Stop
        | UnitOperation::Restart
        | UnitOperation::Reload => None,
    }
}

/// Whether the unit's own file lies where `systemctl mask` writes its
/// link: `/etc/systemd/system`, or `~/.config/systemd/user` for a user
/// unit. systemd refuses the mask with `File … already exists`.
pub fn file_blocks_mask(unit: &UnitInfo, scope: UnitScope) -> bool {
    unit.file
        .as_deref()
        .and_then(Path::parent)
        .is_some_and(|folder| match scope {
            UnitScope::System => folder == Path::new(SYSTEM_UNIT_FOLDER),
            UnitScope::User => folder.ends_with(USER_UNIT_FOLDER),
        })
}

/// Whether the session lives on `unit`.
pub(crate) fn critical(unit: &UnitName) -> bool {
    CRITICAL.contains(&unit.as_str())
}

/// Whether `operation` on `unit` asks first: stopping or restarting what
/// the session lives on.
pub fn asks_first(operation: UnitOperation, unit: &UnitName) -> bool {
    matches!(operation, UnitOperation::Stop | UnitOperation::Restart) && critical(unit)
}

/// One operation run at once in the Console, past the queue.
#[must_use = "a plan does nothing until it is run"]
pub fn plan_control(operation: UnitOperation, scope: UnitScope, unit: UnitName) -> Plan {
    let units = TargetList::one(unit);

    Plan::new([match scope {
        UnitScope::System => PlannedAction::Root(RootAction::ControlUnits { operation, units }),
        UnitScope::User => PlannedAction::User(UserAction::ControlUserUnits { operation, units }),
    }])
}

/// The command that makes systemd read changed unit files again.
pub const fn daemon_reload(scope: UnitScope) -> &'static str {
    match scope {
        UnitScope::System => "sudo systemctl daemon-reload",
        UnitScope::User => "systemctl --user daemon-reload",
    }
}

/// The unit's journal in the Console. Reading it needs no root.
#[must_use = "a plan does nothing until it is run"]
pub fn plan_logs(scope: UnitScope, unit: UnitName) -> Plan {
    Plan::user(UserAction::UnitLogs { unit, scope })
}
