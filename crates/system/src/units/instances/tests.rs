use std::collections::BTreeSet;
use std::os::unix::fs::symlink;
use std::path::PathBuf;

use toolbox_plan::UnitName;

use super::{dead_links, linked_instances, own_files};

fn unit(name: &str) -> UnitName {
    UnitName::new(name).unwrap()
}

/// The links of an installed system: `getty.target` starts the instance, and
/// `multi-user.target` a plain service.
#[test]
fn an_instance_is_enabled_by_the_link_of_the_unit_that_starts_it() {
    let root = tempfile::tempdir().unwrap();
    for (folder, link) in [
        ("getty.target.wants", "getty@tty1.service"),
        ("multi-user.target.wants", "sshd.service"),
        ("sleep.target.requires", "lock@ada.service"),
        ("getty@tty2.service.d", "own@x.service"),
        ("default.target.wants", "odd@.service"),
    ] {
        let folder = root.path().join(folder);
        std::fs::create_dir_all(&folder).unwrap();
        symlink("/usr/lib/systemd/system/any.service", folder.join(link)).unwrap();
    }

    assert_eq!(
        linked_instances(&[root.path().to_owned()]),
        BTreeSet::from([unit("getty@tty1.service"), unit("lock@ada.service")])
    );
}

#[test]
fn a_link_that_leads_nowhere_is_named_for_its_own_unit_only() {
    let root = tempfile::tempdir().unwrap();
    let wants = root.path().join("default.target.wants");
    std::fs::create_dir_all(&wants).unwrap();
    let file = root.path().join("here.service");
    std::fs::write(&file, "").unwrap();
    symlink(&file, wants.join("here.service")).unwrap();
    symlink(root.path().join("gone.service"), wants.join("gone.service")).unwrap();

    let roots = [root.path().to_owned()];
    assert_eq!(
        dead_links(&roots, |name| name == "gone.service"),
        [wants.join("gone.service")]
    );
    assert_eq!(
        dead_links(&roots, |name| name == "here.service"),
        Vec::<PathBuf>::new()
    );
    assert_eq!(
        dead_links(&roots, |name| name == "other.service"),
        Vec::<PathBuf>::new()
    );
}

#[test]
fn a_link_whose_unit_file_cannot_be_looked_up_is_not_dead() {
    let root = tempfile::tempdir().unwrap();
    let wants = root.path().join("default.target.wants");
    std::fs::create_dir_all(&wants).unwrap();
    symlink("closed", root.path().join("closed")).unwrap();
    symlink(
        root.path().join("closed/own.service"),
        wants.join("own.service"),
    )
    .unwrap();

    assert_eq!(
        dead_links(&[root.path().to_owned()], |_| true),
        Vec::<PathBuf>::new()
    );
}

#[test]
fn a_folder_that_is_not_there_enables_nothing() {
    let gone = PathBuf::from("/toolbox-no-such-folder");

    assert_eq!(linked_instances(&[gone]), BTreeSet::new());
}

/// `systemctl mask` fails where a file lies, and replaces a link of its own.
#[test]
fn only_a_file_of_the_folder_itself_is_the_units_own() {
    let root = tempfile::tempdir().unwrap();
    std::fs::write(root.path().join("backup.service"), "").unwrap();
    std::fs::create_dir_all(root.path().join("sshd.service.d")).unwrap();
    symlink("/dev/null", root.path().join("cups.service")).unwrap();

    assert_eq!(
        own_files(root.path()),
        BTreeSet::from([unit("backup.service")])
    );
}
