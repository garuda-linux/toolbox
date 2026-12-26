//! Program checks take an `exists` function, so tests never depend on what
//! is installed.

#[cfg(test)]
mod tests;

use std::path::Path;

use strum::VariantArray as _;
use toolbox_plan::{PackageName, Plan, RemoteAction, RootAction, TargetList, Upgrader, procedure};
use toolbox_state::parts::InstalledPackages;

use super::{
    GARUDA_HEALTH_PACKAGE, GARUDA_UPDATE_PACKAGE, Operation, Operations, Program, Tool,
    plan_health_check, plan_health_fix, plan_remote, upgrader_for,
};
use crate::{ChangeSet, Snapshot};

pub const GARUDA_UPDATE_PROGRAM: &str = procedure::Program::GarudaUpdate.path();
const GARUDA_HEALTH: &str = procedure::Program::GarudaHealth.path();
/// Where Garuda installs `rate-mirrors`, which ranks the Chaotic-AUR
/// mirrors.
pub const RATE_MIRRORS_PROGRAM: &str = "/usr/bin/rate-mirrors";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OperationRow {
    pub operation: Operation,
    pub queued: bool,
}

/// One tool the page opens, or installs first.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ToolRow {
    pub tool: PageTool,
    pub installed: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RepairRow {
    pub repair: Repair,
    pub available: bool,
    /// The package that brings its program, named while it is missing.
    pub needs: PackageName,
}

/// A task of the Repairs tab, which runs at once in the Console.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Repair {
    HealthCheck,
    HealthFix,
    Remote(RemoteAction),
}

/// A row of the tools card: a program the page starts, or the ranking of
/// the Chaotic-AUR mirrors, which the app runs itself.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PageTool {
    Program(Tool),
    ChaoticMirrors,
}

impl Repair {
    /// In the order the page lists them.
    pub fn all() -> impl Iterator<Item = Self> {
        let remote = RemoteAction::VARIANTS.iter().copied().map(Self::Remote);
        [Self::HealthCheck, Self::HealthFix]
            .into_iter()
            .chain(remote)
    }

    /// The page's id. A remote action's (`remote-full-fix`) differs from
    /// its garuda-update argument (`fullfix`).
    pub const fn key(self) -> &'static str {
        match self {
            Self::HealthCheck => "health-check",
            Self::HealthFix => "health-fix",
            Self::Remote(RemoteAction::Fix) => "remote-fix",
            Self::Remote(RemoteAction::Keyring) => "remote-keyring",
            Self::Remote(RemoteAction::FullFix) => "remote-full-fix",
            Self::Remote(RemoteAction::ResetAudio) => "remote-reset-audio",
            Self::Remote(RemoteAction::ResetSnapper) => "remote-reset-snapper",
            Self::Remote(RemoteAction::Reinstall) => "remote-reinstall",
        }
    }

    pub(super) const fn program(self) -> &'static str {
        match self {
            Self::HealthCheck | Self::HealthFix => GARUDA_HEALTH,
            Self::Remote(_) => GARUDA_UPDATE_PROGRAM,
        }
    }

    /// The id of its name on the Repairs tab.
    pub const fn text_id(self) -> &'static str {
        match self {
            Self::HealthCheck => "maintenance-repair-health-check",
            Self::HealthFix => "maintenance-repair-health-fix",
            Self::Remote(RemoteAction::Fix) => "maintenance-repair-remote-fix",
            Self::Remote(RemoteAction::Keyring) => "maintenance-repair-remote-keyring",
            Self::Remote(RemoteAction::FullFix) => "maintenance-repair-remote-full-fix",
            Self::Remote(RemoteAction::ResetAudio) => "maintenance-repair-remote-reset-audio",
            Self::Remote(RemoteAction::ResetSnapper) => "maintenance-repair-remote-reset-snapper",
            Self::Remote(RemoteAction::Reinstall) => "maintenance-repair-remote-reinstall",
        }
    }

    pub const fn detail_id(self) -> &'static str {
        match self {
            Self::HealthCheck => "maintenance-repair-health-check-detail",
            Self::HealthFix => "maintenance-repair-health-fix-detail",
            Self::Remote(RemoteAction::Fix) => "maintenance-repair-remote-fix-detail",
            Self::Remote(RemoteAction::Keyring) => "maintenance-repair-remote-keyring-detail",
            Self::Remote(RemoteAction::FullFix) => "maintenance-repair-remote-full-fix-detail",
            Self::Remote(RemoteAction::ResetAudio) => {
                "maintenance-repair-remote-reset-audio-detail"
            }
            Self::Remote(RemoteAction::ResetSnapper) => {
                "maintenance-repair-remote-reset-snapper-detail"
            }
            Self::Remote(RemoteAction::Reinstall) => "maintenance-repair-remote-reinstall-detail",
        }
    }

    /// The name on the question's button and in its title, which take
    /// Title Case where the row's name takes sentence case.
    pub const fn answer_id(self) -> Option<&'static str> {
        match self {
            Self::HealthCheck | Self::HealthFix | Self::Remote(RemoteAction::Keyring) => None,
            Self::Remote(RemoteAction::Fix) => Some("maintenance-repair-remote-fix-answer"),
            Self::Remote(RemoteAction::FullFix) => {
                Some("maintenance-repair-remote-full-fix-answer")
            }
            Self::Remote(RemoteAction::ResetAudio) => {
                Some("maintenance-repair-remote-reset-audio-answer")
            }
            Self::Remote(RemoteAction::ResetSnapper) => {
                Some("maintenance-repair-remote-reset-snapper-answer")
            }
            Self::Remote(RemoteAction::Reinstall) => {
                Some("maintenance-repair-remote-reinstall-answer")
            }
        }
    }

    /// `None` for a task that does not [ask first](Self::asks_first).
    pub const fn question_id(self) -> Option<&'static str> {
        match self {
            Self::HealthCheck | Self::HealthFix | Self::Remote(RemoteAction::Keyring) => None,
            Self::Remote(RemoteAction::Fix) => Some("maintenance-repair-remote-fix-question"),
            Self::Remote(RemoteAction::FullFix) => {
                Some("maintenance-repair-remote-full-fix-question")
            }
            Self::Remote(RemoteAction::ResetAudio) => {
                Some("maintenance-repair-remote-reset-audio-question")
            }
            Self::Remote(RemoteAction::ResetSnapper) => {
                Some("maintenance-repair-remote-reset-snapper-question")
            }
            Self::Remote(RemoteAction::Reinstall) => {
                Some("maintenance-repair-remote-reinstall-question")
            }
        }
    }

    /// It reinstalls packages or throws away what the user had
    /// (snapshots, `pacman.conf`, the audio setup), which no later click
    /// brings back.
    pub const fn asks_first(self) -> bool {
        self.question_id().is_some()
    }

    #[must_use = "a plan does nothing until it is run"]
    pub fn plan(self) -> Plan {
        match self {
            Self::HealthCheck => plan_health_check(),
            Self::HealthFix => plan_health_fix(),
            Self::Remote(action) => plan_remote(action),
        }
    }
}

