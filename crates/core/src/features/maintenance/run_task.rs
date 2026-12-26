//! The tasks `maintenance run` takes on the command line.

#[cfg(test)]
mod tests;

use toolbox_plan::procedure::Program;

use super::Operation;
use super::page::{Repair, ordered_operations};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RunTask {
    Operation(Operation),
    /// The queue never holds it, as paru asks its own questions.
    AurUpgrade,
    RankMirrors,
    /// A root shell in the installed system, from the live ISO.
    Chroot,
    Repair(Repair),
}

impl RunTask {
    /// In the order `maintenance list` prints them.
    pub fn all() -> impl Iterator<Item = Self> {
        ordered_operations()
            .into_iter()
            .map(Self::Operation)
            .chain([Self::AurUpgrade, Self::RankMirrors, Self::Chroot])
            .chain(Repair::all().map(Self::Repair))
    }

    pub fn from_key(key: &str) -> Option<Self> {
        Self::all().find(|task| task.key() == key)
    }

    pub const fn key(self) -> &'static str {
        match self {
            Self::Operation(operation) => operation.into_str(),
            Self::AurUpgrade => "aur-upgrade",
            Self::RankMirrors => "rank-mirrors",
            Self::Chroot => "chroot",
            Self::Repair(repair) => repair.key(),
        }
    }

    pub const fn detail_id(self) -> &'static str {
        match self {
            Self::Operation(operation) => operation.detail_id(),
            Self::AurUpgrade => "maintenance-op-aur-upgrade-detail",
            Self::RankMirrors => "maintenance-tool-chaotic-mirrors-detail",
            Self::Chroot => "cli-task-chroot-detail",
            Self::Repair(repair) => repair.detail_id(),
        }
    }

    /// The question before the task, which names its risk. `None` for a
    /// task that runs at once.
    pub const fn question_id(self) -> Option<&'static str> {
        match self {
            Self::Operation(operation) => operation.question_id(),
            Self::Repair(repair) => repair.question_id(),
            Self::AurUpgrade | Self::RankMirrors | Self::Chroot => None,
        }
    }

    /// The program it cannot run without. The ranking installs its own.
    pub const fn needs(self) -> Option<&'static str> {
        match self {
            Self::Chroot => Some(Program::GarudaChroot.path()),
            Self::Repair(repair) => Some(repair.program()),
            Self::Operation(_) | Self::AurUpgrade | Self::RankMirrors => None,
        }
    }
}
