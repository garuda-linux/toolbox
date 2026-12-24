//! Pending updates from the repositories (`checkupdates`) and the AUR
//! (`paru -Qua`). Both print `name old -> new`, one update per line.

mod order;
#[cfg(test)]
mod tests;

use std::ffi::OsString;
use std::path::PathBuf;

pub use order::AurOrderSource;
#[cfg(any(feature = "selftest", feature = "testing"))]
pub use order::SampleAurOrders;
use toolbox_config::Paths;
use toolbox_exec::{Environment, locate_program};
use toolbox_plan::PackageName;
use toolbox_plan::procedure::Program;
use toolbox_state::parts::UnreadRepositories;
use toolbox_text::OutsideText;

use crate::command;
use crate::error::{ProbeError, SourceError};
use crate::packages::{Libalpm, SYSTEM_CONFIG};

/// paru's mark for an update `IgnorePkg` holds back. An update never
/// installs it, so it is not pending.
const IGNORED: &str = "[ignored]";

/// `from` and `to` hold the versions as the program printed them, not a
/// validated value, so they are shown and never passed to a command.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PendingUpdate {
    pub name: PackageName,
    pub from: OutsideText,
    pub to: OutsideText,
}

pub trait UpdateSource: Send + Sync {
    /// Pending updates from the sync repositories, in the program's order.
    /// Slow: it syncs a copy of the package databases first.
    ///
    /// # Errors
    ///
    /// [`ProbeError::Unavailable`] without the program,
    /// a failed [`ProbeError`] when the sync or the program fails.
    fn pending(&self) -> Result<Vec<PendingUpdate>, ProbeError>;
}

pub trait AurUpdateSource: Send + Sync {
    /// Pending updates of foreign packages found in the AUR. Slow: it asks
    /// the AUR over the network.
    ///
    /// # Errors
    ///
    /// [`ProbeError::Unavailable`] without an AUR helper or as root,
    /// a failed [`ProbeError`] when the AUR cannot be asked.
    fn pending_aur(&self) -> Result<Vec<PendingUpdate>, ProbeError>;
}

/// [`UpdateSource`] through `checkupdates` from pacman-contrib.
///
/// It syncs a temporary database (`$TMPDIR/checkup-db-$UID`) under fakeroot, so it
/// needs no root and leaves the system's databases alone. Root may run
/// it too (pacman-contrib 1.13.1 has no root check). Two runs of one user
/// at once would sync that one copy together, so each holds `lock` first.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Checkupdates {
    program: OsString,
    /// `None` without a cache folder.
    lock: Option<PathBuf>,
}

/// [`AurUpdateSource`] through `paru`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Paru {
    program: OsString,
    /// paru must never run as root (see the architecture notes). Off only
    /// for test stand-ins.
    refuse_root: bool,
    /// The `pacman.conf` paru reads. `None` only for test stand-ins.
    config: Option<PathBuf>,
}

impl Checkupdates {
    /// `checkupdates` at its fixed path.
    #[must_use = "the adapter does nothing until asked"]
    pub fn new() -> Self {
        Self {
            program: locate_program(Program::Checkupdates, Environment::Inherited).into(),
            lock: Paths::from_process()
                .cache_dir()
                .map(|cache| cache.join("checkupdates.lock")),
        }
    }

    /// Another program with checkupdates' interface, looked up like a
    /// command.
    #[must_use = "the adapter does nothing until asked"]
    #[cfg(test)]
    pub(crate) fn with_program(program: impl Into<OsString>) -> Self {
        Self {
            program: program.into(),
            lock: None,
        }
    }

    #[cfg(test)]
    pub(crate) fn locked_by(self, lock: PathBuf) -> Self {
        Self {
            lock: Some(lock),
            ..self
        }
    }
}

impl Default for Checkupdates {
    fn default() -> Self {
        Self::new()
    }
}

