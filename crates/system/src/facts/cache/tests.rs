use std::collections::BTreeSet;
use std::fs;

use toolbox_plan::PackageName;

use super::{Cached, Group, cached, freed};
use crate::error::ProbeError;

/// Files of the core and extra repositories, as their databases name them.
const FILES: [(&str, &str, &str); 5] = [
    (
        "iptables-legacy-1:1.8.13-1-x86_64.pkg.tar.zst",
        "iptables-legacy",
        "1:1.8.13-1",
    ),
    (
        "gcc-libs-16.2.1+r23+gd564253eb6c8-1-x86_64.pkg.tar.zst",
        "gcc-libs",
        "16.2.1+r23+gd564253eb6c8-1",
    ),
    (
        "pacman-7.1.0.r9.g54d9411-4-x86_64.pkg.tar.zst",
        "pacman",
        "7.1.0.r9.g54d9411-4",
    ),
    (
        "cl-babel-0.5.0.r20.gf892d05-3-x86_64.pkg.tar.zst",
        "cl-babel",
        "0.5.0.r20.gf892d05-3",
    ),
    ("grub-2:2.16-1-x86_64.pkg.tar.zst", "grub", "2:2.16-1"),
];

fn installed(names: &[&str]) -> BTreeSet<PackageName> {
    names
        .iter()
        .map(|name| PackageName::new(*name).unwrap())
        .collect()
}

/// The bytes freed in a cache of `files`, each as large as its number says.
fn freed_in(files: &[(&str, usize)], names: &[&str]) -> u64 {
    let folder = tempfile::tempdir().unwrap();

    for (file, size) in files {
        fs::write(folder.path().join(file), vec![0_u8; *size]).unwrap();
    }

    freed(folder.path(), &installed(names)).unwrap()
}

#[test]
fn a_file_name_is_split_into_name_version_and_architecture() {
    for (file, name, version) in FILES {
        assert_eq!(
            cached(file),
            Some(Cached {
                group: Group {
                    name,
                    arch: "x86_64"
                },
                version,
            }),
            "{file}"
        );
    }
}

/// `linux-zen` rebuilds a package without a new source as `-1.1`. Made up
/// from a real name, as no dotted release was in the databases.
#[test]
fn a_dotted_release_belongs_to_the_version() {
    let version = cached("grub-2:2.16-3.1-x86_64.pkg.tar.zst").map(|file| file.version);

    assert_eq!(version, Some("2:2.16-3.1"));
}

#[test]
fn every_version_of_a_package_that_is_not_installed_goes() {
    let files = [
        ("gimp-3.2.4-1-x86_64.pkg.tar.zst", 100),
        ("gimp-3.2.6-2-x86_64.pkg.tar.zst", 300),
        ("gimp-3.2.6-2-x86_64.pkg.tar.zst.sig", 20),
    ];

    assert_eq!(freed_in(&files, &["gimp-help"]), 420);
}

/// Sorted as text the epoch, the tenth and the dotted release come first.
#[test]
fn the_newest_version_of_an_installed_package_stays() {
    let pairs = [
        ("grub-2.12-9-x86_64", "grub-1:2.06-1-x86_64", "grub"),
        ("vim-9.9-1-x86_64", "vim-9.10-1-x86_64", "vim"),
        ("vim-9.1-3-x86_64", "vim-9.1-3.1-x86_64", "vim"),
        (
            "glibc-2.44-1-x86_64",
            "glibc-2.44+r95+ga19add984c22-1-x86_64",
            "glibc",
        ),
        (
            "gpm-1.20.7.r9.gaaaaaaa-1-x86_64",
            "gpm-1.20.7.r38.ge82d1a6-1-x86_64",
            "gpm",
        ),
    ];

    for (old, new, name) in pairs {
        let old = format!("{old}.pkg.tar.zst");
        let new = format!("{new}.pkg.tar.zst");
        let old_signature = format!("{old}.sig");
        let new_signature = format!("{new}.sig");
        let files = [
            (new.as_str(), 3000),
            (old.as_str(), 200),
            (new_signature.as_str(), 40),
            (old_signature.as_str(), 5),
        ];

        assert_eq!(freed_in(&files, &[name]), 205, "{old}");
    }
}

#[test]
fn one_version_stays_for_each_architecture() {
    let files = [
        ("wine-10.1-1-x86_64.pkg.tar.zst", 100),
        ("wine-10.0-1-any.pkg.tar.zst", 200),
    ];

    assert_eq!(freed_in(&files, &["wine"]), 0);
}

#[test]
fn what_is_no_package_does_not_count() {
    let files = [
        ("notes.txt", 7000),
        ("gone-1.0-1-any.pkg.tar.zst.sig", 7000),
        ("short-1.pkg.tar.zst", 7000),
        ("-1.0-1-any.pkg.tar.zst", 7000),
    ];

    assert_eq!(freed_in(&files, &[]), 0);
}

#[test]
fn a_missing_folder_is_unavailable() {
    let folder = tempfile::tempdir().unwrap();

    assert_eq!(
        freed(&folder.path().join("pkg"), &installed(&[])),
        Err(ProbeError::Unavailable)
    );
}
