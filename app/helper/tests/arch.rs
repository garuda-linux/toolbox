//! The helper in run mode, as root, against pacman in the Arch test image
//! (`ci/arch/Containerfile`). Every test changes the system, so they are
//! ignored elsewhere. Run them one at a time (`scripts/arch-it.sh`).

#[path = "arch/alone.rs"]
mod alone;
#[path = "arch/aur.rs"]
mod aur;
#[path = "arch/aur_gates.rs"]
mod aur_gates;
#[path = "arch/aur_refusals.rs"]
mod aur_refusals;
#[path = "arch/boot.rs"]
mod boot;
#[path = "arch/cache.rs"]
mod cache;
#[path = "arch/cmdline.rs"]
mod cmdline;
mod common;
#[path = "arch/configs.rs"]
mod configs;
#[path = "arch/diagnostics.rs"]
mod diagnostics;
#[path = "arch/downloads.rs"]
mod downloads;
#[path = "arch/groups.rs"]
mod groups;
#[path = "arch/home_moves.rs"]
mod home_moves;
#[path = "arch/homes.rs"]
mod homes;
#[path = "arch/loader.rs"]
mod loader;
#[path = "arch/locales.rs"]
mod locales;
#[path = "arch/make_dependencies.rs"]
mod make_dependencies;
#[path = "arch/merges.rs"]
mod merges;
#[path = "arch/network.rs"]
mod network;
mod oneshot;
#[path = "arch/passwords.rs"]
mod passwords;
mod person;
#[path = "arch/protected.rs"]
mod protected;
#[path = "arch/repair.rs"]
mod repair;
mod repair_names;
#[path = "arch/rivals.rs"]
mod rivals;
#[path = "arch/sdboot.rs"]
mod sdboot;
#[path = "arch/set_id.rs"]
mod set_id;
#[path = "arch/settings.rs"]
mod settings;
#[path = "arch/users.rs"]
mod users;

use core::error::Error;
use std::io::Write as _;
use std::path::Path;
use std::process::Command;

use common::{Reply, Run, TestResult, events, helper, helper_answering, outcomes, request};
use toolbox_plan::protocol::{Event, Mode, Outcome};
use toolbox_plan::{Mirrorlist, PackageName, RootAction, TargetList, Upgrader};

const TEST_PACKAGES: [&str; 11] = [
    "toolbox-test-a",
    "toolbox-test-dep",
    "toolbox-test-conflict",
    "toolbox-test-swap",
    "toolbox-test-bundle",
    "toolbox-test-desk",
    "toolbox-test-sound",
    "toolbox-test-up",
    "toolbox-test-on-protected",
    "chaotic-mirrorlist",
    "toolbox-test-aur",
];

/// Runs `actions` for real and returns every step's outcome.
/// When a step did not succeed, the helper's own messages and the programs'
/// output go to the test's stderr, which `cargo test` shows on failure.
fn apply(actions: Vec<RootAction>) -> Result<Vec<Outcome>, Box<dyn Error>> {
    apply_answering(actions, None)
}

/// The outcomes of a run and the text the helper printed about it.
fn apply_printed(actions: Vec<RootAction>) -> Result<(Vec<Outcome>, String), Box<dyn Error>> {
    let output = helper_answering(&["apply"], &request(Mode::Run, actions)?, None)?;

    Ok((outcomes(&output)?, printed(&output)?))
}

/// [`apply`] that answers a question of the running program, as a person
/// in the Console does. A program that asks waits for it, else for ever.
fn apply_answering(
    actions: Vec<RootAction>,
    reply: Option<Reply<'_>>,
) -> Result<Vec<Outcome>, Box<dyn Error>> {
    let output = helper_answering(&["apply"], &request(Mode::Run, actions)?, reply)?;
    let outcomes = outcomes(&output)?;

    let all_fine = outcomes
        .iter()
        .all(|outcome| matches!(outcome, Outcome::Succeeded | Outcome::Skipped));

    if !all_fine || outcomes.is_empty() {
        writeln!(
            std::io::stderr(),
            "helper exit: {}\nhelper stderr:\n{}\nevents:\n{}\nprinted:\n{}",
            output.status,
            output.stderr,
            output.stdout,
            printed(&output)?
        )?;
    }

    Ok(outcomes)
}

