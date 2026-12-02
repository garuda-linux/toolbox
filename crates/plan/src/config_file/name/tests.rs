use super::{ConfigFileName, InvalidConfigFileName};
use crate::InvalidPathShape;

#[test]
fn a_plain_name_is_kept() {
    for text in ["fstab", "20-gpu.conf", ".bashrc", "a..b", "schön.conf"] {
        assert_eq!(ConfigFileName::new(text).unwrap().as_str(), text);
    }
}

#[test]
fn a_name_with_a_slash_is_more_than_one_component() {
    for text in ["a/b", "/etc", "a/"] {
        assert_eq!(
            ConfigFileName::new(text),
            Err(InvalidConfigFileName::NotOneComponent(text.to_owned())),
            "{text}"
        );
    }
}

#[test]
fn dot_and_dot_dot_name_no_file() {
    for text in [".", ".."] {
        assert_eq!(
            ConfigFileName::new(text),
            Err(InvalidConfigFileName::NotOneComponent(text.to_owned())),
            "{text}"
        );
    }
}

#[test]
fn an_empty_name_a_nul_and_an_overlong_name_are_refused() {
    assert_eq!(
        ConfigFileName::new(""),
        Err(InvalidConfigFileName::Shape(InvalidPathShape::Empty))
    );
    assert_eq!(
        ConfigFileName::new("a\0b"),
        Err(InvalidConfigFileName::Shape(
            InvalidPathShape::InvalidCharacter('\0')
        ))
    );
    assert_eq!(
        ConfigFileName::new("a".repeat(256)),
        Err(InvalidConfigFileName::Shape(InvalidPathShape::TooLong {
            max: 255
        }))
    );
    ConfigFileName::new("a".repeat(255)).unwrap();
}

#[test]
fn the_name_reads_back_through_serde() {
    let name = ConfigFileName::new("nvidia.conf").unwrap();
    let json = serde_json::to_string(&name).unwrap();

    assert_eq!(json, "\"nvidia.conf\"");
    assert_eq!(serde_json::from_str::<ConfigFileName>(&json).unwrap(), name);
    serde_json::from_str::<ConfigFileName>("\"..\"").unwrap_err();
}
