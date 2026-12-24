//! The packages of a repository group, as `pacman -Sg` lists them.

use std::collections::BTreeSet;
use std::ffi::OsString;
use std::path::PathBuf;

use toolbox_exec::{Environment, locate_program};
use toolbox_plan::PackageName;
use toolbox_plan::procedure::Program;

use super::{SYSTEM_CONFIG, pacman_conf, sync};
use crate::error::ProbeError;
use crate::{command, names};

/// What pacman says of a name no repository has a group for.
const NO_GROUP: &str = "was not found";

/// The groups of the synced repositories, through `pacman`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PacmanGroups {
    program: OsString,
    /// The `pacman.conf` pacman reads. `None` only for test stand-ins.
    config: Option<PathBuf>,
}

impl PacmanGroups {
    /// `pacman` at its fixed path.
    #[must_use = "the adapter does nothing until asked"]
    pub fn system() -> Self {
        Self::with_program(
            locate_program(Program::Pacman, Environment::Inherited),
            Some(SYSTEM_CONFIG.into()),
        )
    }

    /// Another program with pacman's interface, looked up like a command.
    #[must_use = "the adapter does nothing until asked"]
    pub(crate) fn with_program(program: impl Into<OsString>, config: Option<PathBuf>) -> Self {
        Self {
            program: program.into(),
            config,
        }
    }

    /// The packages of the group `name`, none when no repository has it.
    ///
    /// # Errors
    ///
    /// [`ProbeError::Unavailable`] without pacman, a failed [`ProbeError`]
    /// when it cannot read its databases.
    pub fn packages_of(&self, name: &PackageName) -> Result<BTreeSet<PackageName>, ProbeError> {
        if let Some(config) = &self.config {
            sync::refuse_non_files(&pacman_conf::read(config)?)?;
        }

        let finished = command::run(&self.program, &["-Sg", name.as_str()])?;

        if finished.status.success() {
            Ok(parse_group(&finished.stdout))
        } else if finished.stderr.contains(NO_GROUP) {
            Ok(BTreeSet::new())
        } else {
            Err(finished.failure())
        }
    }
}

/// A line is `<group> <package>`.
pub(super) fn parse_group(output: &str) -> BTreeSet<PackageName> {
    names::valid(
        output
            .lines()
            .filter_map(|line| line.split_once(' '))
            .map(|(_group, package)| package.trim()),
    )
}
