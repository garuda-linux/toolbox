mod user;

use std::fmt;

pub use user::UserBuiltin;

use super::{
    AccountRemoval, CHAOTIC_MIRRORLIST, Command, DATABASE_LOCK, FIRST_USER_ID, InitramfsRoot,
    PACKAGE_CACHE, SHELLS, Shown, home_folder, in_root, initramfs_rebuilds, root_why, uki_rebuilds,
};
use crate::garuda_update::GARUDA_UPDATE_CONFIG;
use crate::grub::GRUB_DEFAULTS;
use crate::locale::{LOCALE_CONF, LOCALE_GEN};
use crate::mirrorlist::SAMPLE_MIRRORS;
use crate::network::MODPROBE_BLACKLIST;
use crate::repair::{ESP_FOLDER, REPAIR_ROOT, RepairNeed};
use crate::sdboot::{KERNEL_CMDLINE, LOADER_CONF, LoaderChange};
use crate::settings::{
    DNS_CONFIG, NETWORKMANAGER_CONF_D, OLD_WIFI_BACKEND_CONFIG, WIFI_BACKEND_CONFIG,
};
use crate::{
    AUR_BUILT, AUR_STORE, BuildRun, ConfigWrite, DnsProvider, GarudaUpdateFlag, GrubSettings,
    HomeChange, HomeDirectory, HomeFiles, InstallReason, InstalledSystem, KernelModule,
    LocaleEntry, LocaleName, MergeResolve, Mirrorlist, PackageName, ParametersChange, RepairWork,
    ShellPath, TargetList, Toggle, UserName, WifiBackend,
};

/// Work a step does in code, because it needs a check no single program
/// offers. Each side has its own, so neither can be handed the other's.
pub trait Builtin: 'static {
    /// The part's command as the Console shows it.
    ///
    /// # Errors
    ///
    /// When `out` takes no more text.
    fn write_command(&self, out: &mut fmt::Formatter<'_>, shown: Shown) -> fmt::Result;

    /// Why the part runs, after `#` in the output of `queue show`.
    fn why(&self) -> Option<&'static str>;

    /// Whether a skip means that the work of the whole step is done, so
    /// the rest of its procedure has nothing to run on.
    fn ends_step_when_skipped(&self) -> bool {
        false
    }
}

