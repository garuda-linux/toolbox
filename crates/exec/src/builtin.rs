mod accounts;
mod change;
mod cmdline;
mod downloads;
mod grub;
mod home_file;
mod loader;
mod locale;
mod mirrorlist;
mod modules;
mod settings;
#[cfg(test)]
mod tests;
mod user;
mod user_config;

use std::io;
use std::path::Path;

pub use accounts::{account, below};
use change::{FileChange, changed, rewritten, rewritten_with, saved, unsynced};
pub use cmdline::write_kernel_cmdline;
pub use home_file::write_home_file;
pub use locale::{SystemLocaleChange, edit_locale_gen, set_system_locale};
use mirrorlist::{install_mirrorlist, mirrorlist_written};
pub use modules::edit_modprobe_blacklist;
use rustix::io::Errno;
pub use settings::{set_garuda_update_flag, shell_is_listed, write_dns_config, write_wifi_backend};
use toolbox_fs::absent_as_none;
use toolbox_plan::procedure::{DATABASE_LOCK, RootBuiltin, SHELLS};
use toolbox_plan::protocol::Outcome;
use toolbox_plan::sdboot::KERNEL_CMDLINE;
use toolbox_plan::{
    DNS_CONFIG, GARUDA_UPDATE_CONFIG, LOCALE_CONF, LOCALE_GEN, LocaleName, MODPROBE_BLACKLIST,
    NETWORKMANAGER_CONF_D, ShellPath, StepId, WIFI_BACKEND_CONFIG,
};
pub use user::{home_write, user_config};
pub use user_config::edit_user_config;

use self::accounts::{check_home_move, require_free_home};
use crate::apply::EventSink;
use crate::report::{failure, note};
use crate::{config_file, repair};

const PROC: &str = "proc";
pub const SYSTEM_ROOT: &str = "/";

const NEEDS_RUNNER: &str = "this step runs programs, which needs a runner";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum LockRemoval {
    Removed,
    NoLock,
    /// A live transaction owns the lock. Removing it would let a second
    /// one corrupt the database.
    Held {
        pid: u32,
    },
}

/// Runs `builtin` against the system below `root` and reports to `sink`.
#[expect(
    clippy::too_many_lines,
    reason = "one arm per builtin, a new builtin fails to compile until it is run"
)]
pub fn execute(
    root: &Path,
    step: StepId,
    builtin: &RootBuiltin,
    sink: &mut dyn EventSink,
) -> Outcome {
    match builtin {
        RootBuiltin::RemoveDatabaseLock => database_lock(root, step, sink),
        RootBuiltin::RemovePartialDownloads => downloads::removed(root, step, sink),
        RootBuiltin::InstallMirrorlist(mirrorlist) => {
            mirrorlist_written(step, install_mirrorlist(root, mirrorlist), sink)
        }
        RootBuiltin::RequireListedShell(shell) => listed_shell(root, step, shell, sink),
        RootBuiltin::WriteDnsConfig(provider) => changed(
            step,
            sink,
            &format!("/{NETWORKMANAGER_CONF_D}/{DNS_CONFIG}"),
            write_dns_config(root, *provider),
        ),
        RootBuiltin::WriteWifiBackend(backend) => changed(
            step,
            sink,
            &format!("/{NETWORKMANAGER_CONF_D}/{WIFI_BACKEND_CONFIG}"),
            write_wifi_backend(root, *backend),
        ),
        RootBuiltin::SetGarudaUpdateFlag { flag, on } => changed(
            step,
            sink,
            &format!("/{GARUDA_UPDATE_CONFIG}"),
            set_garuda_update_flag(root, *flag, *on),
        ),
        RootBuiltin::EditLocaleGen { entry, on } => changed(
            step,
            sink,
            &format!("/{LOCALE_GEN}"),
            edit_locale_gen(root, entry, *on),
        ),
        RootBuiltin::SetSystemLocale(locale) => system_locale(root, step, locale, sink),
        RootBuiltin::RequireOrdinaryUser(who) => {
            accounts::require_ordinary_user(root, step, who, sink)
        }
        RootBuiltin::CheckRemoval(removal) => accounts::check_removal(root, step, removal, sink),
        RootBuiltin::CheckHomeMove(who, change) => check_home_move(root, step, who, change, sink),
        RootBuiltin::RequireFreeHome(who, folder) => {
            require_free_home(root, step, who, folder, sink)
        }
        RootBuiltin::RequireSafeHome(folder) => {
            accounts::require_safe_home(root, step, folder, sink)
        }
        RootBuiltin::WriteConfigFile(write) => config_file::execute(root, step, write, sink),
        RootBuiltin::EditModprobeBlacklist { module, on } => changed(
            step,
            sink,
            &format!("/{MODPROBE_BLACKLIST}"),
            edit_modprobe_blacklist(root, module, *on),
        ),
        RootBuiltin::EditGrubDefaults(settings) => grub::execute(root, step, settings, sink),
        RootBuiltin::EditLoaderConf(change) => changed(
            step,
            sink,
            "loader.conf on the EFI system partition",
            loader::edit_loader_conf(root, change),
        ),
        RootBuiltin::WriteKernelCmdline(parameters) => changed(
            step,
            sink,
            &format!("/{KERNEL_CMDLINE}"),
            write_kernel_cmdline(root, parameters),
        ),
        RootBuiltin::PrepareRepairMount => repair::execute_prepare(root, step, sink),
        RootBuiltin::RequireInstalledSystem(need) => {
            repair::execute_require(root, step, *need, sink)
        }
        RootBuiltin::RecheckRepairDevices { system, work } => {
            repair::execute_recheck(root, step, system, work, sink)
        }
        // They run programs, which only the runner can: `apply` hands them there.
        RootBuiltin::RebuildInitramfs { root: _ }
        | RootBuiltin::RebuildUkis { root: _ }
        | RootBuiltin::SnapshotBeforeMerges
        | RootBuiltin::MoveHome(_, _)
        | RootBuiltin::ResolveMerge(_)
        | RootBuiltin::InstallBuilt {
            run: _,
            packages: _,
            reason: _,
        }
        | RootBuiltin::RepairBootLoader { system: _, work: _ } => failure(step, sink, NEEDS_RUNNER),
    }
}

