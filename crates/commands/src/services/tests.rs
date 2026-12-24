use toolbox_cli::output::{Paint, Style};
use toolbox_plan::{UnitName, UnitScope};
use toolbox_state::services::{ActiveState, FileState};

use super::{older_file, text};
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
         scope        system\n"
    );
}

#[test]
fn a_user_service_shows_its_scope() {
    let mut row = bluetooth();
    row.at_boot = false;
    let text = text(Paint::new(Style::Plain), &row, UnitScope::User);

    assert!(text.contains("at login     no\n"), "{text}");
    assert!(text.contains("scope        user\n"), "{text}");
}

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
        file: None,
    };

    assert_eq!(crate::lists::services(vec![unit])[0].description, None);
}

/// The page shows Masked in place of the At boot switch.
#[test]
fn a_masked_service_says_masked_at_boot() {
    let mut row = bluetooth();
    row.at_boot = false;
    row.file_state = FileState::Masked;
    let text = text(Paint::new(Style::Plain), &row, UnitScope::System);

    assert!(text.contains("at boot      masked\n"), "{text}");
}

#[test]
fn a_service_masked_at_runtime_says_so() {
    let mut row = bluetooth();
    row.at_boot = false;
    row.file_state = FileState::MaskedRuntime;
    let text = text(Paint::new(Style::Plain), &row, UnitScope::System);

    assert!(text.contains("at boot      masked at runtime\n"), "{text}");
}

#[test]
fn an_older_unit_file_in_use_names_the_way_to_read_the_new_one() {
    let unit = bluetooth().name;

    assert_eq!(
        older_file(&unit, UnitScope::System),
        "the unit file of bluetooth.service changed on disk, and systemd still uses the older one\nread it with: sudo systemctl daemon-reload"
    );
    assert!(older_file(&unit, UnitScope::User).ends_with(": systemctl --user daemon-reload"));
}
