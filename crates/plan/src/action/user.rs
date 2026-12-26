#[cfg(test)]
mod tests;

use serde::{Deserialize, Serialize};

use super::{
    TargetList, UnitOperation, UnitScope, enable_now, garuda_health, network, on_each_unit,
    on_units, run,
};
use crate::procedure::{Command, Invocation, Program, UserBuiltin};
use crate::{
    BuildRun, ConfigReload, EditCopy, Editor, HomeWrite, HopLimit, HostName, PackageName,
    PingCount, PingTimeout, Toggle, UnitName, UserConfigEdit,
};

/// Enough history to see why a unit failed without flooding the Console.
const JOURNAL_LINES: &str = "500";

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "kebab-case")]
pub enum UserAction {
    /// paru must never run as root. It asks for root itself through pkexec.
    /// Without `--noconfirm`: the user reads the PKGBUILD diffs and answers
    /// paru in the Console, which is the point of running it there.
    UpgradeAur,
    /// Builds and installs AUR packages. As the upgrade: as the user,
    /// without `--noconfirm`, so paru shows each build script in the
    /// Console before it builds.
    InstallAur {
        packages: TargetList<PackageName>,
    },
    /// Builds one pkgbase as the user. The helper installs before and after it.
    BuildAur {
        base: PackageName,
        run: BuildRun,
    },
    /// Fetches the build files of every base, shows what changed since the
    /// last review and asks once. Nothing is built or installed by it.
    ReviewAur {
        bases: TargetList<PackageName>,
    },
    EnableUserUnits {
        units: TargetList<UnitName>,
    },
    DisableUserUnits {
        units: TargetList<UnitName>,
    },
    ControlUserUnits {
        operation: UnitOperation,
        units: TargetList<UnitName>,
    },
    MaskUserUnits {
        units: TargetList<UnitName>,
    },
    UnmaskUserUnits {
        units: TargetList<UnitName>,
    },
    /// The journal of one unit. Runs as the user for system units too:
    /// reading the system journal needs `wheel`, `adm` or
    /// `systemd-journal`, never root.
    UnitLogs {
        unit: UnitName,
        scope: UnitScope,
    },
    /// The read-only health check. Its fixes need root
    /// ([`crate::RootAction::GarudaHealthFix`]).
    GarudaHealth,
    /// The app writes it itself, no program runs.
    EditUserConfig {
        edit: UserConfigEdit,
        #[serde(with = "crate::toggle::as_bool")]
        on: Toggle,
    },
    ReloadConfig {
        target: ConfigReload,
    },
    /// A terminal editor on the user's private copy of a config file, in
    /// the Console. The editor never runs as root and never opens the
    /// file itself: [`crate::RootAction::WriteConfigFile`] carries the
    /// result back.
    EditFile {
        editor: Editor,
        copy: EditCopy,
    },
    WriteHomeFile {
        write: HomeWrite,
    },
    /// A connection test in the Console. ping needs no root: the kernel
    /// lets every user send echo requests.
    Ping {
        host: HostName,
        count: PingCount,
        timeout: PingTimeout,
    },
    Traceroute {
        host: HostName,
        max_hops: HopLimit,
    },
}

impl UserAction {
    /// See [`crate::Plan::changes_system`]. A read, an editor on a copy
    /// and a file of the user's own do not.
    pub const fn changes_system(&self) -> bool {
        match self {
            Self::UpgradeAur
            | Self::InstallAur { packages: _ }
            | Self::BuildAur { base: _, run: _ }
            | Self::EnableUserUnits { units: _ }
            | Self::DisableUserUnits { units: _ }
            | Self::ControlUserUnits {
                operation: _,
                units: _,
            }
            | Self::MaskUserUnits { units: _ }
            | Self::UnmaskUserUnits { units: _ } => true,
            Self::ReviewAur { bases: _ }
            | Self::UnitLogs { unit: _, scope: _ }
            | Self::GarudaHealth
            | Self::EditUserConfig { edit: _, on: _ }
            | Self::ReloadConfig { target: _ }
            | Self::EditFile { editor: _, copy: _ }
            | Self::WriteHomeFile { write: _ }
            | Self::Ping {
                host: _,
                count: _,
                timeout: _,
            }
            | Self::Traceroute {
                host: _,
                max_hops: _,
            } => false,
        }
    }

    pub fn procedure(&self) -> Vec<Invocation<UserBuiltin>> {
        match self {
            Self::UpgradeAur => vec![run(
                Command::new(Program::Paru).args(["--sudo", "pkexec", "-Sua"])
            )],
            Self::InstallAur { packages } => vec![run(Command::new(Program::Paru)
                .args(["--sudo", "pkexec", "-S", "--aur", "--"])
                .args(packages.iter().map(PackageName::as_str)))],
            Self::BuildAur { base, run } => vec![Invocation::Builtin(UserBuiltin::BuildAur {
                base: base.clone(),
                run: run.clone(),
            })],
            Self::ReviewAur { bases } => vec![Invocation::Builtin(UserBuiltin::ReviewAur {
                bases: bases.clone(),
            })],
            Self::EnableUserUnits { units } => enable_now(["--user"], units),
            Self::DisableUserUnits { units } => on_each_unit(["--user", "disable", "--now"], units),
            Self::ControlUserUnits { operation, units } => operation.on(&["--user"], units),
            Self::MaskUserUnits { units } => on_units(["--user", "mask"], units),
            Self::UnmaskUserUnits { units } => on_units(["--user", "unmask"], units),
            // `-u` takes the unit as its argument, so no `--` is needed,
            // and unit names never start with `-` anyway.
            Self::UnitLogs { unit, scope } => vec![run(journal(*scope)
                .args(["--no-pager", "-n", JOURNAL_LINES, "-u"])
                .arg(unit.as_str()))],
            Self::GarudaHealth => vec![garuda_health([])],
            Self::ReloadConfig { target } => vec![run(target.command())],
            Self::EditFile { editor, copy } => vec![run(editor.command(copy))],
            Self::WriteHomeFile { write } => vec![write.invocation()],
            Self::Ping {
                host,
                count,
                timeout,
            } => network::ping(host, *count, *timeout),
            Self::Traceroute { host, max_hops } => network::traceroute(host, *max_hops),
            Self::EditUserConfig { edit, on } => {
                vec![Invocation::Builtin(UserBuiltin::EditUserConfig {
                    edit: edit.clone(),
                    on: *on,
                })]
            }
        }
    }
}

fn journal(scope: UnitScope) -> Command {
    let command = Command::new(Program::Journalctl);

    match scope {
        UnitScope::System => command,
        UnitScope::User => command.arg("--user"),
    }
}
