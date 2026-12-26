#[cfg(test)]
mod tests;

pub mod ids;
pub mod opening;
pub mod page;
mod recheck;
mod run_task;

use std::borrow::Cow;
use std::sync::LazyLock;

use serde::{Deserialize, Serialize};
use toolbox_plan::{
    KnownPackage, PackageName, Plan, PlannedAction, Questions, RemoteAction, RootAction, Toggle,
    Upgrader, UserAction,
};
use toolbox_state::parts::InstalledPackages;

use self::page::upgrader;
pub(super) use self::recheck::recheck;
pub use self::recheck::{fell_back_to_pacman, queued_upgrader};
pub use self::run_task::RunTask;
use crate::domain::{Domain, Stage, Staged, Summary};
use crate::features::live::plan_chroot;
use crate::features::{Guard, Guarded};
use crate::{ChangeSet, Snapshot, SummaryCode};

static GARUDA_UPDATE_PACKAGE: LazyLock<PackageName> =
    LazyLock::new(|| const { KnownPackage::new("garuda-update") }.name());

static GARUDA_HEALTH_PACKAGE: LazyLock<PackageName> =
    LazyLock::new(|| const { KnownPackage::new("garuda-health") }.name());

pub static RATE_MIRRORS_PACKAGE: LazyLock<PackageName> =
    LazyLock::new(|| const { KnownPackage::new("rate-mirrors") }.name());

/// Cleaning up comes after every root stage that installs or removes
/// packages, and before the user's session so it adds no second helper
/// start.
const CLEANUP: Stage = Stage::USER_SESSION.before(50);

/// What Home's clean-up row queues together: the orphans and the package
/// cache.
pub const CLEANUP_OPERATIONS: [Operation; 2] =
    [Operation::RemoveOrphans, Operation::CleanPackageCache];

/// A second upgrade replaces the queued one, so the list of changes has one
/// row and its key removes it.
///
/// Its [`Operation`] is the task without its data. The variant order is
/// the run order: keys and the lock first, so the upgrade can work, then
/// cleaning up. An operation's string is its key in the queue and on the
/// page.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, strum::EnumDiscriminants)]
#[serde(tag = "kind", rename_all = "kebab-case")]
#[strum_discriminants(
    name(Operation),
    derive(
        Hash,
        PartialOrd,
        Ord,
        Serialize,
        Deserialize,
        strum::IntoStaticStr,
        strum::VariantArray
    ),
    serde(rename_all = "kebab-case"),
    strum(serialize_all = "kebab-case", const_into_str)
)]
pub enum Task {
    RefreshKeyring,
    RemoveDatabaseLock,
    UpgradeSystem { upgrader: Upgrader },
    RemoveOrphans,
    CleanPackageCache,
}

/// Whether garuda-update's program is there, for a snapshot that does not
/// list the installed packages yet.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Program {
    Found,
    #[default]
    Missing,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RunNow {
    UpgradeSystem,
    /// paru asks its questions in the Console's terminal.
    AurUpgrade,
    HealthFix,
    /// The findings show in the Console.
    HealthCheck,
    /// A root shell in the installed system, from the live ISO.
    Chroot,
}

/// What the system holds that a clean-up removes, `None` where unread.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Leftovers {
    pub orphans: Option<usize>,
    /// Whether `/var/lib/pacman/db.lck` is there.
    pub database_lock: Option<bool>,
}

impl Operation {
    const fn stage(self) -> Stage {
        match self {
            Self::RemoveOrphans | Self::CleanPackageCache => CLEANUP,
            Self::RefreshKeyring | Self::RemoveDatabaseLock | Self::UpgradeSystem => {
                Stage::REPOSITORIES
            }
        }
    }

    /// Whether a system with `leftovers` is known to give it nothing to do.
    pub const fn needless(self, leftovers: Leftovers) -> bool {
        match self {
            Self::RemoveOrphans => matches!(leftovers.orphans, Some(0)),
            Self::RemoveDatabaseLock => matches!(leftovers.database_lock, Some(false)),
            Self::RefreshKeyring | Self::UpgradeSystem | Self::CleanPackageCache => false,
        }
    }

    /// Removing orphans and cleaning the cache take what no later click
    /// brings back.
    pub const fn asks_first(self) -> bool {
        self.question_id().is_some()
    }

