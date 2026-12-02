use toolbox_cli::output::{Paint, Style};
use toolbox_core::features::services::{ActiveState, FileState};
use toolbox_plan::{UnitName, UnitScope};

use super::text;
use crate::lists::ServiceRow;

fn bluetooth() -> ServiceRow {
    ServiceRow {
        name: UnitName::new("bluetooth.service").unwrap(),
        active: ActiveState::Active,
        state: "running".to_owned(),
        at_boot: true,
        file_state: FileState::Enabled,
        description: toolbox_text::plain("Bluetooth service"),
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
