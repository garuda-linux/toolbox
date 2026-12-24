use std::fs;
use std::path::Path;

use tempfile::tempdir;
use toolbox_plan::testing::merge::SUDO_FILES;
use toolbox_plan::{PackageName, UnitName, UnitScope};

use super::{UnitFilesCache, units};
use crate::ProbeError;

fn unit(name: &str) -> UnitName {
    UnitName::new(name).unwrap()
}

fn install(local: &Path, folder: &str, files: &str) {
    let entry = local.join(folder);
    fs::create_dir_all(&entry).unwrap();
    fs::write(entry.join("files"), files).unwrap();
}

#[test]
fn a_list_names_the_units_of_its_package() {
    assert_eq!(
        units(SUDO_FILES),
        (vec![unit("sudo_logsrvd.service")], Vec::new())
    );
}

/// Drop-ins and the links of a target lie in folders of their own. The
/// capture's service becomes a user service here.
#[test]
fn only_a_file_in_the_folder_itself_is_a_unit() {
    let list = SUDO_FILES.replace(
        "usr/lib/systemd/system/sudo_logsrvd.service",
        "usr/lib/systemd/system/sudo.service.d/\n\
         usr/lib/systemd/system/sudo.service.d/10.service\n\
         usr/lib/systemd/user/sudo_logsrvd.service",
    );

    assert_eq!(
        units(&list),
        (Vec::new(), vec![unit("sudo_logsrvd.service")])
    );
}

#[test]
fn the_owners_follow_the_database() {
    let local = tempdir().unwrap();
    let cache = UnitFilesCache::default();
    install(local.path(), "sudo-1.9.17.p2-1", SUDO_FILES);

    let sudo = PackageName::new("sudo").unwrap();
    let logs = unit("sudo_logsrvd.service");
    let read = || cache.read(local.path()).unwrap();

    assert_eq!(read().owner(UnitScope::System, &logs), Some(&sudo));
    assert_eq!(read().owner(UnitScope::System, &logs), Some(&sudo));

    fs::remove_dir_all(local.path().join("sudo-1.9.17.p2-1")).unwrap();
    assert_eq!(read().owner(UnitScope::System, &logs), None);
}

#[test]
fn a_system_without_the_database_has_no_owners() {
    let folder = tempdir().unwrap();

    assert_eq!(
        UnitFilesCache::default().read(&folder.path().join("local")),
        Err(ProbeError::Unavailable)
    );
}
