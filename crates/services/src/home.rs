//! What Home's status shows: the counts of the checks that worked, the
//! checks that failed, the pending updates and the facts besides them.

pub mod details;
pub mod stats;
#[cfg(test)]
mod tests;

use std::collections::BTreeSet;
use std::path::PathBuf;

use jiff::Timestamp;
use toolbox_core::features::maintenance::Leftovers;
use toolbox_core::features::status::{
    STALE_AFTER_DAYS, cleanup_due, days_since, disk_low, is_stale,
};
use toolbox_plan::{PackageName, UnitName};
use toolbox_system::{Facts, HealthIssue, HealthLevel, Host, PendingUpdate, ProbeError, Status};

/// How garuda-health's line about the failed services starts.
const FAILED_SERVICES: &str = "Failed systemd services found: ";

/// One of the status checks, for the words of its failure and of the all
/// clear. The order is the order the all clear lists them in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Check {
    Updates,
    Aur,
    Merges,
    LastUpdate,
    Disk,
    Services,
    Cleanup,
    Health,
}

/// The status as Home shows it. A check that did not work counts as
/// nothing found, `failed` lists it with its reason.
#[derive(Debug)]
pub struct Overview<'status> {
    pub updates: usize,
    pub aur_updates: usize,
    /// The repositories' updates, then the AUR's.
    pub pending: Vec<Pending<'status>>,
    pub merges: &'status [PathBuf],
    /// Days since the last update, `None` when the log names none.
    pub days: Option<u64>,
    pub stale: bool,
    /// The worst level garuda-health found, `None` below a warning.
    pub health: Option<HealthLevel>,
    /// Without garuda-health the figure is not known for good, as on plain Arch.
    pub health_missing: bool,
    pub health_fixable: bool,
    /// The worst level of what the health row lists, `None` when it has
    /// nothing to list.
    pub health_row: Option<HealthLevel>,
    /// garuda-health's messages above the level of a note.
    pub health_messages: Vec<&'status str>,
    /// Everything garuda-health found, notes included.
    pub issues: &'status [HealthIssue],
    /// What the facts read adds, quiet until it was read.
    pub machine: MachineChecks<'status>,
    pub failed: Vec<(Check, String)>,
    /// The checks that gave an answer, in the order the all clear lists.
    pub ran: Vec<Check>,
}

/// The checks of the facts read: the disk, the services and the clean-up.
#[derive(Debug, Default)]
pub struct MachineChecks<'status> {
    pub disk_low: bool,
    pub failed_units: &'status [UnitName],
    pub orphans: usize,
    /// Bytes in pacman's package cache.
    pub package_cache: u64,
    /// Orphans or a big cache are worth cleaning up.
    pub cleanup: bool,
}

#[derive(Debug, PartialEq, Eq)]
pub struct Pending<'status> {
    pub name: &'status PackageName,
    pub from: &'status str,
    pub to: &'status str,
    pub source: Source,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Source {
    Repo,
    Aur,
}

/// Whether a finished system update waits for a restart.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reboot {
    Pending,
    NotPending,
}

impl Reboot {
    /// An unread host waits for nothing.
    pub fn of(host: Option<&Host>) -> Self {
        if host.is_some_and(|host| host.reboot_pending) {
            Self::Pending
        } else {
            Self::NotPending
        }
    }
}

/// One thing to act on, from [`Overview::rows`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Row {
    Updates,
    Aur,
    Stale,
    Merges,
    Disk,
    Services,
    Cleanup,
    Health(HealthLevel),
    Restart,
}

/// The status read as the Packages page takes it: `Unread` while no read
/// has an answer, `Failed` when the last read failed, else the status.
#[derive(Clone, Copy, Debug)]
pub enum StatusRead<'status> {
    Unread,
    Failed,
    Read(&'status Status),
}

/// Where the pending updates stand for the Packages page. Only a read
/// status gives a count, so the Updates chip never says 0 for updates
/// nobody checked.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Updates {
    Unread,
    Failed,
    /// The installed packages with a pending repository or AUR update.
    Known(BTreeSet<PackageName>),
}

impl<'status> Overview<'status> {
    /// Whether `check` could not be read.
    #[cfg(test)]
    pub(crate) fn failed_check(&self, check: Check) -> bool {
        self.failed.iter().any(|(failed, _)| *failed == check)
    }

    pub fn of(status: &'status Status, now: Timestamp) -> Self {
        let updates = found(&status.updates);
        let aur_updates = found(&status.aur_updates);
        let issues = found(&status.health);
        let last = status.last_update.as_ref().ok().copied().flatten();

        let mut overview = Self {
            updates: updates.len(),
            aur_updates: aur_updates.len(),
            pending: listed(updates, Source::Repo)
                .chain(listed(aur_updates, Source::Aur))
                .collect(),
            merges: found(&status.merges),
            days: last.map(|last| days_since(last, now)),
            stale: last.is_some_and(|last| is_stale(last, now, STALE_AFTER_DAYS)),
            health: issues
                .iter()
                .map(|issue| issue.level)
                .max()
                .filter(|level| *level > HealthLevel::Info),
            health_missing: matches!(status.health, Err(ProbeError::Unavailable)),
            health_fixable: issues.iter().any(|issue| issue.fix_available),
            health_row: None,
            health_messages: Vec::new(),
            issues,
            machine: MachineChecks::default(),
            ran: [
                (Check::Updates, status.updates.is_ok()),
                (Check::Aur, status.aur_updates.is_ok()),
                (Check::Merges, status.merges.is_ok()),
                (Check::Health, status.health.is_ok()),
            ]
            .into_iter()
            .filter_map(|(check, answered)| answered.then_some(check))
            .collect(),
            failed: [
                (Check::Updates, reason(&status.updates)),
                (Check::Aur, reason(&status.aur_updates)),
                (Check::Merges, reason(&status.merges)),
                (Check::LastUpdate, reason(&status.last_update)),
                (Check::Health, reason(&status.health)),
            ]
            .into_iter()
            .filter_map(|(check, reason)| Some((check, reason?)))
            .collect(),
        };

        overview.list_health();
        overview
    }

