//! The clean-up of the package cache against the real paccache.

use core::error::Error;
use std::collections::BTreeSet;
use std::fs::{self, Permissions};
use std::os::unix::fs::{PermissionsExt as _, chown};
use std::path::Path;
use std::process::Command;

use toolbox_plan::protocol::Outcome;
use toolbox_plan::{PackageName, RootAction};
use toolbox_system::{MachineSource as _, SystemMachine};

use super::apply;
use super::common::TestResult;

const CACHE: &str = "/var/cache/pacman/pkg";

/// Beside packages of the image, `gimp` is not installed. Real file names,
/// the older versions made up from them.
const FILES: [&str; 11] = [
    "pacman-7.1.0.r9.g54d9411-4-x86_64.pkg.tar.zst",
    "pacman-7.1.0.r9.g54d9411-4-x86_64.pkg.tar.zst.sig",
    "pacman-7.1.0.r10.g54d9411-1-x86_64.pkg.tar.zst",
    "pacman-7.1.0.r10.g54d9411-1-x86_64.pkg.tar.zst.sig",
    "glibc-2.44-3.1-x86_64.pkg.tar.zst",
    "glibc-2.44+r95+ga19add984c22-1-x86_64.pkg.tar.zst",
    "fakeroot-2:1.37.2-1-x86_64.pkg.tar.zst",
    "fakeroot-9.0-1-x86_64.pkg.tar.zst",
    "gimp-3.2.4-1-x86_64.pkg.tar.zst",
    "gimp-3.2.6-2-x86_64.pkg.tar.zst",
    "gone-1.0-1-any.pkg.tar.zst.sig",
];

/// The files `paccache` would delete, with the signatures it takes along.
fn candidates(flags: &str) -> Result<BTreeSet<String>, Box<dyn Error>> {
    let run = Command::new("paccache").args([flags, "-vv"]).output()?;
    assert!(run.status.success(), "{run:?}");

    let printed = String::from_utf8(run.stdout)?;
    let packages = printed.lines().filter(|line| line.starts_with(CACHE));

    Ok(packages
        .flat_map(|path| [path.to_owned(), format!("{path}.sig")])
        .filter(|path| Path::new(path).exists())
        .collect())
}

fn installed() -> Result<BTreeSet<PackageName>, Box<dyn Error>> {
    let run = Command::new("pacman").arg("-Qq").output()?;
    let names = String::from_utf8(run.stdout)?;

    Ok(names
        .lines()
        .map(PackageName::new)
        .collect::<Result<_, _>>()?)
}

/// pacman downloads as this user.
fn alpm() -> Result<u32, Box<dyn Error>> {
    let run = Command::new("id").args(["-u", "alpm"]).output()?;

    Ok(String::from_utf8(run.stdout)?.trim().parse()?)
}

#[test]
#[ignore = "needs the Arch container"]
fn a_clean_up_keeps_the_newest_version_of_installed_packages() -> TestResult {
    let cache = Path::new(CACHE);
    let mut size = 1;

    for file in FILES {
        size *= 2;
        fs::write(cache.join(file), vec![0_u8; size])?;
    }

    let download = cache.join("download-Ab3xY9");
    fs::create_dir_all(&download)?;
    fs::write(download.join("gimp.pkg.tar.zst.part"), "half")?;
    chown(&download, Some(alpm()?), None)?;
    fs::set_permissions(&download, Permissions::from_mode(0o700))?;

    let mut going = candidates("-duk0")?;
    going.extend(candidates("-dk1")?);
    let mut bytes = 0;
    for path in &going {
        bytes += fs::metadata(path)?.len();
    }

    let machine = SystemMachine::system();
    let installed = installed()?;
    assert_eq!(machine.package_cache(&installed), Ok(bytes), "{going:?}");

    assert_eq!(
        apply(vec![RootAction::CleanPackageCache])?,
        [Outcome::Succeeded]
    );

    assert!(!download.exists());

    let left: Vec<&str> = FILES
        .into_iter()
        .filter(|file| cache.join(file).exists())
        .collect();

    assert_eq!(
        left,
        [
            "pacman-7.1.0.r10.g54d9411-1-x86_64.pkg.tar.zst",
            "pacman-7.1.0.r10.g54d9411-1-x86_64.pkg.tar.zst.sig",
            "glibc-2.44+r95+ga19add984c22-1-x86_64.pkg.tar.zst",
            "fakeroot-2:1.37.2-1-x86_64.pkg.tar.zst",
            "gone-1.0-1-any.pkg.tar.zst.sig",
        ]
    );
    assert_eq!(machine.package_cache(&installed), Ok(0));

    for file in left {
        fs::remove_file(cache.join(file))?;
    }

    Ok(())
}
