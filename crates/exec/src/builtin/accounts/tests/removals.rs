//! What a queued removal finds: the captured accounts, where `ghost` is
//! the user, group or member someone else removed meanwhile.

use std::io;

use toolbox_plan::StepId;

use super::*;
use crate::builtin::accounts::check_user;
use crate::test_support::printed;

#[test]
fn only_an_ordinary_user_may_be_removed() {
    let dir = tempfile::tempdir().unwrap();
    etc(dir.path());

    let (outcome, _) = run(dir.path(), &user_removal("user", HomeFolder::Delete));

    assert_eq!(outcome, Outcome::Succeeded);
    assert_failed(run(dir.path(), &user_removal("root", HomeFolder::Keep)).0);
    assert_failed(run(dir.path(), &user_removal("bin", HomeFolder::Keep)).0);
}

/// Advice to keep the folder would read as if the account could go then.
#[test]
fn a_system_account_is_refused_for_its_id_and_not_for_its_folder() {
    let dir = tempfile::tempdir().unwrap();
    etc(dir.path());

    for name in ["root", "bin"] {
        let (outcome, text) = run(dir.path(), &user_removal(name, HomeFolder::Delete));

        assert_failed(outcome);
        assert!(text.contains("outside 1000 to 60000"), "{text}");
        assert!(!text.contains("keep the folder"), "{text}");
    }
}

#[test]
fn a_user_gone_already_counts_as_removed_and_keeps_the_folder() {
    let dir = tempfile::tempdir().unwrap();
    etc(dir.path());
    fs::create_dir_all(dir.path().join("home/ghost")).unwrap();

    let (outcome, text) = run(dir.path(), &user_removal("ghost", HomeFolder::Keep));

    assert_eq!(outcome, Outcome::Skipped);
    assert_eq!(text, "ghost was removed already\r\n");

    let (with_home, text_with_home) = run(dir.path(), &user_removal("ghost", HomeFolder::Delete));

    assert_eq!(with_home, Outcome::Skipped);
    assert_eq!(
        text_with_home,
        "ghost was removed already. Its home folder /home/ghost is still there and was not deleted\r\n"
    );
    assert!(dir.path().join("home/ghost").is_dir());
}

#[test]
fn a_home_folder_that_is_gone_too_is_not_named_as_left() {
    let dir = tempfile::tempdir().unwrap();
    etc(dir.path());

    let (outcome, text) = run(dir.path(), &user_removal("ghost", HomeFolder::Delete));

    assert_eq!(outcome, Outcome::Skipped);
    assert!(text.contains("There is no /home/ghost to delete"), "{text}");
}

/// A link that leads to itself fails with another error than a missing
/// folder, for root too.
#[test]
fn a_home_that_cannot_be_looked_at_keeps_the_account() {
    let dir = tempfile::tempdir().unwrap();
    etc(dir.path());
    mounted(dir.path(), MOUNTINFO);
    let home = dir.path().join("home/user.guest");
    fs::create_dir_all(dir.path().join("home")).unwrap();
    std::os::unix::fs::symlink(&home, &home).unwrap();

    let (outcome, text) = run(dir.path(), &user_removal("user", HomeFolder::Delete));

    assert_failed(outcome);
    assert!(
        text.contains("/home/user.guest cannot be looked at (Too many levels of symbolic links"),
        "{text}"
    );
}

#[test]
fn a_home_that_is_not_there_does_not_keep_the_account() {
    let dir = tempfile::tempdir().unwrap();
    etc(dir.path());

    let (outcome, _) = run(dir.path(), &user_removal("user", HomeFolder::Delete));

    assert_eq!(outcome, Outcome::Succeeded);
}

/// Changed: `/home` is a file, so nothing below it can be looked at.
#[test]
fn a_left_home_that_cannot_be_looked_at_is_not_called_gone() {
    let dir = tempfile::tempdir().unwrap();
    etc(dir.path());
    fs::write(dir.path().join("home"), "").unwrap();

    let (outcome, text) = run(dir.path(), &user_removal("ghost", HomeFolder::Delete));

    assert_eq!(outcome, Outcome::Skipped);
    assert!(
        text.contains(
            "Whether its home folder /home/ghost is still there is unknown: Not a directory"
        ),
        "{text}"
    );
}

#[test]
fn a_group_gone_already_counts_as_removed() {
    let dir = tempfile::tempdir().unwrap();
    etc(dir.path());

    let (outcome, text) = run(dir.path(), &group_removal("ghost"));

    assert_eq!(outcome, Outcome::Skipped);
    assert_eq!(text, "the group ghost was removed already\r\n");
}

#[test]
fn a_member_who_left_already_counts_as_removed() {
    let dir = tempfile::tempdir().unwrap();
    etc(dir.path());

    assert_eq!(
        run(dir.path(), &membership("guest", "audio")).0,
        Outcome::Succeeded
    );
    assert_eq!(
        run(dir.path(), &membership("user", "user")).0,
        Outcome::Succeeded,
        "the primary group is gpasswd's to refuse"
    );

    for (name, of) in [("user", "audio"), ("ghost", "audio"), ("guest", "ghost")] {
        let (outcome, text) = run(dir.path(), &membership(name, of));

        assert_eq!(outcome, Outcome::Skipped);
        assert_eq!(text, format!("{name} is not in {of} anymore\r\n"));
    }
}

/// A removal of `user` that was asked for while the account had `uid` and
/// the folder `at`.
fn marked(home: HomeFolder, uid: u32, at: &str) -> RootBuiltin {
    RootBuiltin::CheckRemoval(AccountRemoval::User {
        user: user("user"),
        removal: UserRemoval {
            home,
            account: Some(AccountMark {
                uid: UserId::new(uid).unwrap(),
                home: Some(HomeDirectory::new(at).unwrap()),
            }),
        },
    })
}

