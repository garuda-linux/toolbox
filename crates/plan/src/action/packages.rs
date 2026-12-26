use super::{Questions, RemoteAction, TargetList, Upgrader, names};
use crate::procedure::{
    Command, Invocation, PrintedFailure, Program, RootBuiltin, STAYING_PACKAGES,
};
use crate::{BuildRun, InstallReason, PackageName};

pub(super) fn install(packages: &TargetList<PackageName>) -> Command {
    pacman(["-S", "--needed", "--noconfirm", "--"]).args(names(packages))
}

/// Only the missing names, so an installed package keeps its install reason.
pub(super) fn install_dependencies(packages: &TargetList<PackageName>) -> Invocation {
    Invocation::RunWithUnmetFrom {
        test: pacman(["-T", "--"]).args(names(packages)),
        run: pacman(["-S", "--needed", "--asdeps", "--noconfirm", "--"]),
    }
}

pub(super) fn install_built(
    run: &BuildRun,
    packages: &TargetList<PackageName>,
    reason: InstallReason,
) -> Invocation {
    Invocation::Builtin(RootBuiltin::InstallBuilt {
        run: run.clone(),
        packages: packages.clone(),
        reason,
    })
}

/// `-Rn` without `-s`, so each round removes only names the helper
/// checked, and a dependency only an orphan needed is checked in the next.
pub(super) fn remove_orphans() -> Invocation {
    Invocation::RunWithTargetsFrom {
        query: pacman(["-Qtdq"]),
        run: pacman(["-Rn", "--noconfirm", "--"]),
    }
}

pub(super) fn make_room(packages: &TargetList<PackageName>) -> Invocation {
    Invocation::RunUnlessItRemovesProtected {
        preview: removal_preview("-R", packages),
        run: pacman(["-Rn", "--noconfirm", "--"]).args(names(packages)),
    }
}

pub(super) fn mark_dependencies(packages: &TargetList<PackageName>) -> Command {
    pacman(["-D", "--asdeps", "--"]).args(names(packages))
}

/// `-Qdtq`, not `-Qdttq`: a package that another one lists as optional stays.
pub(super) fn remove_make_dependencies(packages: &TargetList<PackageName>) -> Invocation {
    Invocation::RunWithOrphansFrom {
        query: pacman(["-Qdtq", "--"]).args(names(packages)),
        run: pacman(["-Rn", "--noconfirm", "--"]),
    }
}

/// pacman resolves against what is installed. Without its own view of the
/// database it would miss a dependency that leaves with `removed`.
pub(super) fn download(
    packages: &TargetList<PackageName>,
    removed: &TargetList<PackageName>,
) -> Invocation {
    Invocation::DownloadBeforeRemoval {
        preview: removal_preview("-Rs", removed),
        run: pacman(["-Sw", "--needed", "--noconfirm"])
            .arg("--dbpath")
            .arg(format!("/{STAYING_PACKAGES}"))
            .arg("--")
            .args(names(packages)),
    }
}

/// pacman refuses `--print` with `--nosave`, which changes no target.
fn removal_preview(removal: &str, packages: &TargetList<PackageName>) -> Command {
    pacman([removal, "--print", "--print-format", "%n", "--"]).args(names(packages))
}

pub(super) fn remove(packages: &TargetList<PackageName>) -> Invocation {
    Invocation::RunUnlessItRemovesProtected {
        preview: removal_preview("-Rs", packages),
        run: pacman(["-Rns", "--noconfirm", "--"]).args(names(packages)),
    }
}

pub(super) fn refresh_keyring() -> Command {
    Command::new(Program::PacmanKey).arg("--refresh-keys")
}

fn garuda_update() -> Command {
    Command::new(Program::GarudaUpdate).env("GARUDA_UPDATE_TOOLBOX", "1")
}

/// `garuda-update remote` runs the script before it reads its options, so
/// `--noconfirm` cannot reach the upgrade the script starts. That upgrade
/// reads `PACMAN_NOCONFIRM` from the environment instead.
pub(super) fn remote(action: RemoteAction, questions: Questions) -> Invocation {
    let command = match questions {
        Questions::Asked => garuda_update(),
        Questions::Answered => garuda_update().env("PACMAN_NOCONFIRM", "1"),
    };

    let command = command.args(["remote", action.into_str()]);
    match action {
        // The script resets the audio of the user that `SUDO_USER` or
        // `PKEXEC_UID` names. When it finds none, it says so, skips the
        // reset and still ends with 0.
        RemoteAction::ResetAudio => Invocation::RunUnlessPrinted {
            command: command.caller_uid_in("PKEXEC_UID"),
            failure: PrintedFailure {
                marker: "Could not detect sudo user.",
                means: "fails when the script finds no user to reset the audio of",
            },
        },
        RemoteAction::Fix
        | RemoteAction::Keyring
        | RemoteAction::FullFix
        | RemoteAction::ResetSnapper
        | RemoteAction::Reinstall => Invocation::Run(command),
    }
}

pub(super) fn upgrade(upgrader: Upgrader) -> Command {
    match upgrader {
        Upgrader::GarudaUpdate => garuda_update().arg("--skip-mirrorlist"),
        Upgrader::GarudaUpdateUnattended => {
            garuda_update().args(["--skip-mirrorlist", "--noconfirm"])
        }
        Upgrader::Pacman => pacman(["-Syu", "--noconfirm"]),
    }
}

fn pacman<const N: usize>(args: [&str; N]) -> Command {
    Command::new(Program::Pacman).args(args)
}
