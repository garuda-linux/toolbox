use std::fs;
use std::path::Path;

use toolbox_plan::REPAIR_ROOT;
use toolbox_plan::procedure::InitramfsRoot;

use super::install;
use crate::rebuild::ukis;

fn picked(root: &Path) -> Option<String> {
    ukis(root, InitramfsRoot::System).map(|command| command.to_string())
}

#[test]
fn garudas_script_comes_first_where_both_are_installed() {
    let root = tempfile::tempdir().unwrap();
    install(root.path(), "usr/bin/kernel-install");
    install(root.path(), "usr/lib/garuda/kernel-install-uki");

    assert_eq!(
        picked(root.path()).as_deref(),
        Some("kernel-install-uki add")
    );
}

#[test]
fn kernel_install_builds_them_on_plain_arch() {
    let root = tempfile::tempdir().unwrap();
    install(root.path(), "usr/bin/kernel-install");

    assert_eq!(
        picked(root.path()).as_deref(),
        Some("kernel-install add-all")
    );
}

#[test]
fn nothing_is_picked_without_either() {
    let root = tempfile::tempdir().unwrap();
    fs::create_dir_all(root.path().join("usr/bin/kernel-install")).unwrap();

    assert_eq!(picked(root.path()), None);
}

#[test]
fn a_repair_runs_the_installed_systems_script_through_chroot() {
    let root = tempfile::tempdir().unwrap();
    install(
        root.path(),
        &format!("{REPAIR_ROOT}/usr/lib/garuda/kernel-install-uki"),
    );
    install(root.path(), "usr/bin/kernel-install");

    assert_eq!(
        ukis(root.path(), InitramfsRoot::Repair).map(|command| command.to_string()),
        Some(format!(
            "SYSTEMD_RELAX_ESP_CHECKS=1 chroot /{REPAIR_ROOT} /usr/lib/garuda/kernel-install-uki add"
        ))
    );
}