const fn failed(outcomes: &[Outcome]) -> bool {
    matches!(
        outcomes,
        [Outcome::Failed {
            cause: _,
            cleanup_failed: _
        }]
    )
}

/// Everything the steps printed, as the Console shows it.
fn printed(output: &Run) -> Result<String, Box<dyn Error>> {
    Ok(events(output)?
        .into_iter()
        .filter_map(|event| match event {
            Event::Output { step: _, data } => Some(data),
            Event::Accepted
            | Event::OthersRun
            | Event::Rejected { reason: _ }
            | Event::Started { step: _ }
            | Event::Waiting { step: _ }
            | Event::Finished {
                step: _,
                outcome: _,
            }
            | Event::Done => None,
        })
        .collect())
}

/// A file's bytes, or `None` when it does not exist.
fn saved(path: &str) -> Result<Option<Vec<u8>>, Box<dyn Error>> {
    match std::fs::read(path) {
        Ok(bytes) => Ok(Some(bytes)),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(error.into()),
    }
}

fn restore(path: &str, bytes: Option<&[u8]>) -> TestResult {
    match bytes {
        Some(bytes) => std::fs::write(path, bytes)?,
        None if Path::new(path).exists() => std::fs::remove_file(path)?,
        None => {}
    }

    Ok(())
}

fn installed(name: &str) -> bool {
    Command::new("pacman")
        .args(["-Q", name])
        .output()
        .is_ok_and(|output| output.status.success())
}

fn version(name: &str) -> String {
    Command::new("pacman")
        .args(["-Q", name])
        .output()
        .map(|output| String::from_utf8_lossy(&output.stdout).trim().to_owned())
        .unwrap_or_default()
}

fn packages(names: &[&str]) -> Result<TargetList<PackageName>, Box<dyn Error>> {
    let names: Result<Vec<PackageName>, _> =
        names.iter().map(|name| PackageName::new(*name)).collect();

    Ok(TargetList::new(names?)?)
}

/// Leaves only `toolbox-test-up` installed, as the image starts.
fn reset() -> TestResult {
    let present: Vec<&str> = TEST_PACKAGES
        .into_iter()
        .filter(|name| *name != "toolbox-test-up" && installed(name))
        .collect();

    if !present.is_empty() {
        Command::new("pacman")
            .args(["-Rdd", "--noconfirm"])
            .args(&present)
            .status()?;
    }

    Ok(())
}

#[test]
#[ignore = "needs the Arch container"]
fn installing_pulls_in_dependencies_and_removing_cleans_them_up() -> TestResult {
    reset()?;

    let installed_now = apply(vec![RootAction::InstallPackages {
        packages: packages(&["toolbox-test-a"])?,
    }])?;

    assert_eq!(installed_now, [Outcome::Succeeded]);
    assert!(installed("toolbox-test-a") && installed("toolbox-test-dep"));

    let removed = apply(vec![RootAction::RemovePackages {
        packages: packages(&["toolbox-test-a"])?,
    }])?;

    assert_eq!(removed, [Outcome::Succeeded]);
    assert!(!installed("toolbox-test-a"));
    assert!(
        !installed("toolbox-test-dep"),
        "-Rns removes the dependency nothing needs"
    );
    Ok(())
}

/// What replaces the package may need the same dependency.
#[test]
#[ignore = "needs the Arch container"]
fn making_room_for_a_build_keeps_the_dependencies() -> TestResult {
    reset()?;
    apply(vec![RootAction::InstallPackages {
        packages: packages(&["toolbox-test-a"])?,
    }])?;

    let removed = apply(vec![RootAction::MakeRoom {
        packages: packages(&["toolbox-test-a"])?,
    }])?;

    assert_eq!(removed, [Outcome::Succeeded]);
    assert!(!installed("toolbox-test-a"));
    assert!(installed("toolbox-test-dep"));
    Ok(())
}