impl UpdateSource for Checkupdates {
    /// Exit 0 lists updates, 2 means none, 1 is a failure (no fakeroot,
    /// the sync failed). checkupdates already drops ignored packages, so
    /// an output without one update is none it wrote.
    fn pending(&self) -> Result<Vec<PendingUpdate>, ProbeError> {
        let _held = self.lock.as_deref().and_then(|lock| {
            toolbox_fs::locked(lock)
                .inspect_err(|error| {
                    tracing::warn!("checkupdates runs without {}: {error}", lock.display());
                })
                .ok()
        });

        let finished = command::run(&self.program, &["--nocolor"])?;

        match finished.status.code() {
            Some(0) => {
                let updates = parse_updates(&finished.stdout);

                if updates.is_empty()
                    && let Some(unreadable) = finished.unreadable()
                {
                    return Err(unreadable);
                }

                Ok(updates)
            }
            Some(2) => Ok(Vec::new()),
            Some(_) | None => Err(finished.failure()),
        }
    }
}

impl Paru {
    /// `paru` itself, refused as root.
    #[must_use = "the adapter does nothing until asked"]
    pub fn new() -> Self {
        Self {
            program: locate_program(Program::Paru, Environment::Inherited).into(),
            refuse_root: true,
            config: Some(SYSTEM_CONFIG.into()),
        }
    }

    /// Another program with paru's `-Qua` interface, looked up like a
    /// command, without the root check.
    #[must_use = "the adapter does nothing until asked"]
    #[cfg(test)]
    pub(crate) fn with_program(program: impl Into<OsString>) -> Self {
        Self {
            program: program.into(),
            refuse_root: false,
            config: None,
        }
    }

    #[cfg(test)]
    pub(crate) fn beside(self, config: PathBuf) -> Self {
        Self {
            config: Some(config),
            ..self
        }
    }

    /// `updates`, unless a repository could not be read. paru takes every
    /// package for foreign that no database offers, and lists the updates
    /// of the AUR packages of the same name.
    fn foreign_only(&self, updates: Vec<PendingUpdate>) -> Result<Vec<PendingUpdate>, ProbeError> {
        if !updates.is_empty()
            && let Some(config) = self.config.clone()
            && let Some(names) =
                UnreadRepositories(Libalpm::reading(config).unread_repositories()).named()
        {
            return Err(SourceError::UnreadRepositories { names }.into());
        }

        Ok(updates)
    }

    /// Runs paru with `args` as the user, never as root.
    fn run(&self, args: &[&str], skipped: &str) -> Result<command::Finished, ProbeError> {
        if self.refuse_root && rustix::process::geteuid().is_root() {
            tracing::warn!("paru is not run as root, {skipped}");
            return Err(ProbeError::Unavailable);
        }

        command::run(&self.program, args)
    }
}

impl Default for Paru {
    fn default() -> Self {
        Self::new()
    }
}

impl AurUpdateSource for Paru {
    /// Exit 0 lists updates. Exit 1 with nothing printed and no `error:`
    /// means none. paru also exits with 1 when the AUR cannot be reached,
    /// then it says `error:` on stderr.
    fn pending_aur(&self) -> Result<Vec<PendingUpdate>, ProbeError> {
        let finished = self.run(&["-Qua"], "AUR updates are not checked")?;
        let complained = finished
            .stderr
            .lines()
            .any(|line| line.trim_start().starts_with("error:"));

        match finished.status.code() {
            Some(0) => self.foreign_only(parse_updates(&finished.stdout)),
            Some(1) if finished.stdout.trim().is_empty() && !complained => Ok(Vec::new()),
            Some(_) | None => Err(finished.failure()),
        }
    }
}

/// `name old -> new` lines, with optional text after them. Ignored
/// updates, invalid names and other lines are left out.
fn parse_updates(output: &str) -> Vec<PendingUpdate> {
    output.lines().filter_map(parse_update).collect()
}

fn parse_update(line: &str) -> Option<PendingUpdate> {
    let mut words = line.split_whitespace();
    let (name, from, arrow, to) = (words.next()?, words.next()?, words.next()?, words.next()?);

    if arrow != "->" {
        tracing::debug!("not an update: {line}");
        return None;
    }

    if words.any(|word| word == IGNORED) {
        return None;
    }

    match PackageName::new(name) {
        Ok(name) => Some(PendingUpdate {
            name,
            from: toolbox_text::plain(from),
            to: toolbox_text::plain(to),
        }),
        Err(error) => {
            tracing::debug!("skipped: {error}");
            None
        }
    }
}
