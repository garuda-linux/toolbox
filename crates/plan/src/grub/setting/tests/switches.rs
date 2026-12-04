//! The three switches: how the file spells them, and how they go to the
//! helper and into the saved queue, as JSON booleans.

use super::super::{GrubSetting, GrubState};
use crate::Toggle;

#[test]
fn every_spelling_of_no_submenus_counts() {
    let submenus = |value| GrubState::read(&format!("GRUB_DISABLE_SUBMENU={value}\n")).submenus;

    for value in ["y", "yes", "true", "\"y\""] {
        assert_eq!(submenus(value), Toggle::Off);
    }

    for value in ["n", "false", "\"\""] {
        assert_eq!(submenus(value), Toggle::On);
    }
}

#[test]
fn a_switch_keeps_its_boolean_bytes() {
    let cases = [
        (
            GrubSetting::Submenus(Toggle::Off),
            r#"{"key":"submenus","value":false}"#,
        ),
        (
            GrubSetting::SaveDefault(Toggle::On),
            r#"{"key":"save-default","value":true}"#,
        ),
        (
            GrubSetting::OsProber(Toggle::Off),
            r#"{"key":"os-prober","value":false}"#,
        ),
    ];

    for (setting, bytes) in cases {
        assert_eq!(serde_json::to_string(&setting).unwrap(), bytes);
        assert_eq!(serde_json::from_str::<GrubSetting>(bytes).unwrap(), setting);
    }
}
