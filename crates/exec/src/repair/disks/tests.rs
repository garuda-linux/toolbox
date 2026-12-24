use std::path::{Path, PathBuf};

use super::{
    DeviceNodes, DeviceNumber, DiskError, Kind, Links, Mount, Nodes as _, disks, kind, mounts,
    property,
};
use crate::repair::testing::{ESP_TYPE, Machine};

const fn number(major: u32, minor: u32) -> DeviceNumber {
    DeviceNumber { major, minor }
}

fn names(found: &std::collections::BTreeSet<String>) -> Vec<&str> {
    found.iter().map(String::as_str).collect()
}

#[test]
fn a_disk_its_partition_and_a_mapped_device_are_told_apart() {
    let machine = Machine::bare_metal();

    assert_eq!(kind(machine.root(), number(259, 4)).unwrap(), Kind::Disk);
    assert_eq!(
        kind(machine.root(), number(259, 6)).unwrap(),
        Kind::Partition
    );
    assert_eq!(kind(machine.root(), number(253, 0)).unwrap(), Kind::Stacked);
    kind(machine.root(), number(9, 9)).unwrap_err();
}

#[test]
fn a_partition_entry_that_cannot_be_looked_up_is_an_error_not_a_disk() {
    let machine = Machine::bare_metal();
    let folder = machine
        .root()
        .join("sys/dev/block/259:4")
        .canonicalize()
        .unwrap();

    std::os::unix::fs::symlink("partition", folder.join("partition")).unwrap();

    kind(machine.root(), number(259, 4)).unwrap_err();
}

#[test]
fn a_partition_lies_on_its_disk() {
    let machine = Machine::bare_metal();

    assert_eq!(
        names(&disks(machine.root(), number(259, 4)).unwrap()),
        ["nvme1n1"]
    );
    assert_eq!(
        names(&disks(machine.root(), number(259, 6)).unwrap()),
        ["nvme1n1"]
    );
    assert_eq!(
        names(&disks(machine.root(), number(253, 0)).unwrap()),
        ["nvme0n1"]
    );
}

#[test]
fn lvm_on_luks_leads_back_to_the_disk_below() {
    let machine = Machine::lima();
    let root = machine.number("dm-1");

    assert_eq!(kind(machine.root(), root).unwrap(), Kind::Stacked);
    assert_eq!(names(&disks(machine.root(), root).unwrap()), ["vdb"]);
}

/// Each layer of the live ISO is dm-verity on a data and a hash
/// partition of the same loop device.
#[test]
fn the_layers_of_the_live_system_lie_on_its_loop_device() {
    let machine = Machine::live();

    for layer in ["dm-0", "dm-1", "dm-2", "dm-3"] {
        let number = machine.number(layer);

        assert_eq!(kind(machine.root(), number).unwrap(), Kind::Stacked);
        assert_eq!(names(&disks(machine.root(), number).unwrap()), ["loop0"]);
    }

    assert_eq!(
        kind(machine.root(), machine.number("loop0")).unwrap(),
        Kind::Disk
    );
    assert_eq!(
        kind(machine.root(), machine.number("loop0p1")).unwrap(),
        Kind::Partition
    );
}

#[test]
fn udev_s_record_answers_single_properties() {
    let machine = Machine::bare_metal();

    assert_eq!(
        property(machine.root(), number(259, 5), "ID_PART_ENTRY_TYPE").as_deref(),
        Some(ESP_TYPE)
    );
    assert_eq!(
        property(machine.root(), number(259, 3), "ID_FS_TYPE").as_deref(),
        Some("crypto_LUKS")
    );
    assert_eq!(property(machine.root(), number(259, 5), "ID_FS"), None);
    assert_eq!(property(machine.root(), number(259, 4), "ID_FS_TYPE"), None);
    assert_eq!(property(machine.root(), number(9, 9), "ID_FS_TYPE"), None);
}

#[test]
fn a_captured_mount_table_gives_every_source_and_mount_point() {
    let machine = Machine::lima();
    let table = mounts(machine.root()).unwrap();

    assert_eq!(table.len(), 36);
    assert_eq!(
        table.first(),
        Some(&Mount {
            id: 43,
            parent: 1,
            device: number(0, 34),
            inside: PathBuf::from("/@"),
            source: "/dev/vda2".to_owned(),
            point: PathBuf::from("/"),
        })
    );
    assert_eq!(
        table.last(),
        Some(&Mount {
            id: 284,
            parent: 43,
            device: number(253, 1),
            inside: PathBuf::from("/"),
            source: "/dev/mapper/vg0-root".to_owned(),
            point: PathBuf::from("/mnt/fixture"),
        })
    );
}

