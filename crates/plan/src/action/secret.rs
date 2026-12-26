//! The password an action carries beside its encoded form.

use super::RootAction;
use crate::Password;

/// The place of the secret in an action that needs one, for `&self` and
/// `&mut self` alike.
macro_rules! secret_slot {
    ($action:expr) => {
        match $action {
            Self::SetPassword {
                user: _,
                password: slot,
            } => Some(slot),
            Self::RepairBoot {
                system,
                work: _,
                passphrase: slot,
            } => {
                if system.is_locked() {
                    Some(slot)
                } else {
                    None
                }
            }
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
            | Self::RemovePackages { packages: _ }
            | Self::DownloadPackages {
                packages: _,
                removed: _,
            }
            | Self::MakeRoom { packages: _ }
            | Self::RemoveMakeDependencies { packages: _ } => None,
        }
    };
}

impl RootAction {
    pub const fn needs_secret(&self) -> bool {
        self.secret_slot().is_some()
    }

    /// The secret the action carries, `None` when it needs none or when it
    /// was decoded from a request and its secret line is still to come.
    pub const fn secret(&self) -> Option<&Password> {
        match self.secret_slot() {
            Some(slot) => slot.as_ref(),
            None => None,
        }
    }

    pub fn attach_secret(&mut self, secret: Password) -> bool {
        let Some(slot) = self.secret_slot_mut() else {
            return false;
        };

        *slot = Some(secret);
        true
    }

    const fn secret_slot(&self) -> Option<&Option<Password>> {
        secret_slot!(self)
    }

    const fn secret_slot_mut(&mut self) -> Option<&mut Option<Password>> {
        secret_slot!(self)
    }
}