#[test]
fn a_newer_account_of_the_same_name_stays() {
    let dir = tempfile::tempdir().unwrap();
    etc(dir.path());

    let same = run(
        dir.path(),
        &marked(HomeFolder::Delete, 1000, "/home/user.guest"),
    );

    assert_eq!(same.0, Outcome::Succeeded, "{}", same.1);

    for home in [HomeFolder::Delete, HomeFolder::Keep] {
        let (outcome, text) = run(dir.path(), &marked(home, 1998, "/home/user.guest"));

        assert_failed(outcome);
        assert!(
            text.contains(
                "user has the user id 1000 and had 1998 when you asked for its removal. \
                 This is another account, so it stays"
            ),
            "{text}"
        );
    }
}

/// The file can be read again a moment later, and nothing compared the
/// account with the one the user confirmed.
#[test]
fn an_account_that_could_not_be_compared_stays() {
    let dir = tempfile::tempdir().unwrap();
    etc(dir.path());
    let mut events = Vec::new();

    let outcome = check_user(
        dir.path(),
        StepId::new(1),
        &user("user"),
        HomeFolder::Delete,
        Err(io::Error::other("too many open files")),
        &mut events,
    );

    assert_failed(outcome);
    assert_eq!(
        printed(&events),
        "cannot read /etc/passwd: too many open files\r\n"
    );
}

#[test]
fn a_home_that_moved_is_not_deleted() {
    let dir = tempfile::tempdir().unwrap();
    etc(dir.path());

    let (outcome, text) = run(
        dir.path(),
        &marked(HomeFolder::Delete, 1000, "/home/before"),
    );

    assert_failed(outcome);
    assert!(
        text.contains(
            "the home folder of user changed to /home/user.guest since you asked for its removal"
        ),
        "{text}"
    );
    assert_eq!(
        run(dir.path(), &marked(HomeFolder::Keep, 1000, "/home/before")).0,
        Outcome::Succeeded,
        "the folder is not touched"
    );
}

/// Edit: the captured home folder replaced by ones the app never gives.
#[test]
fn a_home_outside_the_roots_of_homes_is_never_deleted() {
    for home in ["/opt/app", "/", "/home/../etc", ""] {
        let dir = tempfile::tempdir().unwrap();
        etc_with(dir.path(), &PASSWD.replace("/home/user.guest", home));

        let delete = UserRemoval {
            home: HomeFolder::Delete,
            account: Some(AccountMark {
                uid: UserId::new(1000).unwrap(),
                home: None,
            }),
        };

        for removal in [delete.clone(), HomeFolder::Delete.into()] {
            let (outcome, text) = run(dir.path(), &removal_of("user", removal));

            assert_failed(outcome);
            assert!(text.contains(&format!("and user has \"{home}\"")), "{text}");
        }

        let keep = UserRemoval {
            home: HomeFolder::Keep,
            ..delete
        };

        assert_eq!(
            run(dir.path(), &removal_of("user", keep)).0,
            Outcome::Succeeded,
            "the folder is not touched"
        );
    }
}

/// Edit: guest lives in the home of user. userdel would remove the account
/// and then keep the folder.
#[test]
fn an_account_whose_home_holds_another_stays_with_it() {
    let dir = tempfile::tempdir().unwrap();
    let passwd = PASSWD.replace(":/home/guest:", ":/home/user.guest/guest/:");
    assert_ne!(passwd, PASSWD);
    etc_with(dir.path(), &passwd);

    let (outcome, text) = run(
        dir.path(),
        &marked(HomeFolder::Delete, 1000, "/home/user.guest"),
    );

    assert_failed(outcome);
    assert!(
        text.contains("guest has its home folder in /home/user.guest, so user and the folder stay"),
        "{text}"
    );
    assert_eq!(
        run(
            dir.path(),
            &marked(HomeFolder::Keep, 1000, "/home/user.guest")
        )
        .0,
        Outcome::Succeeded
    );
}

/// Edit: guest lives in the home of user, by a link whose own path lies
/// elsewhere.
#[test]
fn a_home_that_holds_another_behind_a_link_stays() {
    let dir = tempfile::tempdir().unwrap();
    let passwd = PASSWD.replace(":/home/guest:", ":/srv/link/guest:");
    assert_ne!(passwd, PASSWD);
    etc_with(dir.path(), &passwd);

    let home = dir.path().join("home/user.guest");
    fs::create_dir_all(home.join("guest")).unwrap();
    fs::create_dir_all(dir.path().join("srv")).unwrap();
    mounted(dir.path(), MOUNTINFO);
    std::os::unix::fs::symlink(&home, dir.path().join("srv/link")).unwrap();

    let removal = marked(HomeFolder::Delete, 1000, "/home/user.guest");
    let (outcome, text) = run(dir.path(), &removal);

    assert_failed(outcome);
    assert!(
        text.contains("guest has its home folder in /home/user.guest"),
        "{text}"
    );

    fs::remove_file(dir.path().join("srv/link")).unwrap();
    fs::create_dir_all(dir.path().join("srv/link/guest")).unwrap();
    assert_eq!(run(dir.path(), &removal).0, Outcome::Succeeded);
}

#[test]
fn a_newer_group_of_the_same_name_stays() {
    let dir = tempfile::tempdir().unwrap();
    etc(dir.path());

    let same = run(dir.path(), &marked_group("guest", Some(1001)));
    assert_eq!(same.0, Outcome::Succeeded, "{}", same.1);

    let (outcome, text) = run(dir.path(), &marked_group("guest", Some(1998)));
    assert_failed(outcome);
    assert!(
        text.contains("guest has another group id, 1001, than when you asked for its removal"),
        "{text}"
    );
}