impl PageTool {
    /// The id of its name on the Common tab.
    pub const fn text_id(self) -> &'static str {
        match self {
            Self::Program(Tool::ArchMirrors) => "maintenance-tool-arch-mirrors",
            Self::Program(Tool::BtrfsAssistant) => "maintenance-tool-btrfs-assistant",
            Self::Program(Tool::EditRepositories) => "maintenance-tool-edit-repositories",
            Self::Program(Tool::MergePacdiff) => "maintenance-tool-merge-pacdiff",
            Self::ChaoticMirrors => "maintenance-tool-chaotic-mirrors",
        }
    }
}

/// The upgrader the system has: garuda-update when installed. Without the
/// installed packages, `program` says whether its program was there.
pub fn upgrader(snapshot: &Snapshot, program: Program) -> Upgrader {
    snapshot
        .part::<InstalledPackages>()
        .map_or_else(|| program.upgrader(), upgrader_for)
}

/// Every operation in the order the page lists them, the update first.
pub(super) fn ordered_operations() -> Vec<Operation> {
    let mut operations = Operation::VARIANTS.to_vec();
    operations.sort_by_key(|operation| match operation {
        Operation::UpgradeSystem => 0_u8,
        Operation::RemoveOrphans => 1,
        Operation::CleanPackageCache => 2,
        Operation::RefreshKeyring => 3,
        Operation::RemoveDatabaseLock => 4,
    });

    operations
}

pub fn operations(changes: &ChangeSet) -> Vec<OperationRow> {
    ordered_operations()
        .into_iter()
        .map(|operation| OperationRow {
            operation,
            queued: changes.wish::<Operations>(&operation).is_some(),
        })
        .collect()
}

pub fn tools<F>(exists: F) -> Vec<ToolRow>
where
    F: Fn(&Path) -> bool,
{
    Tool::VARIANTS
        .iter()
        .flat_map(|tool| {
            let row = ToolRow {
                tool: PageTool::Program(*tool),
                installed: exists(Path::new(tool.found_by())),
            };

            let ranking = matches!(tool, Tool::ArchMirrors).then(|| ToolRow {
                tool: PageTool::ChaoticMirrors,
                installed: exists(Path::new(RATE_MIRRORS_PROGRAM)),
            });

            core::iter::once(row).chain(ranking)
        })
        .collect()
}

pub fn repairs<F>(exists: F) -> Vec<RepairRow>
where
    F: Fn(&Path) -> bool,
{
    Repair::all()
        .map(|repair| RepairRow {
            repair,
            available: exists(Path::new(repair.program())),
            needs: match repair {
                Repair::HealthCheck | Repair::HealthFix => GARUDA_HEALTH_PACKAGE.clone(),
                Repair::Remote(_) => GARUDA_UPDATE_PACKAGE.clone(),
            },
        })
        .collect()
}

/// The packages the repairs of `rows` miss, each once, in the order the
/// rows name them.
pub fn missing(rows: &[RepairRow]) -> Vec<&PackageName> {
    let mut missing: Vec<&PackageName> = Vec::new();
    for row in rows.iter().filter(|row| !row.available) {
        if !missing.contains(&&row.needs) {
            missing.push(&row.needs);
        }
    }

    missing
}

/// One install of every package the repairs of `rows` miss, `None` while
/// none is missing.
pub fn rescue_install(rows: &[RepairRow]) -> Option<Plan> {
    let packages = TargetList::new(missing(rows).into_iter().cloned()).ok()?;
    Some(Plan::root(RootAction::InstallPackages { packages }))
}

pub fn install(package: &PackageName) -> Plan {
    Plan::root(crate::domains::install(package))
}

pub fn installed(rows: &[ToolRow], tool: PageTool) -> bool {
    rows.iter().any(|row| row.tool == tool && row.installed)
}
