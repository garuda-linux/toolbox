use super::{AccountMark, GroupMark, HomeFolder, UserRemoval};
use crate::{HomeDirectory, UserId};

#[test]
fn a_removal_without_a_mark_says_so() {
    let text = r#"{"home":"delete","account":null}"#;
    let removal: UserRemoval = serde_json::from_str(text).unwrap();

    assert_eq!(removal, HomeFolder::Delete.into());
    assert_eq!(serde_json::to_string(&removal).unwrap(), text);
}

#[test]
fn a_marked_removal_survives_its_text() {
    let removal = UserRemoval {
        home: HomeFolder::Keep,
        account: Some(AccountMark {
            uid: UserId::new(1001).unwrap(),
            home: Some(HomeDirectory::new("/home/ada").unwrap()),
        }),
    };

    let text = serde_json::to_string(&removal).unwrap();

    assert_eq!(
        text,
        r#"{"home":"keep","account":{"uid":1001,"home":"/home/ada"}}"#
    );
    assert_eq!(serde_json::from_str::<UserRemoval>(&text).unwrap(), removal);
}

#[test]
fn a_bad_or_missing_mark_or_an_unknown_field_is_refused() {
    for text in [
        r#"{"home":"keep","account":{"uid":0,"home":null}}"#,
        r#"{"home":"keep","account":{"uid":1001,"home":"/etc"}}"#,
        r#"{"home":"keep","account":{"uid":1001,"home":null},"force":true}"#,
        r#"{"home":"keep"}"#,
        r#""keep""#,
    ] {
        assert!(serde_json::from_str::<UserRemoval>(text).is_err(), "{text}");
    }
}

#[test]
fn a_group_mark_is_its_id_and_null_without_one() {
    for (text, gid) in [("null", None), ("1001", Some(1001))] {
        let mark: GroupMark = serde_json::from_str(text).unwrap();

        assert_eq!(mark, GroupMark { gid });
        assert_eq!(serde_json::to_string(&mark).unwrap(), text);
    }
}
