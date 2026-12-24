//! Sync databases that are missing, cut or no database at all, which
//! libalpm lists as empty.

use std::fs;

use toolbox_plan::PackageName;
use toolbox_state::packages::Origin;
use toolbox_state::parts::UnreadRepositories;

use super::super::{Libalpm, PackageIndexSource as _, SyncSource as _};
use super::fixture::System;

/// What a login page of a network leaves in place of a database.
const NO_DATABASE: &[u8] = b"<!DOCTYPE html><html><body>Please log in</body></html>";

/// gimp is installed, `core` reads and `extra` offers gimp.
fn synced() -> System {
    let system = System::new(&["core", "extra"]);
    system.install(&["bash", "gimp"]);
    system.sync("core", &["bash"]);
    system.sync("extra", &["gimp", "firefox", "steam"]);
    system
}

fn extra_unread(system: &System) {
    let alpm = Libalpm::with_config(system.config());
    let offered = alpm.offered().unwrap();
    let index = alpm.index().unwrap();
    let gimp = PackageName::new("gimp").unwrap();
    let extra = UnreadRepositories(vec!["extra".to_owned()]);

    assert_eq!(alpm.unread().unwrap(), extra);
    assert_eq!(index.unread, extra);
    assert_eq!(offered.0.len(), 1, "{offered:?}");

    let entry = index.entries.iter().find(|entry| entry.name == gimp);
    assert_eq!(entry.unwrap().origin, Origin::Unread);
    assert_eq!(alpm.details(&gimp).unwrap().unwrap().origin, Origin::Unread);
}

#[test]
fn a_repository_whose_database_is_no_database_is_named() {
    let system = synced();
    system.sync_bytes("extra", NO_DATABASE);
    extra_unread(&system);
}

/// A full disk leaves the first, a failed one the second.
#[test]
fn a_repository_whose_database_was_never_written_is_named() {
    for bytes in [vec![], vec![0; 64 * 1024]] {
        let system = synced();
        system.sync_bytes("extra", &bytes);
        extra_unread(&system);
    }
}

#[test]
fn a_repository_whose_database_is_cut_is_named() {
    let system = synced();
    let whole = fs::read(system.sync_file("extra")).unwrap();
    system.sync_bytes("extra", &whole[..700]);
    extra_unread(&system);
}

/// The folder stays readable, which is no answer to whether pacman reads it.
#[test]
fn a_local_database_without_its_version_does_not_read() {
    let system = synced();
    let alpm = Libalpm::with_config(system.config());
    assert!(alpm.local_reads());

    fs::write(system.local().join("ALPM_DB_VERSION"), "").unwrap();

    assert!(!alpm.local_reads());
}

#[test]
fn a_repository_without_a_database_is_named() {
    let system = synced();
    fs::remove_file(system.sync_file("extra")).unwrap();
    extra_unread(&system);
}

#[test]
fn an_empty_repository_is_read() {
    let system = synced();
    system.sync("extra", &[]);
    let alpm = Libalpm::with_config(system.config());

    assert_eq!(alpm.unread().unwrap(), UnreadRepositories::default());
}

#[test]
fn without_a_readable_database_the_offer_is_a_failure() {
    let system = synced();
    system.sync_bytes("core", NO_DATABASE);
    system.sync_bytes("extra", NO_DATABASE);
    let alpm = Libalpm::with_config(system.config());

    assert!(alpm.offered().unwrap_err().is_failure());
    assert_eq!(alpm.index().unwrap().unread.0, ["core", "extra"]);
}

/// The read is kept until a database changes, also from missing to there.
#[test]
fn a_database_that_comes_back_is_read_again() {
    let system = synced();
    let whole = fs::read(system.sync_file("extra")).unwrap();
    fs::remove_file(system.sync_file("extra")).unwrap();
    let alpm = Libalpm::with_config(system.config());
    assert_eq!(alpm.unread().unwrap().named().as_deref(), Some("extra"));

    system.sync_bytes("extra", &whole);

    assert_eq!(alpm.unread().unwrap().named(), None);
}
