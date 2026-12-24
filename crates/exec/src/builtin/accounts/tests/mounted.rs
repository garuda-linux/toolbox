//! A removal with its home folder while something is mounted around it.
//! Edit in every test: guest gets a home below `/srv/own`, and mounts are
//! added to the captured table of the Garuda install, as `mount` adds them.

use core::iter;

use super::*;

/// The ids and the file system of the captured table.
const ROOT_ID: u32 = 44;
const SRV_ID: u32 = 42;
const HOME_ID: u32 = 68;
const BTRFS: &str = "0:36";

struct Added {
    id: u32,
    parent: u32,
    device: &'static str,
    inside: &'static str,
    point: &'static str,
}

/// A bind mount or a subvolume of the captured btrfs, mounted in `/srv`.
const fn in_srv(inside: &'static str, point: &'static str) -> Added {
    Added {
        id: 700,
        parent: SRV_ID,
        device: BTRFS,
        inside,
        point,
    }
}

const fn disk_at(point: &'static str) -> Added {
    Added {
        id: 700,
        parent: HOME_ID,
        device: "254:3",
        inside: "/",
        point,
    }
}

fn removal_with(guest_home: &str, added: &[Added]) -> (Outcome, String) {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    let passwd = PASSWD.replace(":/home/guest:", &format!(":{guest_home}:"));
    assert_ne!(passwd, PASSWD);
    etc_with(root, &passwd);

    fs::create_dir_all(root.join("home/user.guest/in")).unwrap();
    fs::create_dir_all(root.join(guest_home.trim_start_matches('/'))).unwrap();

    let added = added.iter().map(|mount| {
        format!(
            "{} {} {} {} {} rw,noatime shared:164 - btrfs /dev/vda2 rw\n",
            mount.id, mount.parent, mount.device, mount.inside, mount.point
        )
    });

    let table: String = iter::once(MOUNTINFO.to_owned()).chain(added).collect();

    mounted(root, &table);

    run(root, &user_removal("user", HomeFolder::Delete))
}

fn assert_holds_guest(guest_home: &str, added: &[Added]) {
    let (outcome, text) = removal_with(guest_home, added);

    assert_failed(outcome);
    assert!(
        text.contains("guest has its home folder in /home/user.guest, so user and the folder stay"),
        "{text}"
    );
}

fn assert_removable(guest_home: &str, added: &[Added]) {
    let (outcome, text) = removal_with(guest_home, added);

    assert_eq!(outcome, Outcome::Succeeded, "{text}");
}

#[test]
fn a_home_reached_over_a_bind_mount_of_the_folder_stays() {
    assert_holds_guest("/srv/own/in", &[in_srv("/@home/user.guest", "/srv/own")]);
    assert_holds_guest("/srv/own", &[in_srv("/@home/user.guest", "/srv/own")]);
}

/// A nested subvolume that is mounted on its own looks the same.
#[test]
fn a_home_reached_over_a_mount_of_a_folder_inside_stays() {
    assert_holds_guest(
        "/srv/own/in",
        &[in_srv("/@home/user.guest/in", "/srv/own/in")],
    );
}

#[test]
fn a_home_reached_over_a_mount_of_the_folder_above_stays() {
    assert_holds_guest("/srv/own/user.guest/in", &[in_srv("/@home", "/srv/own")]);
}

#[test]
fn a_mount_point_with_a_blank_is_found() {
    assert_holds_guest(
        "/srv/own disk/in",
        &[in_srv("/@home/user.guest", "/srv/own\\040disk")],
    );
}

#[test]
fn a_home_on_another_subvolume_or_file_system_does_not_count() {
    assert_removable("/srv/own/in", &[]);
    assert_removable("/srv/own/in", &[in_srv("/@guests", "/srv/own")]);
    assert_removable("/srv/own/in", &[in_srv("/@home/user.guest2", "/srv/own")]);
    assert_removable(
        "/srv/own/in",
        &[Added {
            device: "254:3",
            ..in_srv("/@home/user.guest", "/srv/own")
        }],
    );
}

#[test]
fn a_later_mount_hides_an_earlier_one() {
    let over = |parent, point| Added {
        id: 701,
        parent,
        device: "254:3",
        inside: "/",
        point,
    };

    assert_removable(
        "/srv/own/in",
        &[
            in_srv("/@home/user.guest", "/srv/own"),
            over(700, "/srv/own"),
        ],
    );
    assert_removable(
        "/srv/own/in",
        &[
            in_srv("/@home/user.guest/in", "/srv/own/in"),
            over(SRV_ID, "/srv/own"),
        ],
    );
}

/// `/home` itself is another disk here, mounted over the captured one.
#[test]
fn the_deleted_folder_is_looked_up_in_its_own_mount() {
    let disk = Added {
        id: 700,
        parent: HOME_ID,
        device: "254:3",
        inside: "/",
        point: "/home",
    };

    let bind = Added {
        id: 701,
        device: "254:3",
        ..in_srv("/user.guest", "/srv/own")
    };

    assert_holds_guest("/srv/own/in", &[disk, bind]);
}

#[test]
fn a_mount_table_that_cannot_be_read_keeps_the_folder() {
    let dir = tempfile::tempdir().unwrap();
    etc(dir.path());
    fs::create_dir_all(dir.path().join("home/user.guest")).unwrap();

    let delete = || run(dir.path(), &user_removal("user", HomeFolder::Delete));

    let (missing, text) = delete();
    assert_failed(missing);
    assert!(
        text.contains("the mount table cannot be read (No such file or directory"),
        "{text}"
    );

    let without_root: String = MOUNTINFO
        .lines()
        .filter(|line| !line.starts_with(&format!("{ROOT_ID} ")))
        .flat_map(|line| [line, "\n"])
        .collect();

    mounted(dir.path(), &without_root);

    let (rootless, why) = delete();
    assert_failed(rootless);
    assert!(why.contains("it does not list /"), "{why}");

    assert_eq!(
        run(dir.path(), &user_removal("user", HomeFolder::Keep)).0,
        Outcome::Succeeded,
        "the folder is not touched"
    );
}

/// userdel walks into the mount, deletes the files there and only then
/// fails on the mount point itself.
#[test]
fn a_folder_with_a_mount_inside_stays() {
    for (device, inside) in [("254:3", "/"), (BTRFS, "/@music")] {
        let (outcome, text) = removal_with(
            "/srv/own",
            &[Added {
                id: 700,
                parent: HOME_ID,
                device,
                inside,
                point: "/home/user.guest/in/my\\040disk",
            }],
        );

        assert_failed(outcome);
        assert!(
            text.contains("/home/user.guest/in/my disk is mounted inside /home/user.guest"),
            "{text}"
        );
    }
}

/// userdel deletes the files there too and fails on the folder.
#[test]
fn a_home_that_is_a_mount_stays() {
    let (outcome, text) = removal_with("/srv/own", &[disk_at("/home/user.guest")]);

    assert_failed(outcome);
    assert!(
        text.contains("/home/user.guest is itself a mount"),
        "{text}"
    );
}

#[test]
fn a_mount_beside_the_home_does_not_count() {
    assert_removable("/srv/own", &[disk_at("/home/user.guest2")]);
}
