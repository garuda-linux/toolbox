//! The systemd units of the system and of the user's session, and which of
//! them are enabled or masked, from `systemctl list-unit-files`
//! and the links of enabled instances.

mod instances;
#[cfg(test)]
mod tests;

use core::str::SplitWhitespace;
use std::collections::BTreeSet;
use std::ffi::OsString;
use std::path::PathBuf;
use std::sync::Arc;

use instances::own_files;
pub use instances::{dead_links, link_roots, linked_instances};
use toolbox_exec::{Environment, locate_program};
use toolbox_plan::procedure::Program;
use toolbox_plan::{UnitName, UnitScope};
use toolbox_state::packages::template_of;
use toolbox_state::parts::{
    EnabledUnits, EnabledUserUnits, ListedUnits, ListedUserUnits, MaskLimits, MaskedUnits,
    MaskedUserUnits, SystemMaskLimits, UserMaskLimits,
};

use crate::command::{self, Finished};
use crate::error::{ProbeError, SourceError, Subject};
use crate::names;

/// Only `enabled`, not `enabled-runtime`: runtime links live in `/run` and
/// vanish at the next boot. Counting them would let a queued enable drop
/// out as done while the unit stays off after a reboot.
const ENABLED: &str = "enabled";

/// Only `masked`, not `masked-runtime`, for the same reason as [`ENABLED`].
const MASKED: &str = "masked";

const MASKED_RUNTIME: &str = "masked-runtime";

/// A file that only names another unit.
const ALIAS: &str = "alias";

/// What `sd_booted(3)` looks at.
const SYSTEMD_BOOTED: &str = "/run/systemd/system";

const USER: [&str; 1] = ["--user"];

const FAILED_ARGS: [&str; 5] = [
    "list-units",
    "--state=failed",
    "--no-legend",
    "--no-pager",
    "--plain",
];

/// Answers which units start on their own and which can never start.
pub trait UnitSource: Send + Sync {
    /// The unit files of the whole system.
    ///
    /// # Errors
    ///
    /// [`ProbeError::Unavailable`] without systemd,
    /// a failed [`ProbeError`] when the manager gives no answer.
    fn system_unit_files(&self) -> Result<SystemUnitFiles, ProbeError>;

    /// The unit files of the user's own service manager.
    ///
    /// # Errors
    ///
    /// As for [`UnitSource::system_unit_files`].
    fn user_unit_files(&self) -> Result<UserUnitFiles, ProbeError>;
}

/// The unit files of the whole system, from one listing.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SystemUnitFiles {
    pub enabled: EnabledUnits,
    pub masked: MaskedUnits,
    pub listed: ListedUnits,
    pub limits: SystemMaskLimits,
}

/// The unit files of the user's own service manager, from one listing.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UserUnitFiles {
    pub enabled: EnabledUserUnits,
    pub masked: MaskedUserUnits,
    pub listed: ListedUserUnits,
    pub limits: UserMaskLimits,
}

/// What one `list-unit-files` run answers.
#[derive(Debug, Default, PartialEq, Eq)]
struct UnitFileStates {
    enabled: BTreeSet<UnitName>,
    masked: BTreeSet<UnitName>,
    listed: BTreeSet<UnitName>,
    limits: MaskLimits,
}

/// Answers which system units stopped with an error.
pub trait FailedUnitSource: Send + Sync {
    /// Units of the whole system in the `failed` state, sorted by name.
    ///
    /// # Errors
    ///
    /// As for [`UnitSource::system_unit_files`]. A missing systemctl fails
    /// while systemd runs, as services may have failed unseen.
    fn failed_units(&self) -> Result<Vec<UnitName>, ProbeError>;
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Systemctl {
    program: OsString,
    system_links: Vec<PathBuf>,
    user_links: Vec<PathBuf>,
    /// The folder that is there while systemd runs the system.
    booted: PathBuf,
}

impl Systemctl {
    /// `systemctl` at its fixed path, see `toolbox_exec::locate_program`.
    #[must_use = "the adapter does nothing until asked"]
    pub fn new() -> Self {
        Self {
            program: locate_program(Program::Systemctl, Environment::Inherited).into(),
            system_links: link_roots(UnitScope::System),
            user_links: link_roots(UnitScope::User),
            booted: PathBuf::from(SYSTEMD_BOOTED),
        }
    }

    /// Another program with systemctl's interface, looked up like a command,
    /// on a system without enabled instances.
    #[must_use = "the adapter does nothing until asked"]
    #[cfg(test)]
    pub(crate) fn with_program(program: impl Into<OsString>) -> Self {
        Self {
            program: program.into(),
            system_links: Vec::new(),
            user_links: Vec::new(),
            booted: PathBuf::from(SYSTEMD_BOOTED),
        }
    }