/// # Errors
///
/// When `/proc` cannot be listed or the lock cannot be removed.
fn remove_database_lock(proc_root: &Path, lock: &Path) -> io::Result<LockRemoval> {
    // The path as a descriptor's link names it, with no link on the way.
    let Some(held) = absent_as_none(std::fs::canonicalize(lock))? else {
        return Ok(LockRemoval::NoLock);
    };
    if let Some(pid) = lock_holder(proc_root, &held)? {
        return Ok(LockRemoval::Held { pid });
    }

    match std::fs::remove_file(lock) {
        Ok(()) => Ok(LockRemoval::Removed),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(LockRemoval::NoLock),
        Err(error) => Err(error),
    }
}

/// libalpm keeps the lock's descriptor until its transaction ends, so
/// this finds pacman, pamac and `PackageKit` alike, whatever their name.
///
/// A descriptor's link is read, never followed: following it would wait
/// on whatever its file lives on, such as a dead network mount. The link
/// of a deleted file ends in ` (deleted)`, which no lock that exists has.
fn lock_holder(proc_root: &Path, lock: &Path) -> io::Result<Option<u32>> {
    process_with(proc_root, |open| open == lock)
}

/// The process that has a file open whose path `wanted` accepts.
fn process_with(proc_root: &Path, wanted: impl Fn(&Path) -> bool) -> io::Result<Option<u32>> {
    for entry in std::fs::read_dir(proc_root)? {
        let entry = entry?;
        let Some(pid) = entry
            .file_name()
            .to_str()
            .and_then(|name| name.parse::<u32>().ok())
        else {
            continue;
        };

        let process = entry.path();
        match has_open(&process, &wanted) {
            Ok(true) => return Ok(Some(pid)),
            Ok(false) => {}
            // Once a process has ended, every look at it fails, with
            // `ENOENT` or with `ESRCH`.
            Err(error) => {
                if process.try_exists()? {
                    let said = format!("cannot read the open files of process {pid}: {error}");
                    return Err(io::Error::new(error.kind(), said));
                }
            }
        }
    }

    Ok(None)
}

/// # Errors
///
/// When the open files of `process` cannot be read.
fn has_open(process: &Path, wanted: impl Fn(&Path) -> bool) -> io::Result<bool> {
    let Some(open) = absent_as_none(std::fs::read_dir(process.join("fd")))? else {
        return Ok(false);
    };

    for file in open {
        // `None` for a file closed since the listing, and for a path of more
        // than 4096 bytes, which is none of pacman's.
        let target = match absent_as_none(std::fs::read_link(file?.path())) {
            Err(error) if Errno::from_io_error(&error) == Some(Errno::NAMETOOLONG) => None,
            read => read?,
        };

        if target.is_some_and(|target| wanted(&target)) {
            return Ok(true);
        }
    }

    Ok(false)
}

fn database_lock(root: &Path, step: StepId, sink: &mut dyn EventSink) -> Outcome {
    match remove_database_lock(&root.join(PROC), &root.join(DATABASE_LOCK)) {
        Ok(LockRemoval::Removed) => note(
            step,
            sink,
            "removed the pacman database lock",
            Outcome::Succeeded,
        ),
        Ok(LockRemoval::NoLock) => note(
            step,
            sink,
            "there is no pacman database lock",
            Outcome::Skipped,
        ),
        Ok(LockRemoval::Held { pid }) => failure(
            step,
            sink,
            format!("process {pid} holds the pacman lock, so it stays"),
        ),
        Err(error) => failure(
            step,
            sink,
            format!("cannot remove the pacman lock: {error}"),
        ),
    }
}

fn system_locale(
    root: &Path,
    step: StepId,
    locale: &LocaleName,
    sink: &mut dyn EventSink,
) -> Outcome {
    match set_system_locale(root, locale) {
        Ok(SystemLocaleChange::Changed(change)) => changed(
            step,
            sink,
            &format!("/{LOCALE_CONF}"),
            Ok::<_, io::Error>(change),
        ),
        Ok(SystemLocaleChange::NotEnabled) => failure(
            step,
            sink,
            format!("{locale} is not enabled in /{LOCALE_GEN}, so it cannot be the system locale"),
        ),
        Err(error) => failure(step, sink, format!("cannot change /{LOCALE_CONF}: {error}")),
    }
}

fn listed_shell(root: &Path, step: StepId, shell: &ShellPath, sink: &mut dyn EventSink) -> Outcome {
    match shell_is_listed(root, shell) {
        Ok(true) => note(
            step,
            sink,
            format!("{shell} is listed in /{SHELLS}"),
            Outcome::Succeeded,
        ),
        Ok(false) => failure(
            step,
            sink,
            format!("{shell} is not listed in /{SHELLS}, so it cannot be a login shell"),
        ),
        Err(error) => failure(step, sink, format!("cannot read /{SHELLS}: {error}")),
    }
}
