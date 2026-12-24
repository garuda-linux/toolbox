//! The view of pacman's database a download before a removal reads.

use std::path::Path;
use std::{fs, io};

use tempfile::TempDir;
use toolbox_plan::procedure::STAYING_PACKAGES;
use toolbox_plan::protocol::{Mode, Outcome};
use toolbox_plan::{PACMAN_LOCAL, PackageName, RootAction, TargetList};

use super::dependencies::{answering, said};
use super::{request, run};
use crate::apply::download::without;

/// A root whose pacman database has an entry per name.
fn with_installed(entries: &[&str]) -> TempDir {
    let root = tempfile::tempdir().unwrap();
    let local = root.path().join(PACMAN_LOCAL);

    fs::create_dir_all(root.path().join("run")).unwrap();
    fs::create_dir_all(&local).unwrap();
    fs::write(local.join("ALPM_DB_VERSION"), "9\n").unwrap();
    for entry in entries {
        fs::create_dir_all(local.join(entry)).unwrap();
    }

    root
}

/// What the download finds installed when `leaving` goes later.
fn seen(root: &Path, leaving: &[&str]) -> io::Result<Vec<String>> {
    let leaving: Vec<_> = leaving
        .iter()
        .map(|name| PackageName::new(*name).unwrap())
        .collect();

    let mut seen = Vec::new();

    let outcome = without(root, &leaving, || {
        let view = root.join(STAYING_PACKAGES);
        seen = fs::read_dir(view.join("local"))
            .unwrap()
            .map(|entry| entry.unwrap().file_name().into_string().unwrap())
            .collect();
        assert_eq!(
            fs::read_link(view.join("sync")).unwrap(),
            root.join("var/lib/pacman/sync")
        );
        Outcome::Succeeded
    })?;

    assert_eq!(outcome, Outcome::Succeeded);
    seen.sort();
    Ok(seen)
}

#[test]
fn the_view_lacks_what_leaves_and_nothing_else() {
    let root = with_installed(&["old-set-1:2.0-3", "old-set-docs-2.0-3", "shared-1-1"]);

    assert_eq!(
        seen(root.path(), &["old-set", "shared"]).unwrap(),
        ["ALPM_DB_VERSION", "old-set-docs-2.0-3"]
    );
}

#[test]
fn the_view_goes_and_the_database_stays_as_it_was() {
    let root = with_installed(&["shared-1-1"]);
    let left_over = root.path().join(STAYING_PACKAGES).join("local/gone-1-1");
    fs::create_dir_all(left_over).unwrap();

    assert_eq!(
        seen(root.path(), &[]).unwrap(),
        ["ALPM_DB_VERSION", "shared-1-1"],
        "without what a killed helper left"
    );

    assert!(!root.path().join(STAYING_PACKAGES).exists());
    assert!(root.path().join(PACMAN_LOCAL).join("shared-1-1").is_dir());
}

#[test]
fn a_database_that_cannot_be_read_ends_it_before_the_download() {
    let root = tempfile::tempdir().unwrap();
    fs::create_dir_all(root.path().join("run")).unwrap();

    let error = seen(root.path(), &["old-set"]).unwrap_err();

    assert_eq!(error.kind(), io::ErrorKind::NotFound);
}

#[test]
fn a_removal_that_would_take_a_protected_package_downloads_nothing() {
    let target = |name| TargetList::one(PackageName::new(name).unwrap());
    let action = RootAction::DownloadPackages {
        packages: target("new-set"),
        removed: target("old-set"),
    };

    let mut runner = answering(&["old-set", "sudo"]);
    let mut events = Vec::new();

    let ok = run(&request(Mode::Run, vec![action]), &mut runner, &mut events);

    assert!(!ok);
    assert_eq!(
        runner.ran,
        ["query: pacman -Rs --print --print-format '%n' -- old-set"]
    );
    assert!(said(&events, "would also remove the protected sudo"));
}
