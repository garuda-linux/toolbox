use std::path::Path;

use toolbox_core::features::maintenance::Tool;
use toolbox_core::features::maintenance::page::{PageTool, Repair};

use super::{Installed, Programs};

#[test]
fn each_program_is_looked_up_at_its_own_path() {
    let only_chroot = Programs::found(|path| path == Path::new("/usr/bin/garuda-chroot"));

    assert_eq!(
        (only_chroot.installer, only_chroot.chroot),
        (Installed::Missing, Installed::Found)
    );

    let all = Programs::found(|_| true);
    assert_eq!(
        (all.installer, all.chroot),
        (Installed::Found, Installed::Found)
    );
}

#[test]
fn maintenance_sees_its_tools_and_repairs() {
    let found = Programs::found(|path| {
        path == Path::new("/usr/bin/garuda-update") || path == Path::new("/usr/bin/pace")
    });

    assert_eq!(found.garuda_update, Installed::Found);
    let installed: Vec<PageTool> = found
        .tools
        .iter()
        .filter(|row| row.installed)
        .map(|row| row.tool)
        .collect();

    assert_eq!(installed, [PageTool::Program(Tool::EditRepositories)]);

    let available: Vec<Repair> = found
        .repairs
        .iter()
        .filter(|row| row.available)
        .map(|row| row.repair)
        .collect();

    assert_ne!(available, Vec::<Repair>::new());
    assert!(
        available
            .iter()
            .all(|repair| matches!(repair, Repair::Remote(_))),
        "{available:?}"
    );
}
