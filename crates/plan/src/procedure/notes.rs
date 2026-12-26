use super::RootBuiltin;

/// The note of [`RootBuiltin::SetSystemLocale`]. A test holds it to the path of
/// `LOCALE_GEN`, as a const cannot join the two.
pub(super) const SET_LOCALE_WHY: &str = "only when /etc/locale.gen has it enabled";

/// What a part shows of the steps inside it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shown {
    /// Their commands, as the Console lists them.
    Commands,
    /// Their commands with their notes, as `queue show` prints them.
    WithNotes,
}

/// [`super::Builtin::why`] of the helper's builtins.
pub(super) fn root_why(builtin: &RootBuiltin) -> Option<&'static str> {
    match builtin {
        RootBuiltin::RemoveDatabaseLock => Some("only while pacman is not running"),
        RootBuiltin::RemovePartialDownloads => Some("only while no package program uses them"),
        RootBuiltin::PrepareRepairMount => Some("for root alone, nothing may be mounted there"),
        RootBuiltin::SetSystemLocale(_) => Some(SET_LOCALE_WHY),
        RootBuiltin::WriteConfigFile(_) => Some(crate::config_file::UNCHANGED_WHY),
        RootBuiltin::RepairBootLoader { system, work } => crate::action::loader_why(system, work),
        RootBuiltin::MoveHome(_, _) => Some("runs to its end, also after a stop"),
        RootBuiltin::ResolveMerge(_) => Some(crate::MergeResolve::why()),
        RootBuiltin::SnapshotBeforeMerges => Some("so the merges can be rolled back with snapper"),
        RootBuiltin::InstallMirrorlist(_)
        | RootBuiltin::RequireListedShell(_)
        | RootBuiltin::WriteDnsConfig(_)
        | RootBuiltin::WriteWifiBackend(_)
        | RootBuiltin::SetGarudaUpdateFlag { flag: _, on: _ }
        | RootBuiltin::EditLocaleGen { entry: _, on: _ }
        | RootBuiltin::RequireOrdinaryUser(_)
        | RootBuiltin::CheckHomeMove(_, _)
        | RootBuiltin::RequireFreeHome(_, _)
        | RootBuiltin::RequireSafeHome(_)
        | RootBuiltin::CheckRemoval(_)
        | RootBuiltin::InstallBuilt {
            run: _,
            packages: _,
            reason: _,
        }
        | RootBuiltin::EditModprobeBlacklist { module: _, on: _ }
        | RootBuiltin::EditGrubDefaults(_)
        | RootBuiltin::EditLoaderConf(_)
        | RootBuiltin::WriteKernelCmdline(_)
        | RootBuiltin::RequireInstalledSystem(_)
        | RootBuiltin::RecheckRepairDevices { system: _, work: _ }
        | RootBuiltin::RebuildInitramfs { root: _ }
        | RootBuiltin::RebuildUkis { root: _ } => None,
    }
}