/// Work the helper does itself, as root and without a user's home.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RootBuiltin {
    /// Deletes `/var/lib/pacman/db.lck`, but only when no pacman process
    /// runs (a live transaction holds the lock for a reason).
    RemoveDatabaseLock,
    /// Deletes the `download-XXXXXX` folders interrupted downloads leave in
    /// the package cache, but only while no package program uses them.
    RemovePartialDownloads,
    /// Replaces the Chaotic-AUR mirrorlist atomically without following
    /// symlinks, keeping the old file as `chaotic-mirrorlist.bak`.
    InstallMirrorlist(Mirrorlist),
    /// Fails unless the shell is listed in `/etc/shells`. Root may set any
    /// program as a login shell with chsh, so the helper checks the list
    /// that chsh only enforces for users.
    RequireListedShell(ShellPath),
    /// Writes NetworkManager's DNS drop-in for the provider, or removes it
    /// for the default.
    WriteDnsConfig(DnsProvider),
    /// Writes NetworkManager's Wi-Fi backend drop-in for iwd, or removes it
    /// (and the older tool's one) for `wpa_supplicant`.
    WriteWifiBackend(WifiBackend),
    /// Sets one switch in garuda-update's config, creating the file when
    /// it is missing.
    SetGarudaUpdateFlag { flag: GarudaUpdateFlag, on: Toggle },
    /// Switches one line of `/etc/locale.gen` on or off, every other byte
    /// kept.
    EditLocaleGen { entry: LocaleEntry, on: Toggle },
    /// Sets `LANG` in `/etc/locale.conf`. Fails unless `/etc/locale.gen`
    /// has a locale enabled that provides it: a `LANG` without its locale
    /// leaves every program with the C locale and warnings.
    SetSystemLocale(LocaleName),
    /// Fails for an account whose user id is outside [`FIRST_USER_ID`] to
    /// [`crate::LAST_USER_ID`], root and `nobody` among them, and for an
    /// account `/etc/passwd` does not list. The app's own guard is no
    /// protection once a request is on the wire.
    RequireOrdinaryUser(UserName),
    /// Skips the rest of the step when the account has the new home already
    /// and its old folder is gone, as after a run that was cut off behind the
    /// move. Fails, with both folders left as they are, when an earlier move
    /// stopped halfway, or when the account got another home since.
    CheckHomeMove(UserName, HomeChange),
    /// Fails when the folder exists or lies in the home the account has now,
    /// when the folder above it or the old home is missing, or when another
    /// file system has no room for the files. [`Self::MoveHome`] writes
    /// `/etc/passwd` before it moves, so what it would refuse is refused
    /// here. A folder on the way may belong to the account of the user.
    RequireFreeHome(UserName, HomeDirectory),
    /// [`home_folder`] with the files. A cancel does not stop it. When it
    /// fails and the old folder still has every file, the account gets that
    /// folder back. Neither folder is ever deleted here.
    MoveHome(UserName, HomeDirectory),
    /// Fails below a folder everyone may write, where `useradd -m` makes
    /// the home.
    RequireSafeHome(HomeDirectory),
    /// Skips when there is nothing left to take away, which ends the step
    /// ([`Builtin::ends_step_when_skipped`]).
    CheckRemoval(AccountRemoval),
    /// Replaces a config file with the text the user edited, keeping
    /// owner and mode and the previous version in the backup folder. Fails
    /// when the file no longer is the version the edit started from.
    WriteConfigFile(ConfigWrite),
    /// Removes a copy pacman left beside a configuration file, or puts it
    /// or a merged text in the file's place. Fails unless pacman lists the
    /// file as a backup file and both files are as the user saw them.
    ResolveMerge(MergeResolve),
    /// Runs [`crate::merge::snapshot`] where snapper has a configuration of
    /// the root file system, else does nothing.
    SnapshotBeforeMerges,
    /// Copies the built files of `packages` from the caller's [`AUR_BUILT`]
    /// folder to [`AUR_STORE`], then `pacman -U`s the copies. Fails unless
    /// every folder on the way belongs to the caller alone and each package
    /// has one file.
    InstallBuilt {
        run: BuildRun,
        packages: TargetList<PackageName>,
        reason: InstallReason,
    },
    /// Adds a module to the app's own modprobe file or takes it out again.
    /// No other modprobe file is ever written.
    EditModprobeBlacklist { module: KernelModule, on: Toggle },
    /// Sets variables of `/etc/default/grub` and keeps the old file
    /// beside it. Fails without the file: GRUB is not the boot loader then.
    EditGrubDefaults(GrubSettings),
    /// The ESP comes from the helper's own mount table, never from the
    /// request, so no request can point root at another file.
    EditLoaderConf(LoaderChange),
    /// The old file stays as `cmdline.bak`. A missing one is created.
    WriteKernelCmdline(ParametersChange),
    /// Makes the folder a boot repair mounts the installed system at,
    /// for root alone. Fails when something is mounted there already.
    PrepareRepairMount,
    /// Fails unless the file system mounted for a boot repair holds an
    /// installed system with a kernel and the programs of its boot loader.
    /// Without this check a wrong partition would get a boot loader that starts
    /// nothing.
    RequireInstalledSystem(RepairNeed),
    /// Checks the devices of a boot repair again, right before the boot
    /// loader's installer or builder writes to one. A stick plugged in or out
    /// since the preflight renumbers the kernel's device names.
    RecheckRepairDevices {
        system: InstalledSystem,
        work: RepairWork,
    },
    /// Runs the first of [`initramfs_rebuilds`] whose program is
    /// installed below `root`. Fails when none is.
    RebuildInitramfs { root: InitramfsRoot },
    /// Runs the first of [`uki_rebuilds`] that is installed below `root`.
    /// Fails when none is.
    RebuildUkis { root: InitramfsRoot },
    /// The helper looks at the mounted system and runs
    /// [`crate::boot_loader_steps`] for its boot loader.
    RepairBootLoader {
        system: InstalledSystem,
        work: RepairWork,
    },
}

