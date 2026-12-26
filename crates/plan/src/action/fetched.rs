//! Which packages an action downloads by name, for the offer after a mirror
//! that no longer has one of them.

use super::{RootAction, TargetList};
use crate::PackageName;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fetched<'action> {
    /// Also an upgrade: it syncs the databases itself.
    Nothing,
    /// The step installs them itself.
    Installed(&'action TargetList<PackageName>),
    /// A later step of the plan is what needs them.
    ForLater,
}

impl RootAction {
    #[expect(
        clippy::too_many_lines,
        reason = "one arm per action, a new action fails to compile until it says what it fetches"
    )]
    pub const fn fetched(&self) -> Fetched<'_> {
        match self {
            Self::InstallPackages { packages } => Fetched::Installed(packages),
            Self::DownloadPackages {
                packages: _,
                removed: _,
            }
            | Self::InstallDependencies { packages: _ } => Fetched::ForLater,
            Self::InstallBuilt {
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
            }
            | Self::RemovePackages { packages: _ }
            | Self::MakeRoom { packages: _ }
            | Self::RemoveMakeDependencies { packages: _ } => Fetched::Nothing,
        }
    }
}
