use toolbox_cli::output::{Paint, Style};
use toolbox_plan::{UnitName, UnitScope};
use toolbox_state::services::{ActiveState, FileState};

use super::text;
use crate::lists::ServiceRow;

fn bluetooth() -> ServiceRow {
    ServiceRow {
        name: UnitName::new("bluetooth.service").unwrap(),
        active: ActiveState::Active,
        state: "running".to_owned(),
        at_boot: true,
        file_state: FileState::Enabled,
        description: Some(toolbox_text::plain("Bluetooth service")),
    }
}

#[test]
fn a_service_shows_its_state_and_whether_it_starts_at_boot() {
    assert_eq!(
        text(Paint::new(Style::Plain), &bluetooth(), UnitScope::System),
        "bluetooth.service\n\n  \
         description  Bluetooth service\n  \
         state        active (running)\n  \
         at boot      yes\n  \
         service of   the system's\n"
    );
}

#[test]
fn a_user_service_says_it_is_yours() {
    let mut row = bluetooth();
    row.at_boot = false;
    let text = text(Paint::new(Style::Plain), &row, UnitScope::User);

    assert!(text.contains("at boot      no\n"), "{text}");
    assert!(text.contains("service of   yours\n"), "{text}");
}

/// A unit whose file names no description.
#[test]
fn a_service_without_a_description_leaves_the_line_out() {
    let mut row = bluetooth();
    row.description = None;
    let text = text(Paint::new(Style::Plain), &row, UnitScope::System);

    assert!(!text.contains("description"), "{text}");
}

#[test]
fn a_service_without_a_description_has_null_in_json() {
    let mut row = bluetooth();
    row.description = None;

    assert_eq!(
        serde_json::to_value(&row).unwrap()["description"],
        serde_json::Value::Null
    );
}

/// The empty text of a unit nothing describes becomes no description.
#[test]
fn an_empty_description_becomes_none() {
    let unit = toolbox_state::services::UnitInfo {
        name: UnitName::new("sshd.service").unwrap(),
        description: toolbox_text::plain(""),
        active: ActiveState::Inactive,
        sub_state: "dead".to_owned(),
        file_state: FileState::Disabled,
        reload: toolbox_state::services::Reload::Unknown,
    };

    assert_eq!(crate::lists::services(vec![unit])[0].description, None);
}
