//! The steps each root action runs, in the order the helper runs them.

use super::packages::{
    download, install, install_built, install_dependencies, make_room, mark_dependencies,
    refresh_keyring, remote, remove, remove_make_dependencies, remove_orphans, upgrade,
};
use super::{
    RootAction, accounts, boot, enable_now, garuda_health, network, on_each_unit, on_units, repair,
    run, settings,
};
use crate::procedure::{Command, Invocation, Program, RootBuiltin};

impl RootAction {
    #[expect(
        clippy::too_many_lines,
        reason = "one arm per action, a new action fails to compile until it names its steps"
    )]
    pub fn procedure(&self) -> Vec<Invocation> {
        match self {
            Self::InstallPackages { packages } => vec![run(install(packages))],
            Self::RemovePackages { packages } => vec![remove(packages)],
            Self::DownloadPackages { packages, removed } => vec![download(packages, removed)],
            Self::MakeRoom { packages } => vec![make_room(packages)],
            Self::InstallDependencies { packages } => vec![install_dependencies(packages)],
            Self::InstallBuilt {
                run: built,
                packages,
                reason,
            } => vec![install_built(built, packages, *reason)],
            Self::MarkDependencies { packages } => vec![run(mark_dependencies(packages))],
            Self::UpgradeSystem { upgrader } => vec![run(upgrade(*upgrader))],
            Self::CleanPackageCache => vec![
                run(Command::new(Program::Paccache).arg("-ruk0")),
                run(Command::new(Program::Paccache).arg("-rk1")),
                Invocation::Builtin(RootBuiltin::RemovePartialDownloads),
            ],
            Self::RemoveOrphans => vec![remove_orphans()],
            Self::RemoveMakeDependencies { packages } => {
                vec![remove_make_dependencies(packages)]
            }
            Self::RefreshKeyring => vec![run(refresh_keyring())],
            Self::RemoveDatabaseLock => vec![Invocation::Builtin(RootBuiltin::RemoveDatabaseLock)],
            Self::GarudaUpdateRemote { action, questions } => {
                vec![remote(*action, *questions)]
            }
            Self::GarudaHealthFix => vec![garuda_health(["--fix"])],
            Self::ChrootInstallation => vec![run(Command::new(Program::GarudaChroot).arg("-a"))],
            Self::InstallMirrorlist { mirrorlist } => {
                vec![Invocation::Builtin(RootBuiltin::InstallMirrorlist(
                    mirrorlist.clone(),
                ))]
            }
            Self::EnableUnits { units } => enable_now([], units),
            Self::DisableUnits { units } => on_each_unit(["disable", "--now"], units),
            Self::ControlUnits { operation, units } => operation.on(&[], units),
            Self::MaskUnits { units } => on_units(["mask"], units),
            Self::UnmaskUnits { units } => on_units(["unmask"], units),
            Self::AddToGroup { user, group } => accounts::add_to_group(user, group),
            Self::RemoveFromGroup { user, group } => accounts::remove_from_group(user, group),
            Self::SetShell { user, shell } => settings::set_shell(user, shell),
            Self::SetDns { provider } => settings::set_dns(*provider),
            Self::SetHblock { enabled } => settings::set_hblock(*enabled),
            Self::SetWifiBackend { backend } => settings::set_wifi_backend(*backend),
            Self::SetGarudaUpdateFlag { flag, enabled } => {
                settings::set_garuda_update_flag(*flag, *enabled)
            }
            Self::SetLocaleEnabled { locale, enabled } => {
                settings::set_locale_enabled(locale, *enabled)
            }
            Self::GenerateLocales => vec![run(Command::new(Program::LocaleGen))],
            Self::SetSystemLocale { locale } => settings::set_system_locale(locale),
            Self::InstallDkmsModule { build } => vec![run(build.command())],
            Self::CreateUser { user } => accounts::create_user(user),
            Self::SetPassword { user, password } => accounts::set_password(user, password.as_ref()),
            Self::DeleteUser { user, removal } => accounts::delete_user(user, removal),
            Self::SetUserLocked { user, locked } => accounts::set_locked(user, *locked),
            Self::SetFullName { user, full_name } => accounts::set_full_name(user, full_name),
            Self::SetHomeFolder { user, change } => accounts::set_home_folder(user, change),
            Self::CreateGroup { group } => accounts::create_group(group),
            Self::DeleteGroup { group, mark } => accounts::delete_group(group, *mark),
            Self::WriteConfigFile { write } => vec![write.invocation()],
            Self::ResolveMerge { merge } => {
                vec![Invocation::Builtin(RootBuiltin::ResolveMerge(
                    merge.clone(),
                ))]
            }
            Self::SnapshotBeforeMerges => {
                vec![Invocation::Builtin(RootBuiltin::SnapshotBeforeMerges)]
            }
            Self::LoadModule { module, driver } => network::load_module(module, *driver),
            Self::UnloadModule { module } => network::unload_module(module),
            Self::SetModuleBlacklisted {
                module,
                blacklisted,
            } => network::set_module_blacklisted(module, *blacklisted),
            Self::SetGrubSettings { settings } => boot::set_grub_settings(settings),
            Self::SetLoaderSettings { settings } => boot::set_loader_settings(settings),
            Self::GenerateGrubConfig => boot::generate_grub_config(),
            Self::SetPlymouthTheme { theme } => boot::set_plymouth_theme(theme),
            Self::SetKernelCmdline { parameters } => boot::set_kernel_cmdline(parameters),
            Self::SelectPlymouthTheme { theme } => vec![boot::plymouth_theme(theme)],
            Self::RebuildUkis { initramfs } => boot::rebuild_ukis(*initramfs),
            Self::RepairBoot {
                system,
                work,
                passphrase,
            } => repair::repair_boot(system, work, passphrase.as_ref()),
        }
    }

    /// Whether this installs what `removal`, the step right before it, made
    /// way for.
    pub const fn refills(&self, removal: &Self) -> bool {
        matches!(
            (removal, self),
            (
                Self::RemovePackages { packages: _ },
                Self::InstallPackages { packages: _ }
            ) | (
                Self::MakeRoom { packages: _ },
                Self::InstallBuilt {
                    run: _,
                    packages: _,
                    reason: _
                }
            )
        )
    }
}
