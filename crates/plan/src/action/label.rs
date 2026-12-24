//! A short English name per action, for the command line's plan and run.
//! The command lines hold placeholders such as `<caller>` that only the
//! helper fills in, so they make poor names.

#[cfg(test)]
mod tests;

use super::{RemoteAction, RootAction, UnitOperation, UserAction};
use crate::Toggle;

impl RootAction {
    #[expect(
        clippy::too_many_lines,
        reason = "one arm per action, a new action fails to compile until it names its label"
    )]
    pub const fn label(&self) -> &'static str {
        match self {
            Self::InstallPackages { packages: _ } => "Install packages",
            Self::RemovePackages { packages: _ } => "Remove packages",
            Self::DownloadPackages {
                packages: _,
                removed: _,
            } => "Download packages",
            Self::MakeRoom { packages: _ } => "Remove the packages a build replaces",
            Self::InstallDependencies { packages: _ } => "Install build dependencies",
            Self::InstallBuilt {
                run: _,
                packages: _,
                reason: _,
            } => "Install the built packages",
            Self::MarkDependencies { packages: _ } => "Mark packages as dependencies",
            Self::UpgradeSystem { upgrader: _ } => "Update the system",
            Self::CleanPackageCache => "Clean the package cache",
            Self::RemoveOrphans => "Remove orphaned packages",
            Self::RemoveMakeDependencies { packages: _ } => "Remove build dependencies",
            Self::RefreshKeyring => "Refresh the keyring",
            Self::RemoveDatabaseLock => "Remove the database lock",
            Self::GarudaUpdateRemote {
                action,
                questions: _,
            } => match action {
                RemoteAction::Fix => "Reset the package manager's setup",
                RemoteAction::Keyring => "Reset the keyring",
                RemoteAction::FullFix => "Reset the package manager fully",
                RemoteAction::ResetAudio => "Reset the audio",
                RemoteAction::ResetSnapper => "Reset Snapper",
                RemoteAction::Reinstall => "Reinstall every package",
            },
            Self::GarudaHealthFix => "Fix health issues",
            Self::ChrootInstallation => "Open a shell in the installed system",
            Self::InstallMirrorlist { mirrorlist: _ } => "Install the mirror list",
            Self::EnableUnits { units: _ } => "Enable services",
            Self::DisableUnits { units: _ } => "Disable services",
            Self::ControlUnits {
                operation,
                units: _,
            } => match operation {
                UnitOperation::Start => "Start services",
                UnitOperation::Stop => "Stop services",
                UnitOperation::Restart => "Restart services",
                UnitOperation::Reload => "Reload services",
            },
            Self::MaskUnits { units: _ } => "Mask services",
            Self::UnmaskUnits { units: _ } => "Unmask services",
            Self::AddToGroup { user: _, group: _ } => "Add a user to a group",
            Self::RemoveFromGroup { user: _, group: _ } => "Remove a user from a group",
            Self::SetShell { user: _, shell: _ } => "Change a login shell",
            Self::SetDns { provider: _ } => "Set the DNS servers",
            Self::SetHblock { enabled } => on_off(*enabled, "Turn on hblock", "Turn off hblock"),
            Self::SetWifiBackend { backend: _ } => "Switch the Wi-Fi backend",
            Self::SetGarudaUpdateFlag { flag: _, enabled } => on_off(
                *enabled,
                "Turn on a garuda-update setting",
                "Turn off a garuda-update setting",
            ),
            Self::SetLocaleEnabled { locale: _, enabled } => {
                on_off(*enabled, "Enable a locale", "Disable a locale")
            }
            Self::GenerateLocales => "Generate the locales",
            Self::SetSystemLocale { locale: _ } => "Set the system locale",
            Self::InstallDkmsModule { build: _ } => "Build a DKMS module",
            Self::CreateUser { user: _ } => "Create a user",
            Self::SetPassword {
                user: _,
                password: _,
            } => "Set a password",
            Self::DeleteUser {
                user: _,
                removal: _,
            } => "Delete a user",
            Self::SetUserLocked { user: _, locked } => {
                on_off(*locked, "Lock a user", "Unlock a user")
            }
            Self::SetFullName {
                user: _,
                full_name: _,
            } => "Change a full name",
            Self::SetHomeFolder { user: _, change: _ } => "Change a home folder",
            Self::CreateGroup { group: _ } => "Create a group",
            Self::DeleteGroup { group: _, mark: _ } => "Delete a group",
            Self::WriteConfigFile { write: _ } => "Write a configuration file",
            Self::ResolveMerge { merge: _ } => "Merge a configuration file",
            Self::SnapshotBeforeMerges => "Take a snapshot",
            Self::LoadModule {
                module: _,
                driver: _,
            } => "Load a kernel module",
            Self::UnloadModule { module: _ } => "Unload a kernel module",
            Self::SetModuleBlacklisted {
                module: _,
                blacklisted,
            } => on_off(
                *blacklisted,
                "Blacklist a kernel module",
                "Allow a kernel module",
            ),
            Self::SetGrubSettings { settings: _ } => "Change the GRUB settings",
            Self::SetLoaderSettings { settings: _ } => "Change the boot loader settings",
            Self::GenerateGrubConfig => "Generate the GRUB menu",
            Self::SetPlymouthTheme { theme: _ } => "Set the boot splash theme",
            Self::SetKernelCmdline { parameters: _ } => "Set the kernel parameters",
            Self::SelectPlymouthTheme { theme: _ } => "Select the boot splash theme",
            Self::RebuildUkis { initramfs: _ } => "Rebuild the boot images",
            Self::RepairBoot {
                system: _,
                work: _,
                passphrase: _,
            } => "Repair the boot loader",
        }
    }
}

impl UserAction {
    pub const fn label(&self) -> &'static str {
        match self {
            Self::UpgradeAur => "Update AUR packages",
            Self::InstallAur { packages: _ } => "Install AUR packages",
            Self::BuildAur { base: _, run: _ } => "Build an AUR package",
            Self::ReviewAur { bases: _ } => "Review the AUR build files",
            Self::EnableUserUnits { units: _ } => "Enable user services",
            Self::DisableUserUnits { units: _ } => "Disable user services",
            Self::ControlUserUnits {
                operation,
                units: _,
            } => match operation {
                UnitOperation::Start => "Start user services",
                UnitOperation::Stop => "Stop user services",
                UnitOperation::Restart => "Restart user services",
                UnitOperation::Reload => "Reload user services",
            },
            Self::MaskUserUnits { units: _ } => "Mask user services",
            Self::UnmaskUserUnits { units: _ } => "Unmask user services",
            Self::UnitLogs { unit: _, scope: _ } => "Show a service's log",
            Self::GarudaHealth => "Check the system's health",
            Self::EditUserConfig { edit: _, on } => {
                on_off(*on, "Turn on a user setting", "Turn off a user setting")
            }
            Self::ReloadConfig { target: _ } => "Reload a configuration",
            Self::EditFile { editor: _, copy: _ } => "Edit a configuration file",
            Self::WriteHomeFile { write: _ } => "Write a file in your home",
            Self::Ping {
                host: _,
                count: _,
                timeout: _,
            } => "Ping a host",
            Self::Traceroute {
                host: _,
                max_hops: _,
            } => "Trace the route to a host",
        }
    }
}

const fn on_off(toggle: Toggle, on: &'static str, off: &'static str) -> &'static str {
    if toggle.is_on() { on } else { off }
}