#[test]
#[ignore = "needs the Arch container"]
fn orphans_are_found_and_removed() -> TestResult {
    reset()?;
    Command::new("pacman")
        .args(["-S", "--asdeps", "--noconfirm", "toolbox-test-dep"])
        .status()?;
    assert!(installed("toolbox-test-dep"));

    assert_eq!(
        apply_answering(
            vec![RootAction::RemoveOrphans],
            Some(Reply {
                asked: "[Y/n]",
                typed: "y\n",
            }),
        )?,
        [Outcome::Succeeded]
    );
    assert!(!installed("toolbox-test-dep"));

    assert_eq!(
        apply(vec![RootAction::RemoveOrphans])?,
        [Outcome::Skipped],
        "no orphans left"
    );
    Ok(())
}

#[test]
#[ignore = "needs the Arch container"]
fn the_pacman_upgrade_takes_the_newer_version() -> TestResult {
    Command::new("pacman")
        .args([
            "-U",
            "--noconfirm",
            "/srv/toolbox-test-older/toolbox-test-up-1.0-1-any.pkg.tar.zst",
        ])
        .status()?;
    assert_eq!(version("toolbox-test-up"), "toolbox-test-up 1.0-1");

    let upgraded = apply(vec![RootAction::UpgradeSystem {
        upgrader: Upgrader::Pacman,
    }])?;

    assert_eq!(upgraded, [Outcome::Succeeded]);
    assert_eq!(version("toolbox-test-up"), "toolbox-test-up 1.1-1");
    Ok(())
}

#[test]
#[ignore = "needs the Arch container"]
fn a_conflict_answered_no_fails_the_step_and_stops_the_plan() -> TestResult {
    reset()?;
    apply(vec![RootAction::InstallPackages {
        packages: packages(&["toolbox-test-a"])?,
    }])?;

    let output = helper(
        &["apply"],
        &request(
            Mode::Run,
            vec![
                RootAction::InstallPackages {
                    packages: packages(&["toolbox-test-conflict"])?,
                },
                RootAction::CleanPackageCache,
            ],
        )?,
    )?;

    let text = printed(&output)?;

    assert!(!output.status.success());
    assert!(
        text.contains("are in conflict"),
        "pacman's question reaches the console:\n{text}"
    );
    assert!(installed("toolbox-test-a") && !installed("toolbox-test-conflict"));
    Ok(())
}

#[test]
#[ignore = "needs the Arch container"]
fn the_database_lock_is_removed_when_pacman_does_not_run() -> TestResult {
    std::fs::write("/var/lib/pacman/db.lck", "")?;

    assert_eq!(
        apply(vec![RootAction::RemoveDatabaseLock])?,
        [Outcome::Succeeded]
    );
    assert!(!Path::new("/var/lib/pacman/db.lck").exists());
    assert_eq!(
        apply(vec![RootAction::RemoveDatabaseLock])?,
        [Outcome::Skipped],
        "no lock left"
    );
    Ok(())
}

#[test]
#[ignore = "needs the Arch container"]
fn the_chaotic_mirrorlist_is_written_with_a_backup() -> TestResult {
    let target = Path::new("/etc/pacman.d/chaotic-mirrorlist");

    std::fs::write(target, "Server = https://old.example.org/$repo/$arch\n")?;

    let mirrorlist =
        Mirrorlist::new("# ranked\nServer = https://cdn-mirror.chaotic.cx/$repo/$arch\n")?;

    assert_eq!(
        apply(vec![RootAction::InstallMirrorlist { mirrorlist }])?,
        [Outcome::Succeeded]
    );
    assert!(std::fs::read_to_string(target)?.contains("cdn-mirror.chaotic.cx"));
    assert!(
        std::fs::read_to_string("/etc/pacman.d/chaotic-mirrorlist.bak")?
            .contains("old.example.org")
    );
    Ok(())
}

/// garuda-chroot is Garuda's own tool and not in the Arch image: the step
/// fails cleanly instead of hanging on a missing program.
#[test]
#[ignore = "needs the Arch container"]
fn the_chroot_fails_cleanly_without_garuda_chroot() -> TestResult {
    assert!(
        !Path::new("/usr/bin/garuda-chroot").exists(),
        "the image has garuda-chroot now, this test needs one without"
    );

    let outcomes = apply(vec![RootAction::ChrootInstallation])?;

    assert!(failed(&outcomes), "the missing program must fail the step");
    Ok(())
}
