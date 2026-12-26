mod ancestors;
mod half_moved;
mod mounted;
mod movable;
mod removals;

use std::fs;
use std::os::unix::fs::PermissionsExt as _;
use std::path::Path;

use toolbox_plan::procedure::{AccountRemoval, RootBuiltin};
use toolbox_plan::protocol::Outcome;
use toolbox_plan::{
    AccountMark, GroupMark, GroupName, HomeDirectory, HomeFolder, UserId, UserName, UserRemoval,
};

use super::account;
use super::groups::group_id;
use crate::test_support::{assert_failed, run_builtin as run};

/// `/etc/passwd` and `/etc/group` of the Lima Garuda image, the user
/// renamed to `user`.
const PASSWD: &str = toolbox_plan::testing::accounts::PASSWD;
const GROUP: &str = toolbox_plan::testing::accounts::GROUP;

/// `/proc/self/mountinfo` of a Garuda install.
const MOUNTINFO: &str = include_str!("../../repair/fixtures/installed/mountinfo");

fn etc(root: &Path) {
    etc_with(root, PASSWD);
}

fn etc_with(root: &Path, passwd: &str) {
    fs::create_dir_all(root.join("etc")).unwrap();
    fs::write(root.join("etc/passwd"), passwd).unwrap();
    fs::write(root.join("etc/group"), GROUP).unwrap();
}

fn mounted(root: &Path, table: &str) {
    fs::create_dir_all(root.join("proc/self")).unwrap();
    fs::write(root.join("proc/self/mountinfo"), table).unwrap();
}

fn user(name: &str) -> UserName {
    UserName::new(name).unwrap()
}

fn group(name: &str) -> GroupName {
    GroupName::new(name).unwrap()
}

fn user_removal(name: &str, home: HomeFolder) -> RootBuiltin {
    removal_of(name, home.into())
}

fn removal_of(name: &str, removal: UserRemoval) -> RootBuiltin {
    RootBuiltin::CheckRemoval(AccountRemoval::User {
        user: user(name),
        removal,
    })
}

fn group_removal(name: &str) -> RootBuiltin {
    marked_group(name, None)
}

fn marked_group(name: &str, gid: Option<u32>) -> RootBuiltin {
    RootBuiltin::CheckRemoval(AccountRemoval::Group {
        group: group(name),
        mark: GroupMark { gid },
    })
}

fn membership(member: &str, name: &str) -> RootBuiltin {
    RootBuiltin::CheckRemoval(AccountRemoval::Membership {
        user: user(member),
        group: group(name),
    })
}

fn uid_of(root: &Path, user: &UserName) -> Option<u32> {
    account(root, user).unwrap().map(|account| account.uid)
}

#[test]
fn ids_come_from_the_third_field() {
    let dir = tempfile::tempdir().unwrap();
    etc(dir.path());

    assert_eq!(uid_of(dir.path(), &user("user")), Some(1000));
    assert_eq!(uid_of(dir.path(), &user("root")), Some(0));
    assert_eq!(uid_of(dir.path(), &user("ghost")), None);
    assert_eq!(group_id(dir.path(), &group("wheel")).unwrap(), Some(998));
    assert_eq!(group_id(dir.path(), &group("use")).unwrap(), None);
}

/// Edit: the user id of `user` replaced by `abc`, as a hand-edited file
/// could have it.
#[test]
fn an_id_that_is_no_number_reads_as_missing() {
    let dir = tempfile::tempdir().unwrap();
    etc_with(
        dir.path(),
        &PASSWD.replace("user:x:1000:1000:", "user:x:abc:1000:"),
    );

    assert_eq!(uid_of(dir.path(), &user("user")), None);
}

/// Edit: the empty full name of `user` replaced by `Ren\xE9`, the Latin-1
/// byte an account made under a Latin-1 locale keeps. The app lists the
/// account, so the helper has to find it as well.
#[test]
fn a_full_name_that_is_no_utf8_keeps_the_account() {
    let dir = tempfile::tempdir().unwrap();
    let (before, after) = PASSWD.split_once("user:x:1000:1000:").unwrap();

    etc(dir.path());
    fs::write(
        dir.path().join("etc/passwd"),
        [
            before.as_bytes(),
            b"user:x:1000:1000:Ren\xE9",
            after.as_bytes(),
        ]
        .concat(),
    )
    .unwrap();

    assert_eq!(uid_of(dir.path(), &user("user")), Some(1000));

    let (outcome, _) = run(dir.path(), &RootBuiltin::RequireOrdinaryUser(user("user")));

    assert_eq!(outcome, Outcome::Succeeded);
}

