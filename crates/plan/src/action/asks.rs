//! What a step wants from the one who watches it run.

use super::{RemoteAction, RootAction, UserAction};
use crate::PlannedAction;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Asks {
    /// Runs through by itself. An upgrade counts here too:
    /// [`crate::Plan::unattended`] has garuda-update answer pacman.
    Nothing,
    /// Wants input typed while it runs: paru's questions, an editor, a
    /// shell, or a repair script that asks "Are you sure?" itself.
    Typing,
    /// Shows the build files and waits for `y` and Enter before any build.
    Review,
}

impl PlannedAction {
    pub const fn asks(&self) -> Asks {
        match self {
            Self::Root(action) => action.asks(),
            Self::User(action) => action.asks(),
        }
    }
}

impl RootAction {
    #[expect(
        clippy::too_many_lines,
        reason = "one arm per action, a new action fails to compile until it says what it asks"
    )]
    pub const fn asks(&self) -> Asks {
        match self {
            Self::ChrootInstallation
            | Self::GarudaUpdateRemote {
                action:
                    RemoteAction::Fix
                    | RemoteAction::FullFix
                    | RemoteAction::ResetAudio
                    | RemoteAction::ResetSnapper
                    | RemoteAction::Reinstall,
                questions: _,
            } => Asks::Typing,
            Self::GarudaUpdateRemote {
                action: RemoteAction::Keyring,
                questions: _,
            }
            | Self::InstallPackages { packages: _ }
            | Self::InstallDependencies { packages: _ }
            | Self::InstallBuilt {
                run: _,
                packages: _,
                reason: _,
            }
            | Self::MarkDependencies { packages: _ }
            | Self::UpgradeSystem { upgrader: _ }
            | Self::CleanPackageCache
            | Self::RemoveOrphans
            | Self::RefreshKeyring
            | Self::RemoveDatabaseLock
            | Self::GarudaHealthFix
            | Self::InstallMirrorlist { mirrorlist: _ }
            | Self::EnableUnits { units: _ }
            | Self::DisableUnits { units: _ }
            | Self::ControlUnits {
                operation: _,
                units: _,
            }
            | Self::MaskUnits { units: _ }
            | Self::UnmaskUnits { units: _ }
            | Self::AddToGroup { user: _, group: _ }
            | Self::RemoveFromGroup { user: _, group: _ }
            | Self::SetShell { user: _, shell: _ }
            | Self::SetDns { provider: _ }
            | Self::SetHblock { enabled: _ }
            | Self::SetWifiBackend { backend: _ }
            | Self::SetGarudaUpdateFlag {
                flag: _,
                enabled: _,
            }
            | Self::SetLocaleEnabled {
                locale: _,
                enabled: _,
            }
            | Self::GenerateLocales
            | Self::SetSystemLocale { locale: _ }
            | Self::InstallDkmsModule { build: _ }
            | Self::CreateUser { user: _ }
            | Self::SetPassword {
                user: _,
                password: _,
            }
            | Self::DeleteUser {
                user: _,
                removal: _,
            }
            | Self::SetUserLocked { user: _, locked: _ }
            | Self::SetFullName {
                user: _,
                full_name: _,
            }
            | Self::SetHomeFolder { user: _, change: _ }
            | Self::CreateGroup { group: _ }
            | Self::DeleteGroup { group: _, mark: _ }
            | Self::WriteConfigFile { write: _ }
            | Self::ResolveMerge { merge: _ }
            | Self::SnapshotBeforeMerges
            | Self::LoadModule {
                module: _,
                driver: _,
            }
            | Self::UnloadModule { module: _ }
            | Self::SetModuleBlacklisted {
                module: _,
                blacklisted: _,
            }
            | Self::SetGrubSettings { settings: _ }
            | Self::SetLoaderSettings { settings: _ }
            | Self::GenerateGrubConfig
            | Self::SetPlymouthTheme { theme: _ }
            | Self::SetKernelCmdline { parameters: _ }
            | Self::SelectPlymouthTheme { theme: _ }
            | Self::RebuildUkis { initramfs: _ }
            | Self::RepairBoot {
                system: _,
                work: _,
                passphrase: _,
            }
            | Self::RemovePackages { packages: _ }
            | Self::DownloadPackages {
                packages: _,
                removed: _,
            }
            | Self::MakeRoom { packages: _ }
            | Self::RemoveMakeDependencies { packages: _ } => Asks::Nothing,
        }
    }
}

impl UserAction {
    pub const fn asks(&self) -> Asks {
        match self {
            Self::ReviewAur { bases: _ } => Asks::Review,
            Self::UpgradeAur
            | Self::InstallAur { packages: _ }
            | Self::EditFile { editor: _, copy: _ } => Asks::Typing,
            Self::BuildAur { base: _, run: _ }
            | Self::EnableUserUnits { units: _ }
            | Self::DisableUserUnits { units: _ }
            | Self::ControlUserUnits {
                operation: _,
                units: _,
            }
            | Self::MaskUserUnits { units: _ }
            | Self::UnmaskUserUnits { units: _ }
            | Self::UnitLogs { unit: _, scope: _ }
            | Self::GarudaHealth
            | Self::EditUserConfig { edit: _, on: _ }
            | Self::ReloadConfig { target: _ }
            | Self::WriteHomeFile { write: _ }
            | Self::Ping {
                host: _,
                count: _,
                timeout: _,
            }
            | Self::Traceroute {
                host: _,
                max_hops: _,
            } => Asks::Nothing,
        }
    }
}
