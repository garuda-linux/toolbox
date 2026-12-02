use super::{ConfigWord, HomePath, InvalidConfigWord, InvalidHomePath, MAX_WORD_BYTES};
use crate::InvalidPathShape;

#[test]
fn an_overlong_word_is_refused_with_its_limit() {
    assert_eq!(
        ConfigWord::new("x".repeat(MAX_WORD_BYTES + 1)).unwrap_err(),
        InvalidConfigWord::TooLong {
            max: MAX_WORD_BYTES,
        }
    );
}

#[test]
fn a_home_path_refuses_zero_width_and_bidi_characters_by_name() {
    assert_eq!(
        HomePath::new(".config/a\u{200b}b"),
        Err(InvalidHomePath::Shape(InvalidPathShape::InvalidCharacter(
            '\u{200b}'
        )))
    );
    assert_eq!(
        HomePath::new(".config/a\u{202e}b"),
        Err(InvalidHomePath::Shape(InvalidPathShape::InvalidCharacter(
            '\u{202e}'
        )))
    );
}

#[test]
fn a_home_path_refuses_a_nul_byte_by_name() {
    assert_eq!(
        HomePath::new("a\0b"),
        Err(InvalidHomePath::Shape(InvalidPathShape::InvalidCharacter(
            '\0'
        )))
    );
}

#[test]
fn a_home_path_joins_one_plain_name() {
    let folder = HomePath::new(".config/autostart").unwrap();

    assert_eq!(
        folder.join("kwalletd.desktop").unwrap().as_str(),
        ".config/autostart/kwalletd.desktop"
    );

    for name in ["", ".", "..", "a/b", "a\u{200b}b"] {
        folder.join(name).unwrap_err();
    }
}
