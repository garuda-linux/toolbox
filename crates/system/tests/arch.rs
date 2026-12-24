//! The status and package probes against the Arch test image
//! (`ci/arch/Containerfile`): real checkupdates, pacdiff, pacman.log and
//! libalpm databases. They are ignored elsewhere. Run them with
//! `scripts/arch-it.sh -p toolbox-system --test arch`.
//!
//! The image has `toolbox-test-up` 1.0 installed and its local repository
//! offers 1.1. pacman-contrib and fakeroot (base-devel) are installed, paru
//! and garuda-health are not.

use core::error::Error;
use std::fs;
use std::io::Write as _;
use std::process::Command;

use jiff::{SignedDuration, Timestamp};
use toolbox_plan::PackageName;
use toolbox_system::{
    AppIconSource as _, AppStreamIcons, AurUpdateSource as _, Checkupdates, Dkms, EtcLocales,
    KernelSource as _, Libalpm, LocaleSource as _, MergeSource as _, Pacdiff, PackageSource as _,
    PacmanLog, Paru, PendingUpdate, ProbeError, StatusSources, SyncSource as _, SystemKernels,
    UpdateLogSource as _, UpdateSource as _, probe_status,
};

const PACMAN_LOG: &str = "/var/log/pacman.log";

type TestResult = Result<(), Box<dyn Error>>;

/// Output goes to stderr, which `cargo test` shows when the test fails.
fn show(program: &str, args: &[&str]) -> TestResult {
    let mut stderr = std::io::stderr();

    match Command::new(program).args(args).output() {
        Ok(output) => writeln!(
            stderr,
            "{program} {}: {}\nstdout:\n{}\nstderr:\n{}",
            args.join(" "),
            output.status,
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        )?,
        Err(error) => writeln!(stderr, "{program}: {error}")?,
    }

    Ok(())
}

fn show_log_tail() -> TestResult {
    let log = fs::read(PACMAN_LOG)?;
    let text = String::from_utf8_lossy(&log);
    let lines: Vec<&str> = text.lines().collect();
    let tail = lines
        .get(lines.len().saturating_sub(15)..)
        .unwrap_or_default();

    writeln!(
        std::io::stderr(),
        "tail of {PACMAN_LOG}:\n{}",
        tail.join("\n")
    )?;
    Ok(())
}

/// checkupdates syncs a copy of the test repository's database into
/// `/tmp/checkup-db-0` under fakeroot. As root that works the same: the
/// script (pacman-contrib 1.13.1) has no root check.
#[test]
#[ignore = "needs the Arch container"]
fn checkupdates_reports_the_test_package() -> TestResult {
    let result = Checkupdates::new().pending();
    let expected = PendingUpdate {
        name: PackageName::new("toolbox-test-up")?,
        from: toolbox_text::plain("1.0-1"),
        to: toolbox_text::plain("1.1-1"),
    };

    if result != Ok(vec![expected.clone()]) {
        show("checkupdates", &["--nocolor"])?;
        show("pacman", &["-Q", "toolbox-test-up"])?;
    }

    assert_eq!(result, Ok(vec![expected]));
    Ok(())
}

/// `install-deps.sh` of the image runs `pacman -Syu`, so the log holds a
/// full system upgrade. The `pacman -U` of `toolbox-test-up` after it is
/// none, and it writes to the log later.
#[test]
#[ignore = "needs the Arch container"]
fn pacman_log_has_a_full_system_upgrade() -> TestResult {
    let now = Timestamp::now();
    let result = PacmanLog::system().last_update();
    let written = Timestamp::try_from(fs::metadata(PACMAN_LOG)?.modified()?)?;

    let Ok(Some(last)) = result else {
        show_log_tail()?;
        return Err(format!("no full system upgrade in {PACMAN_LOG}").into());
    };

    if last > written || last > now {
        show_log_tail()?;
    }

    assert!(
        last <= written,
        "the last upgrade should come before the log's last write"
    );
    assert!(last <= now, "the last upgrade lies in the future");

    // The row building for the Kernels page lives in toolbox-core (which
    // this crate must not link). The age note only tells whose image is
    // old, so it counts fourteen days here itself.
    if now.duration_since(last) > SignedDuration::from_hours(14 * 24) {
        writeln!(
            std::io::stderr(),
            "note: the image is older than two weeks, rebuild it for fresh logs"
        )?;
    }

    Ok(())
}

/// The image has no merges waiting, but pacdiff must run and answer.
#[test]
#[ignore = "needs the Arch container"]
fn pacdiff_lists_waiting_files() -> TestResult {
    let result = Pacdiff::new().waiting();

    if result.is_err() {
        show("pacdiff", &["-o"])?;
    }

    let files = result?;

    assert!(
        files.iter().all(|file| file.is_absolute() && file.exists()),
        "pacdiff listed a path that does not exist"
    );
    Ok(())
}

/// libalpm reads the image's local database with the test package the
/// image build installed. Other tests may install more, so only that one
/// is checked.
#[test]
#[ignore = "needs the Arch container"]
fn libalpm_lists_the_installed_test_package() -> TestResult {
    let installed = Libalpm::system().installed()?;

    if !installed.0.contains(&PackageName::new("toolbox-test-up")?) {
        show("pacman", &["-Qq"])?;
    }

    assert!(installed.0.contains(&PackageName::new("toolbox-test-up")?));
    Ok(())
}

