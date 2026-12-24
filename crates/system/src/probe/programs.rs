//! The reads of a snapshot that start a program.

use toolbox_state::boot::Machine;
use toolbox_state::parts::MergeCopies;

use super::Sources;
use crate::error::ProbeError;
use crate::status::{joined, merge_copies};
use crate::units::{SystemUnitFiles, UserUnitFiles};

pub struct Answers {
    pub units: UnitFiles,
    pub merges: Result<MergeCopies, ProbeError>,
    pub machine: Result<Machine, ProbeError>,
}

pub type UnitFiles = (
    Result<SystemUnitFiles, ProbeError>,
    Result<UserUnitFiles, ProbeError>,
);

impl Answers {
    /// Asks them beside each other, so programs that hang are waited for
    /// once and hold none of the others.
    pub fn of(sources: &Sources) -> Self {
        std::thread::scope(|scope| {
            let system_units = scope.spawn(|| sources.units.system_unit_files());
            let user_units = scope.spawn(|| sources.units.user_unit_files());
            let merges = scope.spawn(|| merge_copies(sources.merges.as_ref()));
            let machine = scope.spawn(|| sources.boot.virtual_machine());

            Self {
                units: (joined(system_units), joined(user_units)),
                merges: joined(merges),
                machine: joined(machine),
            }
        })
    }
}
