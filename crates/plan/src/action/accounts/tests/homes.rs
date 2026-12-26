use std::collections::BTreeSet;

use super::{checked, group, new_user, plain, shown, user};
use crate::procedure::{Invocation, RootBuiltin};
use crate::{
    AccountKind, HomeChange, HomeDirectory, HomeFiles, InvalidNewUserError, NewHome, NewUser,
    NewUserParts, RootAction, UserId,
};

fn home(path: &str) -> HomeDirectory {
    HomeDirectory::new(path).unwrap()
}

fn change(path: &str, files: HomeFiles) -> RootAction {
    RootAction::SetHomeFolder {
        user: user("ada"),
        change: HomeChange {
            home: home(path),
            files,
            from: None,
        },
    }
}

#[test]
fn a_new_user_can_get_its_home_at_another_path() {
    let user = checked(NewUserParts {
        home: NewHome::At(home("/srv/people/ada")),
        ..plain()
    });

    assert_eq!(
        shown(&RootAction::CreateUser { user }),
        [
            "check the folders above /srv/people/ada",
            "useradd -m -d /srv/people/ada -- ada"
        ]
    );
}

#[test]
fn a_new_user_without_a_home_is_told_so_to_useradd() {
    let user = checked(NewUserParts {
        home: NewHome::Absent,
        ..plain()
    });

    assert_eq!(
        shown(&RootAction::CreateUser { user }),
        ["useradd -M -- ada"]
    );
}

#[test]
fn a_new_user_can_ask_for_its_user_id() {
    let user = checked(NewUserParts {
        uid: Some(UserId::new(1500).unwrap()),
        ..plain()
    });

    assert_eq!(
        shown(&RootAction::CreateUser { user }),
        ["useradd -m -u 1500 -- ada"]
    );
}

#[test]
fn a_system_account_takes_every_option_in_a_fixed_order() {
    let user = checked(NewUserParts {
        home: NewHome::At(home("/srv/My Service")),
        uid: Some(UserId::new(450).unwrap()),
        kind: AccountKind::Service,
        groups: BTreeSet::from([group("audio")]),
        ..new_user()
    });

    assert_eq!(
        shown(&RootAction::CreateUser { user }),
        [
            "check the folders above /srv/My Service",
            "check that /usr/bin/fish is listed in /etc/shells",
            "useradd -r -m -d '/srv/My Service' -u 450 -c 'Ada Lovelace' -s /usr/bin/fish -G audio -- ada",
        ]
    );
}

#[test]
fn a_system_account_without_a_home() {
    let user = checked(NewUserParts {
        home: NewHome::Absent,
        kind: AccountKind::Service,
        ..plain()
    });

    assert_eq!(
        shown(&RootAction::CreateUser { user }),
        ["useradd -r -M -- ada"]
    );
}

#[test]
fn the_home_of_an_account_changes_with_or_without_its_files() {
    let guard = Invocation::Builtin(RootBuiltin::RequireOrdinaryUser(user("ada")));
    let moved = change("/srv/people/ada", HomeFiles::Move);

    assert_eq!(moved.procedure().first(), Some(&guard));
    assert_eq!(
        shown(&moved),
        [
            "check that ada is an ordinary account (id 1000 to 60000)",
            "check that the files of ada are not in /srv/people/ada yet",
            "check that /srv/people/ada does not exist yet",
            "usermod -d /srv/people/ada -m -- ada  # runs to its end, also after a stop"
        ]
    );
    assert_eq!(
        shown(&change("/home/Ada L", HomeFiles::Leave)),
        [
            "check that ada is an ordinary account (id 1000 to 60000)",
            "usermod -d '/home/Ada L' -- ada"
        ]
    );
}