impl Builtin for RootBuiltin {
    #[expect(
        clippy::too_many_lines,
        reason = "one arm per builtin, a new builtin fails to compile until it names its command"
    )]
    fn write_command(&self, out: &mut fmt::Formatter<'_>, shown: Shown) -> fmt::Result {
        match self {
            Self::RemoveDatabaseLock => write!(out, "rm /{DATABASE_LOCK}"),
            Self::RemovePartialDownloads => {
                write!(out, "rm -r /{PACKAGE_CACHE}/download-??????")
            }
            Self::InstallMirrorlist(mirrorlist) => {
                let servers = match mirrorlist.servers() {
                    _ if mirrorlist.as_str() == SAMPLE_MIRRORS => "the ranked servers".to_owned(),
                    1 => "1 server".to_owned(),
                    many => format!("{many} servers"),
                };

                write!(
                    out,
                    "write /{CHAOTIC_MIRRORLIST} ({servers}), the old one kept as chaotic-mirrorlist.bak"
                )
            }
            Self::RequireListedShell(shell) => {
                write!(out, "check that {shell} is listed in /{SHELLS}")
            }
            Self::WriteDnsConfig(provider) => dns_config(out, *provider),
            Self::WriteWifiBackend(backend) => wifi_backend(out, *backend),
            Self::SetGarudaUpdateFlag { flag, on } => {
                let name = flag.key();

                if on.is_on() {
                    write!(out, "set {name}=1 in /{GARUDA_UPDATE_CONFIG}")
                } else {
                    write!(out, "comment out {name} in /{GARUDA_UPDATE_CONFIG}")
                }
            }
            Self::EditLocaleGen { entry, on } => {
                let verb = if on.is_on() { "enable" } else { "comment out" };
                write!(out, "{verb} `{entry}` in /{LOCALE_GEN}")
            }
            Self::RequireOrdinaryUser(user) => ordinary_user_check(out, user),
            Self::CheckHomeMove(user, change) => {
                write!(
                    out,
                    "check that the files of {user} are not in {} yet",
                    change.home
                )
            }
            Self::RequireFreeHome(_, home) => write!(out, "check that {home} does not exist yet"),
            Self::MoveHome(user, home) => {
                write!(out, "{}", home_folder(user, home.as_str(), HomeFiles::Move))
            }
            Self::RequireSafeHome(home) => write!(out, "check the folders above {home}"),
            Self::CheckRemoval(removal) => fmt::Display::fmt(removal, out),
            Self::WriteConfigFile(write) => out.write_str(&write.command()),
            Self::ResolveMerge(resolve) => out.write_str(&resolve.command()),
            Self::SnapshotBeforeMerges => write!(
                out,
                "{}, where snapper has a configuration of /",
                crate::merge::snapshot()
            ),
            Self::InstallBuilt {
                run,
                packages,
                reason,
            } => {
                let names: Vec<&str> = packages.iter().map(PackageName::as_str).collect();
                let flag = reason
                    .pacman_flag()
                    .map_or_else(String::new, |flag| format!("{flag} "));

                write!(
                    out,
                    "copy {} from ~/{AUR_BUILT}/{run} to /{AUR_STORE}, then pacman -U {flag}--noconfirm --",
                    names.join(" "),
                )
            }
            Self::EditModprobeBlacklist { module, on } => {
                let verb = if on.is_on() { "add" } else { "remove" };
                write!(out, "{verb} `blacklist {module}` in /{MODPROBE_BLACKLIST}")
            }
            Self::EditGrubDefaults(settings) => write!(out, "set {settings} in /{GRUB_DEFAULTS}"),
            Self::EditLoaderConf(change) => loader_conf(out, change),
            Self::WriteKernelCmdline(parameters) => kernel_cmdline(out, parameters),
            Self::PrepareRepairMount => write!(out, "mkdir -p /{REPAIR_ROOT}"),
            Self::RequireInstalledSystem(need) => installed_system(out, *need),
            Self::RecheckRepairDevices { system: _, work: _ } => {
                out.write_str("check the devices of the repair again")
            }
            Self::SetSystemLocale(locale) => write!(out, "set LANG={locale} in /{LOCALE_CONF}"),
            Self::RebuildInitramfs { root } => {
                rebuild(out, initramfs_rebuilds(), |command| root.wrap(command))
            }
            Self::RebuildUkis { root } => {
                rebuild(out, uki_rebuilds(), |command| in_root(command, *root))
            }
            Self::RepairBootLoader { system, work } => {
                crate::action::describe_loader(out, system, work, shown)
            }
        }
    }

    fn why(&self) -> Option<&'static str> {
        root_why(self)
    }

    fn ends_step_when_skipped(&self) -> bool {
        matches!(self, Self::CheckRemoval(_) | Self::CheckHomeMove(_, _))
    }
}