    pub const fn task(self, upgrader: Upgrader) -> Task {
        match self {
            Self::RefreshKeyring => Task::RefreshKeyring,
            Self::RemoveDatabaseLock => Task::RemoveDatabaseLock,
            Self::UpgradeSystem => Task::UpgradeSystem { upgrader },
            Self::RemoveOrphans => Task::RemoveOrphans,
            Self::CleanPackageCache => Task::CleanPackageCache,
        }
    }

    /// The code of its sentence, spelled as its key.
    const fn code(self) -> SummaryCode {
        match self {
            Self::RefreshKeyring => SummaryCode::RefreshKeyring,
            Self::RemoveDatabaseLock => SummaryCode::RemoveDatabaseLock,
            Self::UpgradeSystem => SummaryCode::UpgradeSystem,
            Self::RemoveOrphans => SummaryCode::RemoveOrphans,
            Self::CleanPackageCache => SummaryCode::CleanPackageCache,
        }
    }
}

impl Task {
    pub fn operation(self) -> Operation {
        self.into()
    }

    const fn action(self) -> RootAction {
        match self {
            Self::RefreshKeyring => RootAction::RefreshKeyring,
            Self::RemoveDatabaseLock => RootAction::RemoveDatabaseLock,
            Self::UpgradeSystem { upgrader } => RootAction::UpgradeSystem { upgrader },
            Self::RemoveOrphans => RootAction::RemoveOrphans,
            Self::CleanPackageCache => RootAction::CleanPackageCache,
        }
    }
}

impl Program {
    /// The upgrader the program leaves, for a snapshot without packages.
    const fn upgrader(self) -> Upgrader {
        match self {
            Self::Found => Upgrader::GarudaUpdate,
            Self::Missing => Upgrader::Pacman,
        }
    }
}

impl RunNow {
    #[must_use = "a plan does nothing until it is run"]
    pub fn plan(self, snapshot: &Snapshot, program: Program) -> Plan {
        match self {
            Self::UpgradeSystem => plan_now(upgrade(snapshot, program)),
            Self::AurUpgrade => plan_aur_upgrade(),
            Self::HealthFix => plan_health_fix(),
            Self::HealthCheck => plan_health_check(),
            Self::Chroot => plan_chroot(),
        }
    }
}

/// The queued operations. They are not system state, so nothing a probe
/// sees fulfils them: they stay until removed or until their steps
/// succeeded ([`crate::ChangeSet::drop_done_one_offs`]).
#[derive(Debug)]
pub struct Operations;

impl Operations {
    pub(crate) fn want(changes: &mut ChangeSet, task: Task, snapshot: &Snapshot) {
        changes.want::<Self>(task.operation(), task, snapshot);
    }
}

impl Domain for Operations {
    type Item = Operation;
    type State = ();
    type Wish = Task;

    const ID: &'static str = "operations";
    const ONE_OFF: bool = true;
    const STAGE: Stage = Stage::REPOSITORIES;
    const CODES: &'static [SummaryCode] = &[
        SummaryCode::CleanPackageCache,
        SummaryCode::RefreshKeyring,
        SummaryCode::RemoveDatabaseLock,
        SummaryCode::RemoveOrphans,
        SummaryCode::UpgradeSystem,
    ];
    const GUARDS: Guarded = Guarded::By(&[Guard::Upgrade]);

    fn state(_snapshot: &Snapshot) -> Option<&()> {
        Some(&())
    }

    fn fits(item: &Operation, wish: &Task) -> bool {
        wish.operation() == *item
    }

    fn is_satisfied(_item: &Operation, _wish: &Task, (): &()) -> bool {
        false
    }

    /// The queue holds them sorted, which is their run order within a
    /// stage.
    fn plan(changes: &[(&Operation, &Task)]) -> Vec<Staged> {
        changes
            .iter()
            .map(|(operation, task)| {
                Staged::at(operation.stage(), PlannedAction::Root(task.action()))
            })
            .collect()
    }

    fn key(item: &Operation) -> Cow<'_, str> {
        Cow::Borrowed(item.into_str())
    }

    fn summary(item: &Operation, _wish: &Task) -> Summary {
        Summary::plain(item.code())
    }
}