    fn list(&self, scope: &[&str], links: &[PathBuf]) -> Result<UnitFileStates, ProbeError> {
        let args = list_args(scope);
        let finished = command::run_local(&self.program, &args)?;

        if finished.status.success() || nothing_listed(&finished) {
            let mut states = parse_listed(&finished.stdout).with_instances(linked_instances(links));

            // systemctl puts its links in the first folder.
            if let Some(folder) = links.first() {
                states.limits.own_files = own_files(folder);
            }

            return Ok(states);
        }

        Err(finished.failure())
    }
}

impl UnitFileStates {
    /// An instance with a file of its own is in the listing already, and
    /// one whose template is gone or masked never starts.
    fn with_instances(mut self, linked: BTreeSet<UnitName>) -> Self {
        let starts = |unit: &UnitName| {
            !self.listed.contains(unit)
                && template_of(unit).is_some_and(|template| {
                    self.listed.contains(&template) && !self.masked.contains(&template)
                })
        };

        let instances: Vec<UnitName> = linked.into_iter().filter(starts).collect();
        self.enabled.extend(instances);
        self
    }
}

impl Default for Systemctl {
    fn default() -> Self {
        Self::new()
    }
}

impl UnitSource for Systemctl {
    fn system_unit_files(&self) -> Result<SystemUnitFiles, ProbeError> {
        self.list(&[], &self.system_links)
            .map(|states| SystemUnitFiles {
                enabled: EnabledUnits(states.enabled),
                masked: MaskedUnits(states.masked),
                listed: ListedUnits(states.listed),
                limits: SystemMaskLimits(states.limits),
            })
    }

    fn user_unit_files(&self) -> Result<UserUnitFiles, ProbeError> {
        self.list(&USER, &self.user_links)
            .map(|states| UserUnitFiles {
                enabled: EnabledUserUnits(states.enabled),
                masked: MaskedUserUnits(states.masked),
                listed: ListedUserUnits(states.listed),
                limits: UserMaskLimits(states.limits),
            })
    }
}

impl FailedUnitSource for Systemctl {
    fn failed_units(&self) -> Result<Vec<UnitName>, ProbeError> {
        match command::run_local(&self.program, &FAILED_ARGS).and_then(Finished::answer) {
            Ok(output) => Ok(parse_failed(&output).into_iter().collect()),
            Err(ProbeError::Unavailable) if self.booted.is_dir() => {
                Err(ProbeError::Failed(SourceError::Io {
                    what: Subject::Data(self.program.display().to_string()),
                    error: Arc::new(rustix::io::Errno::NOENT.into()),
                }))
            }
            Err(error) => Err(error),
        }
    }
}

/// Lines of `UNIT LOAD ACTIVE SUB DESCRIPTION`. The active state is
/// checked again, so a summary line does not count as a unit.
fn parse_failed(output: &str) -> BTreeSet<UnitName> {
    units_where(output, |mut columns| columns.nth(1) == Some("failed"))
}

/// The arguments of the one listing per scope.
fn list_args<'a>(scope: &[&'a str]) -> Vec<&'a str> {
    scope
        .iter()
        .copied()
        .chain(["list-unit-files", "--no-legend", "--no-pager", "--plain"])
        .collect()
}

/// systemctl exits 1 with nothing printed when it lists no unit file, which
/// is an empty listing. A message on stderr is a failure, such as the user
/// scope without its bus.
fn nothing_listed(finished: &Finished) -> bool {
    finished.status.code() == Some(1)
        && finished.stdout.trim().is_empty()
        && finished.stderr.trim().is_empty()
}

/// Lines of `UNIT STATE [PRESET]`, split by state. A runtime state such as
/// `enabled-runtime` is neither enabled nor masked.
fn parse_listed(output: &str) -> UnitFileStates {
    UnitFileStates {
        enabled: units_where(output, |mut columns| columns.next() == Some(ENABLED)),
        masked: units_where(output, |mut columns| columns.next() == Some(MASKED)),
        listed: units_where(output, |mut columns| columns.next().is_some()),
        limits: MaskLimits {
            at_runtime: units_where(output, |mut columns| columns.next() == Some(MASKED_RUNTIME)),
            own_files: BTreeSet::new(),
            aliases: units_where(output, |mut columns| columns.next() == Some(ALIAS)),
        },
    }
}

/// The units of the lines whose columns after the name `wanted` takes.
fn units_where(output: &str, wanted: impl Fn(SplitWhitespace<'_>) -> bool) -> BTreeSet<UnitName> {
    names::valid(output.lines().filter_map(|line| {
        let mut columns = line.split_whitespace();
        let unit = columns.next()?;

        wanted(columns).then_some(unit)
    }))
}