#[test]
fn a_user_id_outside_the_range_of_its_kind_is_refused_when_decoded() {
    let request = |uid: &str, kind: &str| {
        format!(
            r#"{{"kind":"create-user","user":{{"name":"ada","full_name":"","shell":null,"groups":[],"home":{{"kind":"standard"}},"uid":{uid},"kind":"{kind}"}}}}"#
        )
    };

    serde_json::from_str::<RootAction>(&request("1500", "person")).unwrap();
    serde_json::from_str::<RootAction>(&request("450", "service")).unwrap();
    serde_json::from_str::<RootAction>(&request("null", "service")).unwrap();

    for (uid, kind) in [
        ("450", "person"),
        ("1500", "service"),
        ("0", "person"),
        ("0", "service"),
        ("60001", "person"),
        ("-1", "person"),
        ("\"1500\"", "person"),
        ("1500", "true"),
    ] {
        serde_json::from_str::<RootAction>(&request(uid, kind)).unwrap_err();
    }
}

#[test]
fn home_actions_refuse_bad_paths_and_missing_fields_when_decoded() {
    for line in [
        r#"{"kind":"set-home-folder","user":"ada","change":{"home":"/home/../etc","files":"move"}}"#,
        r#"{"kind":"set-home-folder","user":"ada","change":{"home":"srv","files":"move"}}"#,
        r#"{"kind":"set-home-folder","user":"ada","change":{"home":"-m","files":"leave"}}"#,
        r#"{"kind":"set-home-folder","user":"ada","change":{"home":"/a:b","files":"leave"}}"#,
        r#"{"kind":"set-home-folder","user":"ada","change":{"home":"/srv/ada"}}"#,
        r#"{"kind":"set-home-folder","user":"-d","change":{"home":"/srv/ada","files":"leave"}}"#,
        r#"{"kind":"create-user","user":{"name":"ada","full_name":"","shell":null,"groups":[]}}"#,
        r#"{"kind":"create-user","user":{"name":"ada","full_name":"","shell":null,"groups":[],"home":{"kind":"at","path":"/home/a\nb"},"uid":null,"kind":"person"}}"#,
        r#"{"kind":"create-user","user":{"name":"ada","full_name":"","shell":null,"groups":[],"home":{"kind":"at","path":"../x"},"uid":null,"kind":"person"}}"#,
    ] {
        serde_json::from_str::<RootAction>(line).unwrap_err();
    }

    assert_eq!(
        serde_json::from_str::<RootAction>(
            r#"{"kind":"set-home-folder","user":"ada","change":{"home":"/srv/ada","files":"move"}}"#,
        )
        .unwrap(),
        change("/srv/ada", HomeFiles::Move)
    );
}

#[test]
fn a_user_id_outside_the_range_of_its_kind_makes_no_new_user() {
    let person = UserId::new(1500).unwrap();
    let service = UserId::new(450).unwrap();

    assert_eq!(
        NewUser::new(NewUserParts {
            uid: Some(person),
            kind: AccountKind::Service,
            ..plain()
        }),
        Err(InvalidNewUserError::IdOfAPerson(person))
    );
    assert_eq!(
        NewUser::new(NewUserParts {
            uid: Some(service),
            ..plain()
        }),
        Err(InvalidNewUserError::IdOfTheSystem(service))
    );
    assert_eq!(NewUser::new(plain()).map(NewUserParts::from), Ok(plain()));
}

/// The helper looks at that folder as root, so it is as narrow as a new home.
#[test]
fn the_folder_a_move_starts_from_obeys_the_rules_of_a_home() {
    let line = |from: &str| format!(r#"{{"home":"/srv/ada","files":"move","from":"{from}"}}"#);

    let read = serde_json::from_str::<HomeChange>(&line("/home/ada")).unwrap();
    assert_eq!(read.from, Some(HomeDirectory::new("/home/ada").unwrap()));

    for from in [
        "/etc",
        "/home/../etc",
        "/home",
        "home/ada",
        "/home/a\\nb",
        "",
    ] {
        serde_json::from_str::<HomeChange>(&line(from)).unwrap_err();
    }
}