/// A program the page starts detached, as the user.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, strum::VariantArray)]
pub enum Tool {
    ArchMirrors,
    BtrfsAssistant,
    EditRepositories,
    MergePacdiff,
}

impl Tool {
    pub const fn program(self) -> &'static str {
        match self {
            Self::ArchMirrors => "/usr/bin/reflector-simple",
            Self::BtrfsAssistant => "/usr/bin/btrfs-assistant",
            Self::EditRepositories => "/usr/bin/pace",
            Self::MergePacdiff => "/usr/lib/garuda/launch-terminal",
        }
    }

    /// pacdiff-merge is a terminal program, so it runs in Garuda's
    /// terminal launcher.
    pub const fn args(self) -> &'static [&'static str] {
        match self {
            Self::ArchMirrors | Self::BtrfsAssistant | Self::EditRepositories => &[],
            Self::MergePacdiff => &["/usr/lib/garuda/pacdiff-merge"],
        }
    }

    /// The file whose presence means the tool can run. Garuda's terminal
    /// launcher is always there, but pacdiff-merge stops without meld.
    pub const fn found_by(self) -> &'static str {
        match self {
            Self::MergePacdiff => "/usr/bin/meld",
            Self::ArchMirrors | Self::BtrfsAssistant | Self::EditRepositories => self.program(),
        }
    }

    /// The package that provides the tool, to offer its installation when
    /// it is missing.
    pub fn package(self) -> PackageName {
        let known = match self {
            Self::ArchMirrors => const { KnownPackage::new("reflector-simple") },
            Self::BtrfsAssistant => const { KnownPackage::new("btrfs-assistant") },
            Self::EditRepositories => const { KnownPackage::new("pace") },
            Self::MergePacdiff => const { KnownPackage::new("meld") },
        };

        known.name()
    }
}

pub(crate) fn upgrader_for(installed: &InstalledPackages) -> Upgrader {
    if installed.0.contains(&*GARUDA_UPDATE_PACKAGE) {
        Upgrader::GarudaUpdate
    } else {
        Upgrader::Pacman
    }
}

#[must_use = "a plan does nothing until it is run"]
pub fn plan_now(task: Task) -> Plan {
    Plan::root(task.action())
}

#[must_use = "a plan does nothing until it is run"]
pub(crate) fn plan_remote(action: RemoteAction) -> Plan {
    Plan::root(RootAction::GarudaUpdateRemote {
        action,
        questions: Questions::Asked,
    })
}

#[must_use = "a plan does nothing until it is run"]
pub(crate) fn plan_health_fix() -> Plan {
    Plan::root(RootAction::GarudaHealthFix)
}

/// The check runs as the user in the Console, so its findings show there.
#[must_use = "a plan does nothing until it is run"]
pub(crate) fn plan_health_check() -> Plan {
    Plan::user(UserAction::GarudaHealth)
}

/// paru runs in the Console's terminal without `--noconfirm`, so the user
/// reviews the PKGBUILD diffs and answers its questions there.
#[must_use = "a plan does nothing until it is run"]
pub(crate) fn plan_aur_upgrade() -> Plan {
    Plan::user(UserAction::UpgradeAur)
}

pub fn upgrade_queued(changes: &ChangeSet) -> bool {
    changes
        .wish::<Operations>(&Operation::UpgradeSystem)
        .is_some()
}

pub fn cleanup_queued(changes: &ChangeSet) -> bool {
    changes
        .queued_iter::<Operations>()
        .any(|(operation, _)| CLEANUP_OPERATIONS.contains(operation))
}

pub fn queue_upgrade(wish: Toggle, changes: &mut ChangeSet, snapshot: &Snapshot, program: Program) {
    queue(upgrade(snapshot, program), wish, changes, snapshot);
}

fn upgrade(snapshot: &Snapshot, program: Program) -> Task {
    Task::UpgradeSystem {
        upgrader: upgrader(snapshot, program),
    }
}

/// Queues `task`, or takes it back, for the window and the command line
/// alike.
pub fn queue(task: Task, wish: Toggle, changes: &mut ChangeSet, snapshot: &Snapshot) {
    if wish.is_on() {
        Operations::want(changes, task, snapshot);
    } else {
        changes.remove::<Operations>(&task.operation());
    }
}