    /// The failed services have a row of their own that opens them, so the
    /// health row leaves out garuda-health's line about them.
    fn list_health(&mut self) {
        let named = !self.machine.failed_units.is_empty();
        let listed = || {
            self.issues.iter().filter(move |issue| {
                issue.level != HealthLevel::Info
                    && !(named && issue.message.starts_with(FAILED_SERVICES))
            })
        };

        let messages = listed().map(|issue| issue.message.as_str()).collect();
        let worst = listed().map(|issue| issue.level).max();
        self.health_messages = messages;
        self.health_row = worst;
    }

    #[must_use = "returns the new value, the old one stays as it was"]
    pub fn with_facts(mut self, facts: &'status Facts) -> Self {
        let orphans = facts.orphans.as_ref().map_or(0, Vec::len);
        let package_cache = facts.package_cache.as_ref().copied().unwrap_or_default();

        self.machine.disk_low = facts
            .disk
            .as_ref()
            .is_ok_and(|disk| disk_low(disk.free, disk.total));
        self.machine.failed_units = found(&facts.failed_units);
        self.list_health();
        self.machine.orphans = orphans;
        self.machine.package_cache = package_cache;
        self.machine.cleanup = cleanup_due(orphans, package_cache);

        let cleanup_ran = facts.orphans.is_ok() || facts.package_cache.is_ok();
        let added = [
            (Check::Disk, facts.disk.is_ok()),
            (Check::Services, facts.failed_units.is_ok()),
            (Check::Cleanup, cleanup_ran),
        ];

        // Health comes last in the list, after the facts.
        let health = self.ran.pop_if(|check| *check == Check::Health);
        self.ran.extend(
            added
                .into_iter()
                .filter_map(|(check, ran)| ran.then_some(check)),
        );
        self.ran.extend(health);

        let cleanup_failed = reason(&facts.orphans).or_else(|| reason(&facts.package_cache));
        self.failed.extend(
            [
                (Check::Disk, reason(&facts.disk)),
                (Check::Services, reason(&facts.failed_units)),
                (Check::Cleanup, cleanup_failed),
            ]
            .into_iter()
            .filter_map(|(check, reason)| Some((check, reason?))),
        );

        self
    }

    /// The rows of what needs action, in the order they show.
    pub fn rows(&self, reboot: Reboot) -> Vec<Row> {
        [
            (self.updates > 0).then_some(Row::Updates),
            (self.aur_updates > 0).then_some(Row::Aur),
            (self.stale && self.updates == 0).then_some(Row::Stale),
            (!self.merges.is_empty()).then_some(Row::Merges),
            self.machine.disk_low.then_some(Row::Disk),
            (!self.machine.failed_units.is_empty()).then_some(Row::Services),
            self.machine.cleanup.then_some(Row::Cleanup),
            self.health_row.map(Row::Health),
            (reboot == Reboot::Pending).then_some(Row::Restart),
        ]
        .into_iter()
        .flatten()
        .collect()
    }
}

impl Updates {
    /// A failed check of the repositories' or the AUR's updates fails the
    /// read. Without paru there is no AUR check to fail, which is no
    /// failure, and the repositories' updates still count.
    #[must_use = "the chip and the rows show what this decides"]
    pub fn of(read: StatusRead<'_>) -> Self {
        let status = match read {
            StatusRead::Unread => return Self::Unread,
            StatusRead::Failed => return Self::Failed,
            StatusRead::Read(status) => status,
        };

        let aur_failed = status
            .aur_updates
            .as_ref()
            .err()
            .is_some_and(|error| error.reason().is_some());

        if status.updates.is_err() || aur_failed {
            return Self::Failed;
        }

        Self::Known(
            [&status.updates, &status.aur_updates]
                .into_iter()
                .filter_map(|updates| updates.as_ref().ok())
                .flatten()
                .map(|update| update.name.clone())
                .collect(),
        )
    }

    pub const fn is_known(&self) -> bool {
        matches!(self, Self::Known(_))
    }
}

fn found<T>(result: &Result<Vec<T>, ProbeError>) -> &[T] {
    result.as_deref().unwrap_or_default()
}

fn listed(updates: &[PendingUpdate], source: Source) -> impl Iterator<Item = Pending<'_>> {
    updates.iter().map(move |update| Pending {
        name: &update.name,
        from: &update.from,
        to: &update.to,
        source,
    })
}

/// What the clean-ups of the Maintenance page find to do.
pub fn leftovers(facts: &Facts) -> Leftovers {
    Leftovers {
        orphans: facts.orphans.as_ref().ok().map(Vec::len),
        database_lock: facts.database_locked.as_ref().ok().copied(),
    }
}

fn reason<T>(result: &Result<T, ProbeError>) -> Option<String> {
    result.as_ref().err().and_then(ProbeError::reason)
}
