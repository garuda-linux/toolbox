use super::{InvalidPathShapeError, PathShape, check_parts};
use crate::{
    ConfigFilePath, EditCopy, HomePath, InvalidConfigFileNameError, InvalidConfigFilePathError,
    InvalidEditCopyError, InvalidHomePathError, InvalidShellPathError, ShellPath,
};

const SHAPE: PathShape = PathShape::new(16).refusing(|character| character == ':');

#[test]
fn the_text_rules_come_in_order() {
    assert_eq!(SHAPE.check_text(""), Err(InvalidPathShapeError::Empty));
    assert_eq!(
        SHAPE.check_text(&"a\u{1b}".repeat(9)),
        Err(InvalidPathShapeError::TooLong { max: 16 })
    );
    assert_eq!(
        SHAPE.check_text("a\u{200b}b:"),
        Err(InvalidPathShapeError::InvalidCharacter('\u{200b}'))
    );
    assert_eq!(
        SHAPE.check_text("a:b"),
        Err(InvalidPathShapeError::InvalidCharacter(':'))
    );
    assert_eq!(SHAPE.check_text("/usr/bin"), Ok(()));
}

#[test]
fn parts_are_plain_with_or_without_a_root() {
    assert_eq!(check_parts("/a/b".to_owned()), Ok("/a/b".to_owned()));
    assert_eq!(check_parts("a/b".to_owned()), Ok("a/b".to_owned()));

    for path in ["/a//b", "/a/./b", "a/../b", "a/", "/"] {
        assert_eq!(
            check_parts(path.to_owned()),
            Err(InvalidPathShapeError::InvalidComponent(path.to_owned())),
            "{path}"
        );
    }
}

/// The config file path refused control characters and anything outside
/// ASCII, but quoted a relative path before it looked at the characters.
/// It shares the hidden check now, so a zero-width character in a relative
/// path is named instead of quoted.
#[test]
fn a_config_path_names_a_hidden_character_before_it_quotes_the_path() {
    assert_eq!(
        ConfigFilePath::new("etc/a\u{200b}b"),
        Err(InvalidConfigFilePathError::Shape(
            InvalidPathShapeError::InvalidCharacter('\u{200b}')
        ))
    );
}

/// Only the config file path limited a part to Linux's `NAME_MAX` before.
#[test]
fn every_path_refuses_a_part_longer_than_a_file_name() {
    let long = "a".repeat(256);

    HomePath::new(format!(".config/{long}")).unwrap_err();
    ShellPath::new(format!("/usr/{long}")).unwrap_err();
    EditCopy::new(format!("/run/user/1000/garuda-toolbox/edit/{long}")).unwrap_err();
    HomePath::new(format!(".config/{}", "a".repeat(255))).unwrap();
}

/// The wrappers already print the shape's words, so a report that walks
/// the causes must not find it again.
#[test]
fn a_wrapped_shape_is_printed_once_and_is_no_source() {
    use core::error::Error;

    let shape = || InvalidPathShapeError::InvalidCharacter(':');
    let wrapped: [Box<dyn Error>; 5] = [
        Box::new(InvalidConfigFilePathError::from(shape())),
        Box::new(InvalidConfigFileNameError::from(shape())),
        Box::new(InvalidEditCopyError::from(shape())),
        Box::new(InvalidShellPathError::from(shape())),
        Box::new(InvalidHomePathError::from(shape())),
    ];

    for error in wrapped {
        assert!(error.to_string().ends_with("contains `:`"), "{error}");
        assert!(error.source().is_none(), "{error}");
    }
}
