//! Which packages an action names for removal, for the check of a request
//! against the protected list.

use super::{RootAction, TargetList};
use crate::PackageName;

impl RootAction {
    /// Every package this removes itself or prepares the removal of.
    /// [`RootAction::RemoveOrphans`] names none, its query does.
    #[expect(
        clippy::too_many_lines,
        reason = "one arm per action, a new action fails to compile until it says what it removes"
    )]
    pub(crate) const fn removed_packages(&self) -> Option<&TargetList<PackageName>> {
        match self {
            Self::RemovePackages { packages }
            | Self::DownloadPackages {
                packages: _,
                removed: packages,
            }
            | Self::MakeRoom { packages }
            | Self::RemoveMakeDependencies { packages } => Some(packages),
            Self::InstallPackages { packages: _ }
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
            | Self::GarudaUpdateRemote {
                action: _,
                questions: _,
            }
            | Self::GarudaHealthFix
            | Self::ChrootInstallation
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
            } => None,
        }
    }
}