/// Edit: a second account `toor` with user id 0 appended, the BSD habit of
/// a spare root login.
#[test]
fn every_account_with_user_id_zero_is_refused() {
    let dir = tempfile::tempdir().unwrap();
    etc_with(
        dir.path(),
        &format!("{PASSWD}toor:x:0:0:second root:/root:/usr/bin/bash\n"),
    );

    for name in ["root", "toor"] {
        let (outcome, text) = run(dir.path(), &RootBuiltin::RequireOrdinaryUser(user(name)));

        assert_failed(outcome);
        assert!(text.contains("user id 0"), "{text}");
    }
}

#[test]
fn system_accounts_and_nobody_are_refused() {
    let dir = tempfile::tempdir().unwrap();
    etc(dir.path());

    for (name, id) in [("bin", "1"), ("nobody", "65534")] {
        let (outcome, text) = run(dir.path(), &RootBuiltin::RequireOrdinaryUser(user(name)));

        assert_failed(outcome);
        assert!(text.contains(&format!("user id {id},")), "{text}");
        assert!(text.contains("1000 to 60000"), "{text}");
    }
}

#[test]
fn other_listed_users_pass_and_unknown_ones_fail() {
    let dir = tempfile::tempdir().unwrap();
    etc(dir.path());

    for name in ["user", "guest"] {
        let (outcome, _) = run(dir.path(), &RootBuiltin::RequireOrdinaryUser(user(name)));

        assert_eq!(outcome, Outcome::Succeeded, "{name}");
    }

    let (outcome, text) = run(dir.path(), &RootBuiltin::RequireOrdinaryUser(user("ghost")));

    assert_failed(outcome);
    assert!(text.contains("not listed"), "{text}");
}

#[test]
fn system_groups_stay_and_user_groups_pass() {
    let dir = tempfile::tempdir().unwrap();
    etc(dir.path());

    for name in ["root", "bin", "wheel", "audio", "nobody"] {
        let (outcome, text) = run(dir.path(), &group_removal(name));

        assert_failed(outcome);
        assert!(text.contains("1000 to 60000"), "{text}");
    }

    for name in ["user", "guest"] {
        let (outcome, _) = run(dir.path(), &group_removal(name));

        assert_eq!(outcome, Outcome::Succeeded, "{name}");
    }
}

#[test]
fn missing_account_files_fail_the_guard() {
    let dir = tempfile::tempdir().unwrap();

    assert_failed(run(dir.path(), &RootBuiltin::RequireOrdinaryUser(user("user"))).0);
    assert_failed(run(dir.path(), &group_removal("guest")).0);
    assert_failed(run(dir.path(), &user_removal("user", HomeFolder::Keep)).0);
    assert_failed(run(dir.path(), &membership("user", "wheel")).0);
}

#[test]
fn a_home_move_needs_a_folder_that_does_not_exist_yet() {
    let dir = tempfile::tempdir().unwrap();
    etc(dir.path());
    let free =
        RootBuiltin::RequireFreeHome(user("ada"), HomeDirectory::new("/srv/people/ada").unwrap());

    let taken = RootBuiltin::RequireFreeHome(
        user("ada"),
        HomeDirectory::new("/srv/people/taken").unwrap(),
    );

    fs::create_dir_all(dir.path().join("srv/people/taken")).unwrap();

    assert_eq!(run(dir.path(), &free).0, Outcome::Succeeded);

    let (outcome, text) = run(dir.path(), &taken);

    assert_failed(outcome);
    assert!(text.contains("/srv/people/taken exists already"), "{text}");
}

#[test]
fn a_home_move_without_a_readable_passwd_fails() {
    let dir = tempfile::tempdir().unwrap();
    fs::create_dir_all(dir.path().join("srv")).unwrap();
    let home = RootBuiltin::RequireFreeHome(user("ada"), HomeDirectory::new("/srv/ada").unwrap());

    let (outcome, text) = run(dir.path(), &home);

    assert_failed(outcome);
    assert!(text.contains("cannot read /etc/passwd"), "{text}");
}

