use std::collections::BTreeSet;

use toolbox_plan::{AccountKind, NewHome, UserId};

use super::super::{InputProblem, NewAccount, home, new_account, user_id};
use super::snapshot;
use crate::features::RefusalText;

fn account<'fields>(
    home: &'fields str,
    uid: &'fields str,
    no_home: bool,
    kind: AccountKind,
) -> NewAccount<'fields> {
    NewAccount {
        name: "grace",
        full_name: "",
        shell: "",
        groups: Some(BTreeSet::new()),
        home,
        no_home,
        uid,
        kind,
    }
}

#[test]
fn a_typed_user_id_is_a_number_in_range_or_blank() {
    assert_eq!(user_id(""), Ok(None));
    assert_eq!(user_id("  "), Ok(None));
    assert_eq!(
        user_id(" 1500 ").map(|uid| uid.map(UserId::get)),
        Ok(Some(1500))
    );

    for text in [
        "0",
        "-1",
        "60001",
        "1e3",
        "1000.0",
        "abc",
        "99999999999",
        "+5x",
    ] {
        assert_eq!(user_id(text), Err(InputProblem::UidInvalid), "{text}");
    }
}

#[test]
fn a_typed_home_folder_gets_the_code_of_its_rule() {
    assert_eq!(
        home("/srv/grace").map(|path| path.to_string()),
        Ok("/srv/grace".to_owned())
    );

    for (text, code) in [
        ("", "home-empty"),
        ("srv/grace", "home-not-absolute"),
        ("/srv/../etc", "home-invalid-component"),
        ("/srv/grace/", "home-invalid-component"),
        ("/srv/a:b", "home-invalid-character"),
        ("/srv/grace ", "home-outer-blank"),
        ("/tmp/grace", "home-outside-roots"),
    ] {
        assert_eq!(
            home(text).err().map(RefusalText::code),
            Some(code),
            "{text}"
        );
    }
}

#[test]
fn the_fields_place_the_account_where_the_dialog_says() {
    let snapshot = snapshot();
    let plain = new_account(&account("", "", false, AccountKind::Person), &snapshot).unwrap();

    assert_eq!(plain.parts().home, NewHome::Standard);
    assert_eq!(plain.parts().uid, None);
    assert_eq!(plain.parts().kind, AccountKind::Person);

    let placed = new_account(
        &account("/srv/grace", "1500", false, AccountKind::Person),
        &snapshot,
    )
    .unwrap();

    assert_eq!(
        placed.parts().home,
        NewHome::At(home("/srv/grace").unwrap())
    );
    assert_eq!(placed.parts().uid.map(UserId::get), Some(1500));

    let service = new_account(
        &account("/srv/ignored", "450", true, AccountKind::Service),
        &snapshot,
    )
    .unwrap();

    assert_eq!(service.parts().home, NewHome::Absent);
    assert_eq!(service.parts().kind, AccountKind::Service);
}

#[test]
fn the_fields_refuse_bad_placements_with_a_code() {
    let snapshot = snapshot();

    for (fields, code) in [
        (
            account("srv", "", false, AccountKind::Person),
            "home-not-absolute",
        ),
        (
            account("/home/../root", "", false, AccountKind::Person),
            "home-invalid-component",
        ),
        (
            account("/home/ada", "", false, AccountKind::Person),
            "home-taken",
        ),
        (
            account("", "abc", false, AccountKind::Person),
            "uid-invalid",
        ),
        (account("", "0", false, AccountKind::Person), "uid-invalid"),
        (
            account("", "1000", false, AccountKind::Person),
            "uid-in-use",
        ),
        (
            account("", "450", false, AccountKind::Person),
            "uid-out-of-range",
        ),
        (
            account("", "1500", false, AccountKind::Service),
            "uid-out-of-range",
        ),
    ] {
        assert_eq!(
            new_account(&fields, &snapshot).err().map(RefusalText::code),
            Some(code)
        );
    }
}