/// Edit: no capture has a blank in a mount point, so the captured
/// `/mnt/fixture` mount is added again at a point with one, written as
/// the kernel escapes it.
#[test]
fn an_escaped_mount_point_is_unescaped() {
    let mut machine = Machine::lima();

    machine.mount_as(
        "/mnt/fixture",
        "/dev/mapper/vg0-root",
        "/run/media/garuda/My Disk",
    );

    assert_eq!(
        mounts(machine.root()).unwrap().last(),
        Some(&Mount {
            id: 284,
            parent: 43,
            device: number(253, 1),
            inside: PathBuf::from("/"),
            source: "/dev/mapper/vg0-root".to_owned(),
            point: PathBuf::from("/run/media/garuda/My Disk"),
        })
    );
}

/// Edit: a line without the ` - ` separator appended to the captured
/// table of the Garuda install.
#[test]
fn a_broken_line_in_the_mount_table_is_skipped() {
    let dir = tempfile::tempdir().unwrap();
    let captured = include_str!("../fixtures/installed/mountinfo");

    std::fs::create_dir_all(dir.path().join("proc/self")).unwrap();
    std::fs::write(
        dir.path().join("proc/self/mountinfo"),
        format!("{captured}broken line\n"),
    )
    .unwrap();

    let table = mounts(dir.path()).unwrap();

    assert_eq!(table.len(), captured.lines().count());
    assert_eq!(table.first().unwrap().source, "/dev/vda2");
    assert_eq!(table.first().unwrap().point, Path::new("/"));
}

/// Edit: a mount at `/mnt/Ren\xE9` appended to the captured table of the
/// Garuda install, the Latin-1 byte a folder made under a Latin-1 locale
/// keeps. The kernel passes such bytes through unescaped.
#[test]
fn a_mount_point_that_is_no_utf8_keeps_the_table() {
    let dir = tempfile::tempdir().unwrap();
    let captured = include_str!("../fixtures/installed/mountinfo");
    let (before, after) = captured
        .lines()
        .next()
        .unwrap()
        .split_once("/@ / ")
        .unwrap();

    std::fs::create_dir_all(dir.path().join("proc/self")).unwrap();
    std::fs::write(
        dir.path().join("proc/self/mountinfo"),
        [
            captured.as_bytes(),
            before.as_bytes(),
            b"/@ /mnt/Ren\xE9 ",
            after.as_bytes(),
            b"\n",
        ]
        .concat(),
    )
    .unwrap();

    let table = mounts(dir.path()).unwrap();

    assert_eq!(table.len(), captured.lines().count() + 1);
    assert_eq!(table.last().unwrap().point, Path::new("/mnt/Ren\u{fffd}"));
}

#[test]
fn a_file_or_a_missing_path_is_no_block_device() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("disk.img");

    std::fs::write(&file, "not a disk").unwrap();

    for follow in [Links::NoFollow, Links::Follow] {
        assert_eq!(DeviceNodes.block_device(&file, follow), None);
        assert_eq!(DeviceNodes.block_device(dir.path(), follow), None);
        assert_eq!(
            DeviceNodes.block_device(Path::new("/dev/mapper/toolbox-test-absent"), follow),
            None
        );
        assert_eq!(
            DeviceNodes.block_device(Path::new("/dev/null"), follow),
            None
        );
    }
}

/// Edit: ten device-mapper devices stacked on the captured LVM volume,
/// deeper than any real system stacks them.
#[test]
fn a_stack_deeper_than_any_real_one_is_refused() {
    let mut machine = Machine::lima();
    let mut below = "dm-1".to_owned();

    for level in 10..20_u32 {
        machine.mapped(level, &below);
        below = format!("dm-{level}");
    }

    kind(machine.root(), number(253, 19)).unwrap();
    assert!(matches!(
        disks(machine.root(), number(253, 19)),
        Err(DiskError::TooDeep)
    ));
}
