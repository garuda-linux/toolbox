//! Which part of the system an action changes, for the icon the command
//! line shows beside its label.

use super::{RootAction, UserAction};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Area {
    Packages,
    Services,
    Users,
    Boot,
    Network,
    ConfigFiles,
    UpdateRepair,
    Diagnostics,
}

impl RootAction {
    #[expect(
        clippy::too_many_lines,
        reason = "one arm per action, a new action fails to compile until it names its area"
    )]
    pub const fn area(&self) -> Area {
        match self {
            Self::InstallPackages { packages: _ }
            | Self::RemovePackages { packages: _ }
            | Self::DownloadPackages {
                packages: _,
                removed: _,
            }
            | Self::MakeRoom { packages: _ }
            | Self::InstallDependencies { packages: _ }
            | Self::InstallBuilt {
                run: _,
                packages: _,
                reason: _,
            }
            | Self::MarkDependencies { packages: _ }
            | Self::CleanPackageCache
            | Self::RemoveOrphans
            | Self::RemoveMakeDependencies { packages: _ }
            | Self::InstallMirrorlist { mirrorlist: _ } => Area::Packages,
            Self::UpgradeSystem { upgrader: _ }
            | Self::RefreshKeyring
            | Self::RemoveDatabaseLock
            | Self::GarudaUpdateRemote {
                action: _,
                questions: _,
            }
            | Self::GarudaHealthFix
            | Self::SetGarudaUpdateFlag {
                flag: _,
                enabled: _,
            } => Area::UpdateRepair,
            Self::EnableUnits { units: _ }
            | Self::DisableUnits { units: _ }
            | Self::ControlUnits {
                operation: _,
                units: _,
            }
            | Self::MaskUnits { units: _ }
            | Self::UnmaskUnits { units: _ } => Area::Services,
            Self::AddToGroup { user: _, group: _ }
            | Self::RemoveFromGroup { user: _, group: _ }
            | Self::SetShell { user: _, shell: _ }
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
            | Self::DeleteGroup { group: _, mark: _ } => Area::Users,
            Self::SetDns { provider: _ }
            | Self::SetHblock { enabled: _ }
            | Self::SetWifiBackend { backend: _ }
            | Self::LoadModule {
                module: _,
                driver: _,
            }
            | Self::UnloadModule { module: _ }
            | Self::SetModuleBlacklisted {
                module: _,
                blacklisted: _,
            } => Area::Network,
            Self::SetLocaleEnabled {
                locale: _,
                enabled: _,
            }
            | Self::GenerateLocales
            | Self::SetSystemLocale { locale: _ }
            | Self::WriteConfigFile { write: _ }
            | Self::ResolveMerge { merge: _ }
            | Self::SnapshotBeforeMerges => Area::ConfigFiles,
            Self::ChrootInstallation
            | Self::InstallDkmsModule { build: _ }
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
            } => Area::Boot,
        }
    }
}

impl UserAction {
    pub const fn area(&self) -> Area {
        match self {
            Self::UpgradeAur => Area::UpdateRepair,
            Self::InstallAur { packages: _ }
            | Self::BuildAur { base: _, run: _ }
            | Self::ReviewAur { bases: _ } => Area::Packages,
            Self::EnableUserUnits { units: _ }
            | Self::DisableUserUnits { units: _ }
            | Self::ControlUserUnits {
                operation: _,
                units: _,
            }
            | Self::MaskUserUnits { units: _ }
            | Self::UnmaskUserUnits { units: _ }
            | Self::UnitLogs { unit: _, scope: _ } => Area::Services,
            Self::EditUserConfig { edit: _, on: _ }
            | Self::ReloadConfig { target: _ }
            | Self::EditFile { editor: _, copy: _ }
            | Self::WriteHomeFile { write: _ } => Area::ConfigFiles,
            Self::GarudaHealth
            | Self::Ping {
                host: _,
                count: _,
                timeout: _,
            }
            | Self::Traceroute {
                host: _,
                max_hops: _,
            } => Area::Diagnostics,
        }
    }
}