/// The sticky bit of `/tmp` keeps others from removing a link, never from
/// placing one before usermod moves the files.
#[test]
fn a_home_move_below_a_folder_everyone_may_write_is_refused() {
    let dir = tempfile::tempdir().unwrap();
    etc(dir.path());
    let home =
        RootBuiltin::RequireFreeHome(user("ada"), HomeDirectory::new("/srv/shared/ada").unwrap());

    let shared = dir.path().join("srv/shared");

    fs::create_dir_all(&shared).unwrap();

    for (mode, refusal) in [
        (0o755, None),
        (0o775, Some("writable for its group")),
        (0o777, Some("writable for everyone")),
        (0o1777, Some("writable for everyone")),
    ] {
        fs::set_permissions(&shared, fs::Permissions::from_mode(mode)).unwrap();

        let (outcome, text) = run(dir.path(), &home);

        match refusal {
            Some(said) => {
                assert_failed(outcome);
                assert!(text.contains(said), "{mode:o}: {text}");
            }
            None => assert_eq!(outcome, Outcome::Succeeded, "{mode:o}: {text}"),
        }
    }
}

/// Edit: the entry of `user` names `home` as its home.
fn etc_with_home(root: &Path, home: &str) {
    let passwd = PASSWD.replace(":/home/user.guest:", &format!(":{home}:"));
    assert!(passwd.contains(&format!(":{home}:")));
    etc_with(root, &passwd);
}

/// usermod names the folder in `/etc/passwd` and then cannot move the old
/// one into itself.
#[test]
fn a_home_never_moves_into_itself() {
    for (now, target, inside) in [
        ("/home/user", "/home/user/sub", true),
        ("/home/user", "/home/user/deep/sub", true),
        ("/home/user/", "/home/user/sub", true),
        ("/home/user", "/home/username", false),
        ("/home/user", "/home/other/user", false),
    ] {
        let dir = tempfile::tempdir().unwrap();
        etc_with_home(dir.path(), now);
        fs::create_dir_all(dir.path().join("home/user")).unwrap();
        fs::create_dir_all(dir.path().join("home/other")).unwrap();
        let home = HomeDirectory::new(target).unwrap();

        let (outcome, text) = run(
            dir.path(),
            &RootBuiltin::RequireFreeHome(user("user"), home),
        );

        if inside {
            assert_failed(outcome);
            assert!(text.contains("inside the home folder of user"), "{text}");
        } else {
            assert_eq!(outcome, Outcome::Succeeded, "{now} {target}: {text}");
        }
    }
}

#[test]
fn a_home_never_moves_into_itself_through_a_link() {
    let dir = tempfile::tempdir().unwrap();
    etc_with_home(dir.path(), "/home/user");
    fs::create_dir_all(dir.path().join("home/user")).unwrap();
    fs::create_dir_all(dir.path().join("srv")).unwrap();
    std::os::unix::fs::symlink("../home/user", dir.path().join("srv/link")).unwrap();
    let home = HomeDirectory::new("/srv/link/sub").unwrap();

    let (outcome, text) = run(
        dir.path(),
        &RootBuiltin::RequireFreeHome(user("user"), home),
    );

    assert_failed(outcome);
    assert!(text.contains("inside the home folder of user"), "{text}");
}

/// The link in the way of the home leads to itself, so nobody can tell
/// where the home lies.
#[test]
fn a_home_that_cannot_be_looked_up_stops_the_move() {
    let dir = tempfile::tempdir().unwrap();
    etc_with_home(dir.path(), "/home/loop/user");
    fs::create_dir_all(dir.path().join("home")).unwrap();
    fs::create_dir_all(dir.path().join("srv")).unwrap();
    std::os::unix::fs::symlink("loop", dir.path().join("home/loop")).unwrap();
    let home = HomeDirectory::new("/srv/new").unwrap();

    let (outcome, text) = run(
        dir.path(),
        &RootBuiltin::RequireFreeHome(user("user"), home),
    );

    assert_failed(outcome);
    assert!(
        text.contains("cannot check whether /srv/new lies inside"),
        "{text}"
    );
}