/// The image's `pacman.conf` knows only the test repository, synced by
/// `setup.sh`, so libalpm offers exactly its packages.
#[test]
#[ignore = "needs the Arch container"]
fn libalpm_offers_the_test_repository() -> TestResult {
    let offered = Libalpm::system().offered()?;
    let expected: Vec<PackageName> = [
        "chaotic-mirrorlist",
        "linux-toolbox-test",
        "linux-toolbox-test-headers",
        "toolbox-test-a",
        "toolbox-test-bundle",
        "toolbox-test-conflict",
        "toolbox-test-dep",
        "toolbox-test-desk",
        "toolbox-test-on-protected",
        "toolbox-test-sound",
        "toolbox-test-swap",
        "toolbox-test-up",
    ]
    .into_iter()
    .map(PackageName::new)
    .collect::<Result<_, _>>()?;

    if offered.0.iter().ne(expected.iter()) {
        show("pacman", &["-Sl"])?;
    }

    assert_eq!(offered.0.into_iter().collect::<Vec<_>>(), expected);
    Ok(())
}

/// paru is not in the image. As root it would be refused anyway.
#[test]
#[ignore = "needs the Arch container"]
fn paru_is_unavailable() {
    assert_eq!(Paru::new().pending_aur(), Err(ProbeError::Unavailable));
}

/// All probes together, as the app runs them. garuda-health is not in
/// the image (and the container root is an overlay, which reads as the
/// live ISO), so health is unavailable.
#[test]
#[ignore = "needs the Arch container"]
fn probe_status_fills_every_card() {
    let status = probe_status(&StatusSources::system());

    assert_eq!(status.aur_updates, Err(ProbeError::Unavailable));
    assert_eq!(status.health, Err(ProbeError::Unavailable));

    for (card, failure) in [
        ("updates", status.updates.as_ref().err()),
        ("merges", status.merges.as_ref().err()),
        ("last update", status.last_update.as_ref().err()),
    ] {
        assert_eq!(failure, None, "{card} failed");
    }
}

/// Arch's own icon cache (`archlinux-appstream-data`) is in the image, so
/// the folder layout and file naming the lookup assumes are checked against
/// the real thing.
#[test]
#[ignore = "needs the Arch container"]
fn appstream_icons_are_found_for_well_known_apps() -> TestResult {
    let icons = AppStreamIcons::system();

    for package in ["firefox", "vlc", "gimp"] {
        let Some(icon) = icons.icon_file(package) else {
            show(
                "sh",
                &["-c", "ls /usr/share/swcatalog/icons/*/64x64 | head -40"],
            )?;
            return Err(format!("no icon for {package}").into());
        };

        assert!(icon.is_file(), "{} is listed but missing", icon.display());
    }

    Ok(())
}

/// The test repository offers `linux-toolbox-test` with its headers.
/// Pairing them is toolbox-core logic, which this crate must not link, so
/// the test checks what libalpm delivers for the pair itself.
#[test]
#[ignore = "needs the Arch container"]
fn libalpm_lists_the_test_kernel_with_its_repository() -> TestResult {
    let packages = Libalpm::system().linux_packages()?;
    let offered = |name: &str| {
        packages
            .sync
            .iter()
            .find(|package| package.name.as_str() == name)
            .ok_or_else(|| format!("{name} is not offered"))
    };

    let kernel = offered("linux-toolbox-test")?;
    let headers = offered("linux-toolbox-test-headers")?;
    let description = "Garuda Toolbox integration test package";

    assert_eq!(kernel.repo, "toolbox-test");
    assert_eq!(kernel.version, "1.0-1");
    assert_eq!(kernel.description, description);
    assert_eq!(headers.repo, "toolbox-test");
    assert_eq!(headers.version, "1.0-1");
    assert!(
        packages
            .local
            .iter()
            .all(|package| { package.name != kernel.name && package.name != headers.name }),
        "the test kernel is not installed"
    );
    Ok(())
}

/// The container shares the host's kernel, whose modules are not in the
/// image: the release is known, its package is not.
#[test]
#[ignore = "needs the Arch container"]
fn the_running_kernel_has_a_release() -> TestResult {
    let running = SystemKernels::system().running()?;

    assert_ne!(running.release.as_str(), "");
    assert_eq!(
        running.release.as_str(),
        fs::read_to_string("/proc/sys/kernel/osrelease")?.trim()
    );
    Ok(())
}

#[test]
#[ignore = "needs the Arch container"]
fn dkms_is_unavailable() {
    assert_eq!(Dkms::system().status(), Err(ProbeError::Unavailable));
}

/// glibc's own list, which the official image drops and
/// `ci/arch/install-deps.sh` brings back: the Languages page reads it.
#[test]
#[ignore = "needs the Arch container"]
fn the_supported_locales_are_read_from_glibc() -> TestResult {
    let supported = EtcLocales::system()
        .supported()
        .map_err(|error| format!("/usr/share/i18n/SUPPORTED: {error}"))?;

    let names: Vec<String> = supported
        .0
        .iter()
        .map(|entry| entry.locale.to_string())
        .collect();

    assert!(names.len() > 100, "only {} locales", names.len());
    assert!(names.iter().any(|name| name == "de_DE.UTF-8"));
    assert!(names.iter().any(|name| name == "sr_RS@latin"));
    Ok(())
}

/// The sources glibc builds its locales from name each locale's language
/// and territory: the Languages page shows and searches them.
#[test]
#[ignore = "needs the Arch container"]
fn the_locales_are_named_by_the_sources_of_glibc() -> TestResult {
    let names = EtcLocales::system().names();
    let german = names
        .0
        .get("de_DE")
        .ok_or("/usr/share/i18n/locales/de_DE names no language")?;

    assert_eq!(
        (german.language.as_str(), german.territory.as_str()),
        ("German", "Germany")
    );
    assert!(names.0.len() > 100, "only {} names", names.0.len());
    assert!(names.0.contains_key("sr_RS@latin"));
    assert!(
        names
            .0
            .values()
            .all(|name| !name.language.contains("<U") && !name.language.contains('"')),
        "a name was not decoded"
    );
    Ok(())
}