fn dns_config(out: &mut fmt::Formatter<'_>, provider: DnsProvider) -> fmt::Result {
    if provider.config().is_some() {
        write!(
            out,
            "write /{NETWORKMANAGER_CONF_D}/{DNS_CONFIG} (servers={})",
            provider.servers().join(",")
        )
    } else {
        write!(out, "rm -f /{NETWORKMANAGER_CONF_D}/{DNS_CONFIG}")
    }
}

fn wifi_backend(out: &mut fmt::Formatter<'_>, backend: WifiBackend) -> fmt::Result {
    if backend.config().is_some() {
        write!(
            out,
            "write /{NETWORKMANAGER_CONF_D}/{WIFI_BACKEND_CONFIG} (wifi.backend={})",
            backend.into_str()
        )
    } else {
        write!(
            out,
            "rm -f /{NETWORKMANAGER_CONF_D}/{WIFI_BACKEND_CONFIG} /{NETWORKMANAGER_CONF_D}/{OLD_WIFI_BACKEND_CONFIG}"
        )
    }
}

fn installed_system(out: &mut fmt::Formatter<'_>, need: RepairNeed) -> fmt::Result {
    const SDBOOT_ESP: &str = "its EFI system partition in /etc/fstab";

    let programs = match need {
        RepairNeed::Menu => "grub-mkconfig, or on systemd-boot kernel-install",
        RepairNeed::MenuWithEsp => {
            &format!("grub-mkconfig, or on systemd-boot kernel-install and {SDBOOT_ESP}")
        }
        RepairNeed::Installer => "grub-install and grub-mkconfig",
        RepairNeed::InstallerWithEsp => &format!(
            "grub-install, grub-mkconfig and the folder /{ESP_FOLDER}, or on systemd-boot bootctl, kernel-install and {SDBOOT_ESP}"
        ),
    };

    write!(
        out,
        "check that /{REPAIR_ROOT} holds an installed system with a kernel, {programs}"
    )
}

fn loader_conf(out: &mut fmt::Formatter<'_>, change: &LoaderChange) -> fmt::Result {
    write!(
        out,
        "set {change} in {LOADER_CONF} on the EFI system partition"
    )
}

/// `wrap` gives a command as it runs for its root.
fn rebuild(
    out: &mut fmt::Formatter<'_>,
    [first, fallback]: [Command; 2],
    wrap: impl Fn(Command) -> Command,
) -> fmt::Result {
    let name = first.program().name();

    write!(
        out,
        "{}, or {} where {name} is not installed",
        wrap(first),
        wrap(fallback)
    )
}

fn kernel_cmdline(out: &mut fmt::Formatter<'_>, parameters: &ParametersChange) -> fmt::Result {
    write!(
        out,
        "write the parameters {parameters} to /{KERNEL_CMDLINE}"
    )
}

pub(super) fn ordinary_user_check(out: &mut fmt::Formatter<'_>, user: &UserName) -> fmt::Result {
    write!(
        out,
        "check that {user} is an ordinary account (id {FIRST_USER_ID} to {})",
        crate::LAST_USER_ID
    )
}
