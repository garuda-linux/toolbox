#[cfg(test)]
mod tests;

use toolbox_plan::{Toggle, UnitScope};

use super::wish::queued_wishes;
use super::{FileState, Filter, UnitInfo, UnitOrder, pick};
use crate::ChangeSet;

#[derive(Debug)]
pub struct Row<'units> {
    pub unit: &'units UnitInfo,
    pub enable: Option<Toggle>,
    pub mask: Option<Toggle>,
    /// What the unit will be once the queue is applied.
    pub enabled: bool,
    pub masked: bool,
}

/// Why a unit has no At boot state: `systemctl enable` leaves it as it is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NoBootSwitch {
    /// Its unit file has no `[Install]` section.
    Static,
    /// systemd made it at runtime, it has no unit file to enable.
    Transient,
}

impl Row<'_> {
    /// A masked unit, or one without a boot switch, has no boot state to
    /// switch.
    pub const fn switchable(&self) -> bool {
        !self.masked && no_boot_switch(self.unit.file_state).is_none()
    }
}

pub const fn no_boot_switch(file: FileState) -> Option<NoBootSwitch> {
    match file {
        FileState::Static => Some(NoBootSwitch::Static),
        FileState::Transient => Some(NoBootSwitch::Transient),
        FileState::Enabled
        | FileState::Disabled
        | FileState::Masked
        | FileState::MaskedRuntime
        | FileState::Indirect
        | FileState::Generated
        | FileState::Linked
        | FileState::Alias
        | FileState::Bad
        | FileState::Other
        | FileState::Unknown => None,
    }
}

pub fn rows<'units>(
    units: &'units [UnitInfo],
    filter: &Filter,
    order: UnitOrder,
    scope: UnitScope,
    changes: &ChangeSet,
) -> Vec<Row<'units>> {
    pick(units, filter, order)
        .into_iter()
        .map(|unit| {
            let (enable, mask) = queued_wishes(&unit.name, scope, changes);

            Row {
                unit,
                enable,
                mask,
                enabled: enable.map_or(unit.file_state == FileState::Enabled, Toggle::is_on),
                masked: unit.file_state.mask().after(mask).is_on(),
            }
        })
        .collect()
}
